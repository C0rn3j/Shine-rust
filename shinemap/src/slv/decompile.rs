//! Recover editable source from the model's collision solids and draw grids.
use super::{
    Format, MODEL_SIZE, TEX_SIZE, draw, inline, key, lump, model_bindings, open, records, span,
    word,
};
use crate::{
    brush::{Brush, Plane, Point, cross, dot, sub, unit},
    map::{Face, Patch, parse_map, write_map},
    objects::TEXT_LIMIT,
};
use std::array::from_fn;

#[derive(Default)]
pub struct MapExport {
    pub source: Vec<u8>,
    pub brushes: usize,
    pub patches: usize,
    pub nonzero_patch_headers: usize,
    pub fallbacks: usize,
    pub approximations: usize,
    /// Approximate faces whose stored axes use a coordinate omitted by classic MAP.
    pub off_axis_projections: usize,
    /// Diagonal faces whose MAP point spacing was adjusted to retain a normal tie.
    pub preserved_axes: usize,
    /// Invisible v50 solids whose Trans flags would turn them into windows.
    pub restored_solids: Vec<usize>,
    /// Brush IDs with zero thickness in at least one axial span.
    pub collapsed: Vec<usize>,
}

fn float(bytes: &[u8], offset: usize) -> f32 {
    f32::from_bits(word(bytes, offset))
}

fn material(record: &[u8]) -> Result<&[u8], String> {
    let name = record[40..].split(|&b| b == 0).next().unwrap();
    if name.is_empty() {
        return Err("empty texture name".into());
    }
    Ok(name)
}

// Invert draw::projection in the two coordinates selected by the dominant
// plane axis. Start with a positive first scale and a signed second one.
fn projection(
    t: &[u8],
    n: Point,
    pivot: [f32; 3],
    stats: &mut MapExport,
) -> Result<[f32; 5], String> {
    let base = draw::projection(n, [0., 0., 0., 1., 1.]);
    let axis = |row: [f32; 4]| row[..3].iter().position(|v| *v != 0.).unwrap();
    let (a, b) = (axis(base[0]), axis(base[1]));
    let rows: [[f32; 4]; 2] = from_fn(|i| from_fn(|j| float(t, 16 * i + 4 * j)));
    if !rows.iter().flatten().all(|v| v.is_finite()) {
        return Err("nonfinite texture axes".into());
    }
    let [u, v] = rows;
    // Platform atan2f/hypotf implementations can disagree by one ULP,
    // changing which equivalent MAP rotation or scale is tried first.
    // Keep the inverse in double precision until the MAP parameter store.
    let scale = |row: [f32; 4]| {
        let x = f64::from(row[a]);
        let y = f64::from(row[b]);
        (x * x + y * y).sqrt().recip() as f32
    };
    let sx = scale(u);
    let sy = scale(v).copysign(u[b] * v[a] - u[a] * v[b]);
    let mut result = [
        u[3] - pivot[a],
        v[3] + pivot[b],
        f64::from(u[b]).atan2(f64::from(u[a])).to_degrees() as f32,
        sx,
        sy,
    ];
    if !result.iter().all(|v| v.is_finite()) {
        result[2..].copy_from_slice(&[0., 1., 1.]);
    }
    // A collision bevel can inherit another side's texture. No change of
    // rotation or scale can restore the third component: draw::projection
    // always leaves it zero. Keep the existing inverse and warning tolerance.
    let omitted = 3 - a - b;
    if u[omitted].abs().max(v[omitted].abs()) > 1e-5 {
        stats.approximations += 1;
        stats.off_axis_projections += 1;
        return Ok(result);
    }
    // Pivot shifts are undone by inline::local_face. Compare the axes
    // independently so an offset cannot hide an exact rotation.
    let matches = |trial| {
        let projected = draw::projection(n, trial);
        (0..2).all(|i| projected[i][..3] == rows[i][..3])
    };
    let angle = result[2];
    for candidate in [angle, angle.round(), angle.round().rem_euclid(360.)] {
        let mut trial = result;
        trial[2] = candidate;
        if matches(trial) {
            return Ok(trial);
        }
    }
    // Sine and cosine have different float stores. A half-turn with
    // both scales negated, or even a full turn, can change the bits.
    // Recover each divisor from its larger component; division rounding
    // can put the original divisor one float either side of the estimate.
    for rotation in [
        angle,
        angle + 180.,
        angle - 180.,
        angle + 360.,
        angle - 360.,
    ] {
        let neighbors = std::iter::successors(Some([rotation, rotation]), |[lo, hi]| {
            Some([lo.next_down(), hi.next_up()])
        });
        for candidate in [rotation.round(), rotation]
            .into_iter()
            .chain(neighbors.skip(1).take(3).flatten())
        {
            let unit = draw::projection(n, [0., 0., candidate, 1., 1.]);
            let mut trial = result;
            trial[2] = candidate;
            for i in 0..2 {
                let j = if rows[i][a].abs() >= rows[i][b].abs() {
                    a
                } else {
                    b
                };
                let estimate = unit[i][j] / rows[i][j];
                if let Some(scale) = [estimate, estimate.next_down(), estimate.next_up()]
                    .into_iter()
                    .find(|&s| {
                        s.is_finite()
                            && s != 0.
                            && [a, b].into_iter().all(|k| unit[i][k] / s == rows[i][k])
                    })
                {
                    trial[3 + i] = scale;
                }
            }
            if matches(trial) {
                return Ok(trial);
            }
        }
    }
    let check = draw::projection(n, result);
    if (0..2).any(|i| (0..3).any(|j| (check[i][j] - rows[i][j]).abs() > 1e-5)) {
        stats.approximations += 1;
    }
    Ok(result)
}

#[test]
fn inherited_axes_cannot_be_rotated_into_the_face_basis() {
    // Shipped konst, brush 359: the +Z side shares texture 798 with -X.
    let record: Vec<_> = [0f32, 0., 1., -502., 0., -1., 0., 1120.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    let mut stats = MapExport::default();
    let recovered = projection(&record, [0., 0., 1.], [0.; 3], &mut stats).unwrap();
    assert_eq!(recovered, [-502., 1120., 0., 1., 1.]);
    assert_eq!((stats.approximations, stats.off_axis_projections), (1, 1));
    projection(&record, [-1., 0., 0.], [0.; 3], &mut stats).unwrap();
    assert_eq!((stats.approximations, stats.off_axis_projections), (1, 1));
}

#[test]
fn recover_scaled_and_reflected_axes_at_inline_pivots() {
    for normal in [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
        for (angle, sx, sy) in [
            (215., 1., -1.),
            (35., -1., 1.),
            (-90., 1., -0.89443),
            (271.25, 0.7, 1.3),
        ] {
            let rows = draw::projection(normal, [17., -13., angle, sx, sy]);
            let record: Vec<_> = rows
                .into_iter()
                .flatten()
                .flat_map(f32::to_le_bytes)
                .collect();
            let mut stats = MapExport::default();
            let recovered = projection(&record, normal, [16., 32., 48.], &mut stats).unwrap();
            let axes = draw::projection(normal, recovered);
            for i in 0..2 {
                assert_eq!(axes[i][..3], rows[i][..3], "{angle} {sx} {sy}");
            }
        }
    }
}

fn plane(record: &[u8]) -> Result<Plane, String> {
    let normal = [0, 4, 8].map(|i| f64::from(float(record, i)));
    let distance = f64::from(float(record, 12));
    let length = dot(normal, normal).sqrt();
    if !length.is_finite()
        || (length - 1.).abs() > 0.001
        || !distance.is_finite()
        || distance.abs() > 65536.
    {
        return Err("invalid collision plane".into());
    }
    Ok(Plane {
        normal: normal.map(|v| v / length),
        distance: distance / length,
    })
}

fn points(p: Plane, pivot: [f32; 3]) -> Result<[[f32; 3]; 3], String> {
    let n = p.normal;
    let seed = if n[2].abs() > 0.9 {
        [1., 0., 0.]
    } else {
        [0., 0., 1.]
    };
    let right = unit(cross(seed, n))?;
    let up = cross(n, right);
    let center: Point = from_fn(|i| n[i] * p.distance + f64::from(pivot[i]));
    // Wide edges limit normal error when the point coordinates round to f32.
    Ok([[0.; 3], up, right].map(|v| from_fn(|i| (center[i] + v[i] * 1024.) as f32)))
}

// On a 45-degree face, adding 1024/sqrt(2) to two coordinates with
// different exponents can make one edge a little longer after f32 stores.
// Texture projection prefers Z on ties, while lightmap projection prefers
// X. Retain the stored normal even when the base texture axes still match.
fn preserve_axes(p: Plane, points: &mut [[f32; 3]; 3]) -> Result<bool, String> {
    let mut components = p.normal.map(f64::abs);
    components.sort_by(f64::total_cmp);
    if components[0] != 0. || components[1] != components[2] {
        return Ok(false);
    }
    let target = p.normal.map(|x| x as f32);
    if Plane::from_points(*points)?.normal.map(|x| x as f32) == target {
        return Ok(false);
    }
    let center = points[0];
    let candidate = points.map(|v| from_fn(|i| center[i] + (v[i] - center[i]).round()));
    let plane = Plane::from_points(candidate)?;
    if plane.normal.map(|x| x as f32) != target {
        return Ok(false);
    }
    *points = candidate;
    Ok(true)
}

#[test]
fn retain_konst_diagonal_projection() {
    let normal = [1., 0., -1.].map(|x| x * std::f64::consts::FRAC_1_SQRT_2);
    let plane = Plane {
        normal,
        distance: -1464. * std::f64::consts::FRAC_1_SQRT_2,
    };
    let mut triple = points(plane, [0.; 3]).unwrap();
    let center = triple[0];
    assert!(preserve_axes(plane, &mut triple).unwrap());
    assert_eq!(triple[0], center);
    assert!(Plane::from_points(triple).unwrap().matches(plane));
    assert!(!preserve_axes(plane, &mut triple).unwrap());

    // Surface 940: the stored Z wins the texture tie either way, but
    // the lightmap needs X and Z equal to select X as its major axis.
    let plane = Plane {
        normal: normal.map(|v| -v),
        distance: -632. * std::f64::consts::FRAC_1_SQRT_2,
    };
    let mut triple = points(plane, [0.; 3]).unwrap();
    let before = Plane::from_points(triple).unwrap().normal.map(|v| v as f32);
    assert!(before[2] > before[0].abs());
    assert!(preserve_axes(plane, &mut triple).unwrap());
    let after = Plane::from_points(triple).unwrap().normal.map(|v| v as f32);
    assert_eq!(after[2], after[0].abs());
}

fn solid<'a>(
    sides: &[[u8; 8]],
    planes: &[[u8; 20]],
    textures: &'a [[u8; TEX_SIZE]],
    contents: i32,
    pivot: [f32; 3],
    stats: &mut MapExport,
    retain_axes: bool,
) -> Result<Vec<Face<'a>>, String> {
    if !(6..=255).contains(&sides.len()) {
        return Err("invalid side count".into());
    }
    let bounds = sides
        .iter()
        .map(|s| {
            plane(
                planes
                    .get(word(s, 0) as usize)
                    .ok_or("invalid plane index")?,
            )
        })
        .collect::<Result<Vec<_>, String>>()?;
    for (i, p) in bounds[..6].iter().enumerate() {
        if p.normal[i / 2] != if i % 2 == 0 { -1. } else { 1. } {
            return Err("invalid axial side order".into());
        }
    }
    for pair in bounds[..6].as_chunks::<2>().0 {
        let size = pair[0].distance + pair[1].distance;
        if size < 0. {
            return Err("inverted brush bounds".into());
        }
        if size == 0. {
            return Ok(Vec::new());
        }
    }
    // PONR and halls contain additional edge bevels whose planes nearly
    // coincide with earlier faces. Test displacement over the whole AABB,
    // since similar normals can have very different distances at the origin.
    let mid: Point = from_fn(|i| (bounds[i * 2 + 1].distance - bounds[i * 2].distance) * 0.5);
    let half: Point = from_fn(|i| bounds[i * 2 + 1].distance - mid[i]);
    let mut active = Vec::<(usize, Plane)>::new();
    for (i, &p) in bounds.iter().enumerate() {
        if i >= 6
            && active.iter().any(|&(_, q)| {
                let delta = sub(p.normal, q.normal);
                dot(delta, delta) < 1e-6
                    && (p.signed(mid) - q.signed(mid)).abs() + dot(delta.map(f64::abs), half) < 0.05
            })
        {
            continue;
        }
        active.push((i, p));
    }
    let mut faces = Vec::new();
    let mut scratch = Vec::new();
    for &(i, p) in &active {
        // Generated bevels only touch an edge or point of the solid. Older
        // levels also have oblique bevels nearly parallel to a real face.
        if sides.len() > 6 {
            let mut winding = p.base_winding()?;
            for &(j, other) in &active {
                if j != i {
                    other.clip(&mut winding, &mut scratch, 0.)?;
                }
            }
            if winding.len() < 3 || !has_area(&winding) {
                continue;
            }
        }
        let index = word(&sides[i], 4) as i32;
        let (material, texture, flags, value) = if index < 0 {
            stats.fallbacks += 1;
            (b"common/clip".as_slice(), [0., 0., 0., 1., 1.], 0x80, 0)
        } else {
            let t = textures.get(index as usize).ok_or("invalid side texture")?;
            (
                material(t)?,
                projection(t, p.normal, pivot, stats)?,
                word(t, 32) as i32,
                word(t, 36) as i32,
            )
        };
        let mut triple = points(p, pivot)?;
        if retain_axes && preserve_axes(p, &mut triple)? {
            stats.preserved_axes += 1;
        }
        faces.push(Face {
            points: triple,
            material,
            texture,
            overrides: Some([contents, flags, value]),
        });
    }
    Brush::build(&faces)?;
    Ok(faces)
}

// Float plane stores can leave a narrow sliver on a bevel. Compare area
// against perimeter so a long sliver cannot pass a fixed area threshold.
fn has_area(winding: &[Point]) -> bool {
    let length = |v| dot(v, v).sqrt();
    let mut area = 0.;
    let mut perimeter = 0.;
    for (i, &a) in winding.iter().enumerate() {
        let b = winding[(i + 1) % winding.len()];
        perimeter += length(sub(a, b));
        area += length(cross(sub(a, winding[0]), sub(b, winding[0])));
    }
    area > perimeter * 0.005
}

/// Recover a source approximation, without opening any referenced assets.
pub fn decompile_map(bytes: &[u8]) -> Result<MapExport, String> {
    decompile_map_with_axes(bytes, false)
}

/// Optionally retain both texture and lightmap axes on exact diagonal planes.
pub fn decompile_map_with_axes(bytes: &[u8], retain_axes: bool) -> Result<MapExport, String> {
    let file = open(bytes)?;
    let format = Format::read(&file)?;
    let objects = lump(&file, "SObjects", TEXT_LIMIT)?;
    let models = records::<MODEL_SIZE>(&file, "SModels", 2048)?;
    let models = models.as_chunks::<MODEL_SIZE>().0;
    model_bindings(&objects, models.len(), format)?;
    let mut entities = parse_map(&objects[..objects.len() - 1])?;
    let mut owners = vec![0; models.len()];
    for (i, e) in entities.iter_mut().enumerate() {
        if !e.brushes.is_empty() || !e.patches.is_empty() {
            return Err("unexpected geometry in SObjects".into());
        }
        if i != 0
            && let Some(s) = key(e, b"model").strip_prefix(b"*")
        {
            // model_bindings has checked range, uniqueness and coverage.
            let id = std::str::from_utf8(s).unwrap().parse::<usize>().unwrap();
            owners[id] = i;
            e.properties.retain(|p| p.0 != b"model");
        }
        e.properties.reverse();
    }
    let brushes = records::<12>(&file, "SBrushes", 8192)?;
    let sides = records::<8>(&file, "SBrushSides", 65536)?;
    let planes = records::<20>(&file, "SPlanes", 65536)?;
    let textures = format.expand(&lump(&file, "STexInfo", 32768 * TEX_SIZE)?, false)?;
    let surfaces = lump(&file, "SSurfaces", 0x20000 * 136)?;
    let vertices = lump(&file, "SVertexes", 0x80000 * 44)?;
    if !surfaces.len().is_multiple_of(136) || !vertices.len().is_multiple_of(44) {
        return Err("misaligned draw records".into());
    }
    let brushes = brushes.as_chunks::<12>().0;
    let sides = sides.as_chunks::<8>().0;
    let planes = planes.as_chunks::<20>().0;
    let textures = textures.as_chunks::<TEX_SIZE>().0;
    let surfaces = surfaces.as_chunks::<136>().0;
    let vertices = vertices.as_chunks::<44>().0;
    let mut stats = MapExport::default();
    let (mut first, mut surface, mut side, mut controls) = (0, 0, 0, 0);
    for (id, m) in models.iter().enumerate() {
        let entity = &mut entities[owners[id]];
        let pivot = if id == 0 {
            [0.; 3]
        } else {
            inline::origin(owners[id], entity)?
        };
        let solids = span(m, 48, brushes.len(), "model brush")?;
        let draw = span(m, 40, surfaces.len(), "model surface")?;
        if solids.start != first || draw.start != surface {
            return Err("nonconsecutive model spans".into());
        }
        first = solids.end;
        surface = draw.end;
        for i in solids {
            let brush = &brushes[i];
            let range = span(brush, 0, sides.len(), "brush side")?;
            if range.start != side {
                return Err("nonconsecutive side spans".into());
            }
            side = range.end;
            let contents = word(brush, 8) as i32;
            let mut faces = solid(
                &sides[range],
                planes,
                textures,
                contents,
                pivot,
                &mut stats,
                retain_axes,
            )
            .map_err(|e| format!("model *{id}, brush {i}: {e}"))?;
            if faces.is_empty() {
                stats.collapsed.push(i);
                continue;
            }
            // Some older v50 levels (ruiner's CLGAUGE) store solid
            // collision with Trans on invisible faces. Reapplying that
            // flag makes a window in v50. Preserve visible faces and
            // only adjust fully hidden brushes with this conflict.
            if format == Format::V50
                && contents & 3 == 1
                && crate::bsp::contents(&faces) & 3 == 2
                && faces
                    .iter()
                    .all(|f| f.overrides.is_some_and(|v| v[1] & 0x80 != 0))
            {
                for face in &mut faces {
                    face.overrides.as_mut().unwrap()[1] &= !0x10;
                }
                stats.restored_solids.push(i);
            }
            entity.brushes.push(faces);
            stats.brushes += 1;
        }
        entity.brushes.reverse();
        for s in surfaces[draw].iter().rev().filter(|s| word(*s, 8) == 2) {
            let width = word(s, 128) as usize;
            let height = word(s, 132) as usize;
            let range = span(s, 12, vertices.len(), "patch vertex")?;
            controls += range.len();
            if ![width, height]
                .iter()
                .all(|&v| (3..=65).contains(&v) && v % 2 == 1)
                || width * height != range.len()
                || controls > 0x80000
                || stats.patches >= 1024
            {
                return Err("invalid or oversized patch grid".into());
            }
            let t = textures
                .get(word(s, 0) as usize)
                .ok_or("invalid patch texture")?;
            let points = vertices[range]
                .iter()
                .map(|v| {
                    let mut point = from_fn(|i| float(v, 4 * i));
                    for (coordinate, shift) in point.iter_mut().zip(pivot) {
                        if shift != 0. {
                            *coordinate += shift;
                        }
                    }
                    point
                })
                .collect();
            entity.patches.push(Patch {
                projection: None,
                material: material(t)?,
                width,
                height,
                parameters: [(word(t, 32) as i32) as f64, (word(t, 36) as i32) as f64, 0.],
                points,
            });
            stats.patches += 1;
            if word(t, 32) != 0 || word(t, 36) != 0 {
                stats.nonzero_patch_headers += 1;
            }
        }
    }
    if (first, surface, side) != (brushes.len(), surfaces.len(), sides.len()) {
        return Err("incomplete model or side spans".into());
    }
    stats.source = write_map(&entities)?;
    Ok(stats)
}
