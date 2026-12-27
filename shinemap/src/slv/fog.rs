//! Split world faces and quadratic grids against fog (0042e5a0).
use super::collision::words;
use super::patch::Piece;
use crate::{
    brush::{Brush, PlaneTable, Point},
    bsp::visible::RebuiltWorld,
    map::Face,
};

pub(super) struct Part {
    pub brush: usize,
    pub side: usize,
    pub reverse: bool,
    pub points: Vec<Point>,
    pub fog: i32,
}
pub(super) enum Surface<'a> {
    Face(Part),
    Patch(Piece<'a>),
    Objects,
}

// 0042e5a0 / 0042f900 assign entire models and effects by inclusive
// bounds. The last intersecting volume wins, in serialized brush order.
pub(super) fn object_fog(level: &RebuiltWorld, records: &[u8], bounds: crate::bsp::Bounds) -> i32 {
    let brushes = &level.world.brushes;
    records
        .as_chunks::<72>()
        .0
        .iter()
        .rposition(|r| {
            let brush = &brushes[brushes.len() - 1 - crate::spck::word(r, 64) as usize];
            (0..3).all(|k| bounds.max[k] >= brush.mins[k] && bounds.min[k] <= brush.maxs[k])
        })
        .map_or(-1, |id| id as i32)
}

pub(super) fn split_patch<'a>(
    piece: &mut Piece<'a>,
    volume: &Brush,
    id: i32,
    format: super::Format,
    legacy_bugs: bool,
    controls: &mut usize,
) -> Result<Vec<Piece<'a>>, String> {
    let before = piece.patch.points.len();
    // v51 SplitPatchByPlane (0042edd0) copies the extra seam to
    // cut+2, fixing the v50 overwrite even in legacy builds.
    let extra = clip_patch(
        piece,
        volume,
        id,
        legacy_bugs && format == super::Format::V50,
    );
    *controls = *controls - before
        + piece.patch.points.len()
        + extra.iter().map(|p| p.patch.points.len()).sum::<usize>();
    if *controls > 0x80000 {
        return Err("fog patch vertices exceed v50 limit".into());
    }
    Ok(extra)
}

fn overlaps_patch(volume: &Brush, piece: &Piece<'_>) -> bool {
    let points = &piece.patch.points;
    (0..3).all(|k| {
        points.iter().any(|p| f64::from(p[k]) >= volume.mins[k])
            && points.iter().any(|p| f64::from(p[k]) <= volume.maxs[k])
    })
}

// 0042e000 tests the volume bounds first, then clips patches against
// just the two axial Z sides. Discard a tentative split if the second
// plane rejects the remainder or the grid cannot be cut consistently.
fn clip_patch<'a>(
    piece: &mut Piece<'a>,
    volume: &Brush,
    id: i32,
    legacy_bugs: bool,
) -> Vec<Piece<'a>> {
    if !overlaps_patch(volume, piece) {
        return Vec::new();
    }
    let mut inside = piece.clone();
    let mut outside = Vec::new();
    for boundary in &volume.sides[4..6] {
        let plane = boundary.plane;
        let distances: Vec<_> = inside
            .patch
            .points
            .iter()
            // Each distance is stored in the splitter's float grid
            // before computing the interpolation fraction.
            .map(|&[x, y, z, ..]| f64::from(plane.signed([x, y, z].map(f64::from)) as f32))
            .collect();
        if distances.iter().all(|&d| d <= 0.1) {
            continue;
        }
        if distances.iter().all(|&d| d >= -0.1) {
            return Vec::new();
        }
        let Some((back, front)) = cut_grid(&inside, &distances, legacy_bugs) else {
            return Vec::new();
        };
        inside = back;
        outside.push(front);
    }
    // 0042e000 / 0042f360 call CreatePatchDrawSurface only for new
    // outside fragments. The retained piece keeps interpolated normals.
    for fragment in &mut outside {
        fragment.normals = super::patch::grid::normals(&fragment.patch);
    }
    inside.fog = id;
    *piece = inside;
    outside
}

// 0042da20 searches rows, then transposes and inverts the grid. A valid
// cut crosses the same control interval exactly once in every row.
fn cut_grid<'a>(
    piece: &Piece<'a>,
    distances: &[f64],
    legacy_bugs: bool,
) -> Option<(Piece<'a>, Piece<'a>)> {
    let patch = &piece.patch;
    let (w, h) = (patch.width, patch.height);
    for rotate in [false, true] {
        let (width, height) = if rotate { (h, w) } else { (w, h) };
        let index = |x: usize, y: usize| {
            if rotate {
                (h - 1 - x) * w + y
            } else {
                y * w + x
            }
        };
        let crossings = |y| {
            (0..width - 1).filter(move |&x| {
                (distances[index(x, y)] < 0.) != (distances[index(x + 1, y)] < 0.)
            })
        };
        let Some(cut) = crossings(0).next() else {
            continue;
        };
        let left_inside = distances[index(0, 0)] < 0.;
        if (0..height)
            .any(|y| crossings(y).ne([cut]) || (distances[index(0, y)] < 0.) != left_inside)
        {
            return None;
        }
        let empty = |width| Piece {
            texture_id: piece.texture_id,
            patch: crate::map::Patch {
                width,
                height,
                points: Vec::with_capacity(width * height),
                ..*patch
            },
            normals: Vec::with_capacity(width * height),
            bounds: piece.bounds,
            // CreatePatchDrawSurface starts new fragments outside all fog.
            fog: -1,
        };
        let mut left = empty((cut + 2) | 1);
        let mut right = empty((width - cut) | 1);
        for y in 0..height {
            let a = index(cut, y);
            let b = index(cut + 1, y);
            let t = distances[a] / (distances[a] - distances[b]);
            let mix = |x: f64, y: f64| x + (y - x) * t;
            let point = std::array::from_fn(|k| {
                mix(patch.points[a][k].into(), patch.points[b][k].into()) as f32
            });
            let [na, nb] = [a, b].map(|i| piece.normals[i].map(|v| f64::from(v as f32)));
            let normal = std::array::from_fn(|k| f64::from(mix(na[k], nb[k]) as f32));
            for x in 0..=cut {
                let i = index(x, y);
                left.patch.points.push(patch.points[i]);
                left.normals.push(piece.normals[i]);
            }
            // Pad with the seam control to retain odd dimensions.
            for (dst, n) in [(&mut left, cut + 1), (&mut right, width - cut - 1)] {
                for _ in n..dst.patch.width {
                    dst.patch.points.push(point);
                    dst.normals.push(normal);
                }
            }
            if legacy_bugs && cut.is_multiple_of(2) {
                // 0042da20 copies the seam to column cut instead of cut+2.
                // Recreate the resulting zero slot using initialized storage.
                let i = y * left.patch.width + cut;
                left.patch.points[i] = point;
                left.normals[i] = normal;
                left.patch.points[i + 2] = [0.; 5];
                left.normals[i + 2] = [0.; 3];
            }
            for x in cut + 1..width {
                let i = index(x, y);
                right.patch.points.push(patch.points[i]);
                right.normals.push(piece.normals[i]);
            }
        }
        let (inside, mut outside) = if left_inside {
            (left, right)
        } else {
            (right, left)
        };
        outside.bounds = crate::bsp::Bounds {
            min: [0.; 3],
            max: [0.; 3],
        };
        return Some((inside, outside));
    }
    None
}

type Fragments = (Vec<Point>, Vec<Vec<Point>>);
fn split(
    points: &[Point],
    plane: u16,
    volume: &Brush,
    planes: &PlaneTable,
) -> Result<Option<Fragments>, String> {
    if (0..3).any(|k| {
        points.iter().all(|p| p[k] < volume.mins[k]) || points.iter().all(|p| p[k] > volume.maxs[k])
    }) {
        return Ok(None);
    }
    let mut inside = points.to_vec();
    let mut outside = Vec::new();
    let mut scratch = Vec::new();
    for boundary in volume.sides.iter().filter(|s| s.source.is_some()) {
        if boundary.plane_index == plane {
            return Ok(None);
        }
        if boundary.plane_index == plane ^ 1 {
            continue;
        }
        // Fog cuts use the stored plane pair. A slanted boundary can
        // leave its unsnapped intersection in the inside fragment.
        let p = planes.stored_plane(boundary.plane_index as usize);
        if inside.iter().all(|&v| p.signed(v) >= -0.1) {
            return Ok(None);
        }
        if inside.iter().all(|&v| p.signed(v) <= 0.1) {
            continue;
        }
        let mut front = inside.clone();
        let inverse = crate::brush::Plane {
            normal: p.normal.map(|x| -x),
            distance: -p.distance,
        };
        inverse.clip_precision::<true>(&mut front, &mut scratch, 0.1)?;
        p.clip_precision::<true>(&mut inside, &mut scratch, 0.1)?;
        if inside.len() < 3 {
            return Ok(None);
        }
        if front.len() >= 3 {
            outside.push(front);
        }
    }
    Ok(Some((inside, outside)))
}

// 00429ae0 tests each side independently, even on mixed-content brushes.
pub(super) fn fog_side(face: &Face<'_>) -> bool {
    let [contents, flags, _] = face.overrides.unwrap_or_default();
    contents & 0x80 != 0 || flags & 0x400 != 0
}

pub(super) fn partition<'a>(
    level: &RebuiltWorld,
    source: &[Vec<Face<'_>>],
    patches: Vec<Piece<'a>>,
    records: &mut Vec<u8>,
    options: super::BspOptions,
) -> Result<Vec<Surface<'a>>, String> {
    let world = &level.world;
    let mut parts: Vec<_> = patches.into_iter().map(Surface::Patch).collect();
    // Visible faces are collected in split-candidate order. The draw pass
    // walks the prepended brush list, then each brush's sides forwards.
    for face in level.faces.iter().rev() {
        let (brush, side) = (face.brush, face.side);
        let face_id = world.brushes[brush].sides[side].source.unwrap();
        if source[brush][face_id].overrides.unwrap_or_default()[1] & 0x80 != 0 {
            continue;
        }
        // CreateDrawSurfaceForSide snaps before fog clipping. The inside
        // fragment retains its new intersections (0042e200); only outside
        // fragments go through CreateDrawSurfaceForSide again.
        let corners = face.points.iter().copied().map(super::junction::snap);
        parts.push(Surface::Face(Part {
            brush,
            side,
            reverse: false,
            points: corners.clone().collect(),
            fog: -1,
        }));
        if fog_side(&source[brush][face_id]) {
            parts.push(Surface::Face(Part {
                brush,
                side,
                reverse: true,
                points: corners.rev().collect(),
                fog: -1,
            }));
        }
    }
    // Both world builders add models and effects before fog creates
    // additional fragments. Keep their place in the emission order.
    parts.push(Surface::Objects);
    if options.no_fog {
        return Ok(parts);
    }
    let mut controls = parts
        .iter()
        .map(|part| match part {
            Surface::Patch(p) => p.patch.points.len(),
            _ => 0,
        })
        .sum::<usize>();
    for (i, volume) in world.brushes.iter().enumerate().rev() {
        if world.contents[i] & 0x80 == 0 {
            continue;
        }
        let id = (records.len() / 72) as i32;
        if id >= 256 {
            return Err("more than 256 fog volumes".into());
        }
        let name = volume
            .sides
            .iter()
            .filter_map(|s| s.source)
            .map(|k| &source[i][k])
            .find(|f| fog_side(f))
            .ok_or("fog volume missing material")?
            .material;
        let mut visible = -1;
        let mut fragments = Vec::new();
        for surface in &mut parts {
            let part = match surface {
                Surface::Objects => continue,
                Surface::Face(part) => part,
                Surface::Patch(piece) => {
                    let extra = split_patch(
                        piece,
                        volume,
                        id,
                        options.format,
                        options.legacy_bugs,
                        &mut controls,
                    )?;
                    fragments.extend(extra.into_iter().map(Surface::Patch));
                    continue;
                }
            };
            if part.brush == i && !part.reverse && part.side <= 6 {
                visible = part.side as i32;
            }
            let plane =
                world.brushes[part.brush].sides[part.side].plane_index ^ u16::from(part.reverse);
            if let Some((inside, outside)) = split(&part.points, plane, volume, &world.planes)? {
                for points in outside {
                    // CreateDrawSurfaceForSide initializes a new surface even
                    // when an earlier volume already marked the source face.
                    fragments.push(Surface::Face(Part {
                        points: points.into_iter().map(super::junction::snap).collect(),
                        fog: -1,
                        ..*part
                    }));
                    if fragments.len() > 0x20000 {
                        return Err("too many fog fragments".into());
                    }
                }
                part.points = inside;
                part.fog = id;
            }
        }
        // 0042e83e checks the growing surface count. A v50 zeroed
        // endpoint can put a new patch back across the opposite plane.
        // Append any further cuts after all first-pass fragments.
        if options.legacy_bugs && options.format == super::Format::V50 {
            let mut next = 0;
            while next < fragments.len() {
                if let Surface::Patch(piece) = &mut fragments[next] {
                    let extra =
                        split_patch(piece, volume, id, options.format, true, &mut controls)?;
                    fragments.extend(extra.into_iter().map(Surface::Patch));
                }
                next += 1;
            }
        }
        if parts.len() + fragments.len() > 0x20000 {
            return Err("too many fog surfaces".into());
        }
        parts.extend(fragments);
        let end = records.len() + 64;
        records.extend(name);
        records.resize(end, 0);
        if options.format == super::Format::V51 {
            records[end - 64..end].make_ascii_lowercase();
        }
        words(records, [(world.brushes.len() - 1 - i) as i32, visible]);
    }
    Ok(parts)
}
