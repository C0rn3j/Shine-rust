//! Convert six-sided curve brushes before the first BSP (00426b60).
use super::{draw, materials::Materials};
use crate::{
    brush::{Brush, PlaneTable, Side},
    map::{Face, Patch},
};

type Control = [usize; 3];

// Converted brushes enter the patch list at their MAP position. Keep
// each brush's own cap/body order; patch::prepare reverses the whole list.
pub(super) fn merge<'a>(
    patches: Vec<Patch<'a>>,
    preceding: &[usize],
    curves: Vec<(usize, Vec<Patch<'a>>)>,
) -> Vec<Patch<'a>> {
    if curves.is_empty() {
        return patches;
    }
    let mut explicit = patches.into_iter().enumerate().peekable();
    let mut ordered = Vec::new();
    for (brush, generated) in curves {
        while let Some((_, patch)) =
            explicit.next_if(|(i, _)| preceding.get(*i).is_some_and(|&n| n <= brush))
        {
            ordered.push(patch);
        }
        ordered.extend(generated);
    }
    ordered.extend(explicit.map(|(_, patch)| patch));
    ordered
}

// 00426b60 / v51 00426db0 compact the non-bevel sides in brush order.
// The eight corner pointers are indexed by triples (0/1, 2/3, 4/5).
// A sloped side can occupy any slot, so these are logical axes only.
struct Cage<'a> {
    sides: [&'a Side; 6],
    corners: [[f32; 3]; 8],
}

impl<'a> Cage<'a> {
    fn new(brush: &'a Brush, faces: &[Face<'_>]) -> Result<Self, String> {
        let sides: [&Side; 6] = brush
            .sides
            .iter()
            .filter(|s| s.source.is_some())
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "curved brush requires six sides")?;
        let mut corners = [[0.; 3]; 8];
        if brush.sides.len() == 6 {
            for (i, p) in corners.iter_mut().enumerate() {
                *p = std::array::from_fn(|k| {
                    (if i & (1 << k) == 0 {
                        brush.mins[k]
                    } else {
                        brush.maxs[k]
                    }) as f32
                });
            }
        } else {
            // Recreate the float winding stores in source order. The first
            // face in each triple supplies the position, even when the
            // other two windings differ slightly after clipping.
            let mut table = PlaneTable::default();
            let mut source = brush.clone();
            source.sides.retain(|s| s.source.is_some());
            source.sides.sort_by_key(|s| s.source);
            for (side, face) in source.sides.iter_mut().zip(faces) {
                side.plane_index = table.intern_source(face.points)?.0;
            }
            let stored = source.stored_sides(&table)?;
            let winding = |s: usize| &stored[sides[s].source.unwrap()].winding;
            for (i, p) in corners.iter_mut().enumerate() {
                let point = winding(i & 1)
                    .iter()
                    .find(|a| {
                        [2 + ((i >> 1) & 1), 4 + (i >> 2)].into_iter().all(|s| {
                            winding(s)
                                .iter()
                                .any(|b| (0..3).all(|k| (a[k] - b[k]).abs() <= 0.01))
                        })
                    })
                    .ok_or("curved brush has no shared corner for a side triple")?;
                *p = point.map(|v| v as f32);
            }
        }
        Ok(Self { sides, corners })
    }

    fn average(&self, order: [usize; 4]) -> [f32; 3] {
        std::array::from_fn(|k| order.into_iter().fold(0f32, |s, i| s + self.corners[i][k]) * 0.25)
    }

    // Level 1 averages both ends of an edge, or all four corners of a face.
    fn point(&self, control: Control) -> [f32; 3] {
        // AverageFourPoints (00402840) stores each addition as a float.
        let mut sum = [0f32; 3];
        let mut count = 0.;
        for (i, corner) in self.corners.iter().enumerate() {
            if (0..3).all(|k| control[k] == 1 || control[k] == 2 * ((i >> k) & 1)) {
                for k in 0..3 {
                    sum[k] += corner[k];
                }
                count += 1.;
            }
        }
        sum.map(|v| v / count)
    }
}

pub(super) fn convert<'a>(
    brush: &Brush,
    faces: &[Face<'a>],
    materials: &Materials,
    format: super::Format,
    legacy: bool,
) -> Result<Vec<(usize, Patch<'a>)>, String> {
    let cage = match Cage::new(brush, faces) {
        Ok(cage) => cage,
        Err(reason) if legacy => {
            eprintln!("ShineMap: skipping {reason}");
            return Ok(Vec::new());
        }
        Err(reason) => return Err(reason),
    };
    let brush = &cage;
    let mut corners = Vec::new();
    let mut rounds = Vec::new();
    let mut caps = Vec::new();
    let mut invert = false;
    for (i, side) in brush.sides.iter().enumerate() {
        let face = &faces[side.source.unwrap()];
        let flags = face.overrides.unwrap_or_default()[1];
        invert |= flags & 0x6000 != 0 && flags & 0x100000 != 0;
        // 00426b60 / 00426db0 classify each side once, in this order.
        // Keep the full flags for patch parameters and cap projection.
        if flags & 0x2000 != 0 {
            corners.push(i);
        } else if flags & 0x4000 != 0 {
            rounds.push(i);
        } else if flags & 0x48000 != 0 {
            caps.push(i);
        }
    }
    let mut patches = Vec::new();
    let active = corners.iter().chain(&rounds).min().copied();
    if let Some(i) = active {
        let Some((body, axis, reverse, profile)) =
            sweep(brush, faces, materials, legacy, &corners, &rounds, invert)
        else {
            // 00426b60 warns and discards a zero-sized patch, leaving
            // its already interned planes and textures in the archive.
            if legacy {
                eprintln!("ShineMap: skipping curved brush with unsupported side combination");
                return Ok(Vec::new());
            }
            return Err("unsupported curved brush side combination".into());
        };
        // The first body side also selects the builder's output branch.
        // A cap bit there selects a cap on an occupied side; the original
        // drops its empty patch. Later body sides were already consumed.
        let first = &faces[brush.sides[i].source.unwrap()];
        if first.overrides.unwrap_or_default()[1] & 0x48000 == 0 {
            patches.push((i, body));
        } else if legacy {
            eprintln!("ShineMap: skipping curved body with cap flags on its first side");
        } else {
            return Err("curved brush has cap flags on its first body side".into());
        }
        for cap in caps {
            let face = &faces[brush.sides[cap].source.unwrap()];
            if cap / 2 != axis {
                let grid = lateral_cap(cap, axis, profile.len() == 5, legacy && corners == [2, 5]);
                patches.push((cap, cap_grid(brush, face, materials, cap, grid, &[])));
                continue;
            }
            let mut rim = profile.clone();
            // v50 BuildCurvePatch2A_14 (004159a0) writes the +Y
            // alternate cap with its two rim endpoints interchanged.
            let flipped_cap = legacy
                && format == super::Format::V50
                && corners == [1, 4]
                && rounds.is_empty()
                && cap == 3
                && alternate_cap(face);
            if reverse ^ (rim.len() == 5) ^ (cap % 2 == 0) ^ flipped_cap {
                rim.reverse();
            }
            if alternate_cap(face) && rim.len() >= 5 {
                for patch in outer_caps(brush, face, materials, cap, &rim) {
                    patches.push((cap, patch));
                }
            } else {
                patches.push((cap, project_cap(brush, faces, materials, cap, &rim)));
            }
        }
    } else if !caps.is_empty() {
        for cap in caps {
            patches.push((cap, project_cap(brush, faces, materials, cap, &[])));
        }
    } else if !legacy {
        return Err("curved brush has no marked sides".into());
    }
    patches.sort_by_key(|(i, _)| *i);
    Ok(patches
        .into_iter()
        .map(|(i, patch)| (brush.sides[i].source.unwrap(), patch))
        .collect())
}

// The cap builders test the ordinary cap bit first (e.g. 004159a0).
fn alternate_cap(face: &Face<'_>) -> bool {
    face.overrides.unwrap_or_default()[1] & 0x48000 == 0x40000
}

// The lateral branches of the 2A and 2A1B builders repeat the first
// column. These are the four corner indices in row order, with X/Y/Z
// occupying bits 0/1/2. Their orientation depends on the builder.
fn lateral_cap(index: usize, axis: usize, vault: bool, legacy_25: bool) -> [Control; 9] {
    let corner = |i: usize| std::array::from_fn(|k| 2 * ((i >> k) & 1));
    let middle = |p: Control, q: Control| std::array::from_fn(|k| (p[k] + q[k]) / 2);
    if legacy_25 && index == 4 {
        // BuildCurvePatch2A_25 uses +0xec off the cap plane, and
        // takes the bottom row from different edges than the middle.
        let [a, b, c, d, e] = [2, 7, 0, 3, 1].map(corner);
        return [a, a, b, middle(a, c), middle(a, c), middle(d, e), d, d, e];
    }
    let ends = match (vault, index, axis) {
        (false, 0, _) => [0, 4, 2, 6],
        (false, 1, _) => [1, 3, 5, 7],
        (false, 2, 2) => [0, 1, 4, 5],
        (false, 2, _) => [4, 0, 5, 1],
        (false, 3, 2) | (true, 3, 2) => [3, 2, 7, 6],
        (false, 3, _) => [2, 6, 3, 7],
        (false, 4, 1) | (true, 4, 0) => [1, 0, 3, 2],
        (_, 4, _) => [0, 2, 1, 3],
        (false, 5, 1) => [4, 5, 6, 7],
        (false, 5, _) => [6, 4, 7, 5],
        (true, 0, _) => [4, 6, 0, 2],
        (true, 1, _) => [7, 5, 3, 1],
        (true, 2, _) => [5, 4, 1, 0],
        (true, 3, _) => [6, 7, 2, 3],
        (true, 5, _) => [7, 6, 5, 4],
        _ => unreachable!(),
    };
    let [a, b, c, d] = ends.map(corner);
    [a, a, b, middle(a, c), middle(a, c), middle(b, d), c, c, d]
}

fn sweep<'a>(
    brush: &Cage<'_>,
    faces: &[Face<'a>],
    materials: &Materials,
    legacy: bool,
    corners: &[usize],
    rounds: &[usize],
    invert: bool,
) -> Option<(Patch<'a>, usize, bool, Vec<Control>)> {
    // Each profile is swept across the remaining axis. Coordinates index
    // the minimum, midpoint and maximum of the two cross-section axes.
    const RING: [[usize; 2]; 9] = [
        [0, 1],
        [0, 0],
        [1, 0],
        [2, 0],
        [2, 1],
        [2, 2],
        [1, 2],
        [0, 2],
        [0, 1],
    ];
    let sphere = rounds.len() == 6;
    let vault = corners.len() == 2 && rounds.len() == 1;
    let dome = matches!((corners.len(), rounds.len()), (5, 0) | (0, 5));
    let (axes, reverse, profile): ([usize; 3], bool, &[[usize; 2]]) = match (corners, rounds) {
        ([a, b], [c]) if a / 2 == b / 2 => {
            let axes = [a / 2, c / 2, 3 - a / 2 - c / 2];
            // Sweep direction in the twelve 2A1B builders. The two
            // Y-sided profiles sweep oppositely for -Z and +Z.
            let reverse = matches!((*a, *c), (0, 2 | 3) | (2, 0 | 1 | 4) | (4, 3));
            (axes, reverse, &[[2, 2], [2, 0], [1, 0], [0, 0], [0, 2]])
        }
        _ if dome => {
            let open = 15 - corners.iter().chain(rounds).sum::<usize>();
            let axes = match open / 2 {
                0 => [2, 1, 0],
                1 => [2, 0, 1],
                _ => [0, 1, 2],
            };
            (axes, open % 2 == 1, &RING)
        }
        ([], [0, 1, 2, 3] | [0, 1, 2, 3, 4, 5]) => ([0, 1, 2], false, &RING),
        ([], [0, 1, 4, 5]) => ([0, 2, 1], true, &RING),
        ([], [2, 3, 4, 5]) => ([1, 2, 0], true, &RING),
        ([a, b], []) if a / 2 != b / 2 => {
            let axes = [a / 2, b / 2, 3 - a / 2 - b / 2];
            // The original 23/45 family starts the +Y/-Z bend at +X.
            let reverse = (*a, *b) == (3, 4);
            let flip = (axes[2] == 1) ^ reverse ^ (a % 2 != b % 2);
            let path = if flip {
                &[[2, 0], [0, 0], [0, 2]]
            } else {
                &[[0, 2], [0, 0], [2, 0]]
            };
            (axes, reverse, path)
        }
        _ => return None,
    };
    let active = corners.iter().chain(rounds).min().unwrap();
    let side = &brush.sides[*active];
    let face = &faces[side.source.unwrap()];
    let [_, flags, value] = face.overrides.unwrap_or_default();
    let [sw, sh] = materials.size(face.material).map(|v| v as f32);
    let [x, y, z] = axes;
    let width = profile.len();
    let mut points = Vec::new();
    let mut rim = Vec::new();
    let pole = |h: usize, v: f32| {
        let [a, b, c] = brush.point([1, 1, h]);
        [a, b, c, 0., v]
    };
    if sphere {
        points.resize(width, pole(0, -sh));
    }
    for row in 0..if dome { 2 } else { 3 } {
        let mut u = 0.;
        let mut prev: Option<[f32; 3]> = None;
        for (column, &[mut a, mut b]) in profile.iter().enumerate() {
            if vault {
                let positive = rounds[0] % 2 == 1;
                if (x > y) ^ positive ^ (z == 0 && !reverse) {
                    a = 2 - a;
                }
                if positive {
                    b = 2 - b;
                }
            } else if dome {
                if x == 2 {
                    a = 2 - a;
                }
                if reverse ^ (z == 1) {
                    b = 2 - b;
                }
            } else if !corners.is_empty() {
                if corners[0] % 2 == 1 {
                    a = 2 - a;
                }
                if corners[1] % 2 == 1 {
                    b = 2 - b;
                }
            } else if x == 1 {
                a = 2 - a;
            }
            let mut control = [1; 3];
            control[x] = a;
            control[y] = b;
            if row == 0 {
                rim.push(control);
            }
            let step = if dome && corners.is_empty() {
                row * 2
            } else {
                row
            };
            control[z] = if reverse { 2 - step } else { step };
            let mut xyz = brush.point(control);
            // WriteCurveQuadCenterArcUV (00402be0) preserves the builder's
            // addition order, even at the repeated seam of the middle row.
            if row == 1 && rounds.len() == 4 && column.is_multiple_of(2) {
                let order = match z {
                    0 => [
                        [2, 3, 6, 7],
                        [2, 0, 3, 1],
                        [0, 1, 4, 5],
                        [4, 5, 6, 7],
                        [6, 7, 2, 3],
                    ],
                    1 => [
                        [2, 0, 6, 4],
                        [2, 0, 3, 1],
                        [1, 3, 5, 7],
                        [5, 7, 4, 6],
                        [2, 6, 0, 4],
                    ],
                    _ => [
                        [2, 0, 6, 4],
                        [0, 4, 1, 5],
                        [1, 5, 3, 7],
                        [3, 7, 2, 6],
                        [2, 0, 6, 4],
                    ],
                };
                xyz = brush.average(order[column / 2]);
            }
            if vault && row == 1 && column == 2 {
                let order = match (corners[0], rounds[0]) {
                    (0, 2) => [1, 5, 0, 4],
                    (0, 3) | (4, 3) => [2, 6, 3, 7],
                    (_, 4) => [2, 0, 3, 1],
                    (_, 5) => [6, 4, 7, 5],
                    (2, 0) => [6, 4, 2, 0],
                    (_, 1) => [3, 7, 1, 5],
                    (4, 0) => [0, 4, 2, 6],
                    (4, 2) => [0, 4, 1, 5],
                    _ => unreachable!(),
                };
                xyz = brush.average(order);
            }
            // 00406a10 passes corner +0xec twice to the fourth
            // quad average, pulling control 13 toward the open end.
            if legacy && corners == [0, 1, 2, 3, 4] && points.len() == 13 {
                let [_, b, _, _, _, f, _, h] = brush.corners;
                xyz = std::array::from_fn(|k| (h[k] + h[k] + f[k] + b[k]) * 0.25);
            }
            if let Some(p) = prev {
                u = (f64::from(u) + distance(p, xyz)) as f32;
            }
            prev = Some(xyz);
            let v = if row == 0 {
                0.
            } else {
                let [a, b, c, _, v] = points[points.len() - width];
                (f64::from(v) + distance([a, b, c], xyz)) as f32
            };
            points.push([xyz[0], xyz[1], xyz[2], u, v]);
        }
    }
    if dome {
        let mut control = [1; 3];
        control[z] = if reverse { 0 } else { 2 };
        let tip = brush.point(control);
        let [a, b, c, _, v] = points[width];
        let end = (f64::from(v) + distance([a, b, c], tip)) as f32;
        for i in width..2 * width {
            points.push([tip[0], tip[1], tip[2], points[i][3], end]);
        }
    }
    if sphere {
        points.resize(width * 5, pole(2, sh + points[width * 3][4]));
    }
    for point in &mut points {
        point[3] /= sw;
        point[4] /= sh;
    }
    if invert {
        // 00427a8f swaps just the outer rows even on a five-row sphere.
        let last = points.len() - width;
        for i in 0..width {
            points.swap(i, last + i);
            if sphere && !legacy {
                points.swap(width + i, last - width + i);
            }
        }
    }
    Some((
        Patch {
            projection: Some(draw::projection(side.plane.normal, face.texture)),
            material: face.material,
            width,
            height: points.len() / width,
            parameters: [flags as f64, value as f64, 0.],
            points,
        },
        z,
        reverse,
        rim,
    ))
}

// 00425f10 and the cap branches of the 2A, 2A1B and 4B builders.
fn project_cap<'a>(
    brush: &Cage<'_>,
    faces: &[Face<'a>],
    materials: &Materials,
    index: usize,
    rim: &[Control],
) -> Patch<'a> {
    let side = &brush.sides[index];
    let face = &faces[side.source.unwrap()];
    let z = index / 2;
    let [x, y] = match z {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let mut grid = [[1; 3]; 9];
    for (i, p) in grid.iter_mut().enumerate() {
        let row = i / 3;
        let col = i % 3;
        match rim.len() {
            0 => {
                let right = (col == 2) ^ matches!(index, 1 | 2 | 5);
                p[x] = 2 * usize::from(right);
                p[y] = 2 - row;
            }
            3 => {
                for k in [x, y] {
                    p[k] = if alternate_cap(face) {
                        rim[if col == 0 { row } else { 1 }][k]
                    } else if col == 2 {
                        rim[row][k]
                    } else {
                        2 - rim[1][k]
                    };
                }
            }
            5 => {
                *p = match col {
                    0 => rim[2],
                    1 if row == 1 => [1; 3],
                    1 => rim[1 + row],
                    _ if row == 1 => std::array::from_fn(|k| (rim[0][k] + rim[4][k]) / 2),
                    _ => rim[row * 2],
                };
            }
            9 => {
                let [a, b] = [
                    [0, 1],
                    [0, 0],
                    [1, 0],
                    [0, 2],
                    [1, 1],
                    [2, 0],
                    [1, 2],
                    [2, 2],
                    [2, 1],
                ][i];
                p[x] = if matches!(index, 0 | 3) { 2 - a } else { a };
                p[y] = b;
            }
            _ => unreachable!(),
        }
        p[z] = 2 * (index % 2);
    }
    if index == 4 && rim.len() == 9 {
        for i in 0..3 {
            grid.swap(i, 6 + i);
        }
    }
    cap_grid(brush, face, materials, index, grid, rim)
}

// AverageFourPoints calls in the three 4B and twelve 2A1B builders.
fn cap_center(brush: &Cage<'_>, index: usize, rim: &[Control], outer: bool) -> [f32; 3] {
    let order = match index {
        0 if rim.len() == 5 && rim[2][2] == 1 => [0, 4, 2, 6],
        0 => [2, 6, 0, 4],
        1 => [3, 7, 1, 5],
        2 => [0, 4, 1, 5],
        3 if rim.len() == 5 && rim[2][0] == 0 && rim[2][2] == 1 => [3, 7, 2, 6],
        3 => [2, 6, 3, 7],
        4 if rim.len() == 5 && rim[2][1] == 1 => [2, 0, 1, 3],
        4 if rim.len() == 9 && !outer => [2, 0, 3, 1],
        4 => [0, 1, 2, 3],
        5 if rim.len() == 5 && rim[2][1] == 1 => [7, 6, 5, 4],
        5 => [6, 4, 7, 5],
        _ => unreachable!(),
    };
    brush.average(order)
}

fn cap_grid<'a>(
    brush: &Cage<'_>,
    face: &Face<'a>,
    materials: &Materials,
    index: usize,
    grid: [Control; 9],
    rim: &[Control],
) -> Patch<'a> {
    let center = (rim.len() >= 5).then(|| cap_center(brush, index, rim, false));
    let mut patch = projected_grid(brush, face, materials, index, grid, center);
    // 00427bb0 returns before projection without a map texture. Keep
    // the builder's UVs, normalized by the fallback size in 00427d70.
    if materials.image_less_effector(face.material) {
        let uv = image_less_cap_uv(brush, &grid, index, rim, alternate_cap(face));
        for (point, pair) in patch.points.iter_mut().zip(uv) {
            point[3..].copy_from_slice(&pair);
        }
    }
    if face.overrides.unwrap_or_default()[1] & 0x100000 != 0 {
        for i in 0..3 {
            patch.points.swap(i, 6 + i);
        }
    }
    patch
}

fn bend_spans(brush: &Cage<'_>, index: usize) -> [f32; 2] {
    let z = index / 2;
    let axes = [[1, 2], [0, 2], [0, 1]][z];
    let mut center = [1; 3];
    center[z] = 2 * (index % 2);
    // The 2A builders sum face corners in this order before measuring
    // distances to two adjacent edge midpoints (e.g. 00411170).
    let base = (index % 2) << z;
    let order = [[0, 2, 4, 6], [0, 4, 1, 5], [2, 0, 3, 1]][z];
    let origin = brush.average(order.map(|i| base + i));
    axes.map(|axis| {
        let mut edge = center;
        edge[axis] = if z == 2 { 2 } else { 0 };
        distance(origin, brush.point(edge)) as f32 / 64.
    })
}

fn image_less_cap_uv(
    brush: &Cage<'_>,
    grid: &[Control; 9],
    index: usize,
    rim: &[Control],
    alternate: bool,
) -> [[f32; 2]; 9] {
    let z = index / 2;
    let [x, y] = [[1, 2], [0, 2], [0, 1]][z];
    if rim.is_empty() {
        // WriteCurveVertexArcUV (00402950) accumulates each row and
        // column separately. A lateral grid can have unequal edge lengths.
        let points = grid.map(|c| brush.point(c));
        let mut uv = [[0f32; 2]; 9];
        for i in 0..points.len() {
            for (k, step) in [1, 3].into_iter().enumerate() {
                if !(i / step).is_multiple_of(3) {
                    let prev = i - step;
                    uv[i][k] = (f64::from(uv[prev][k]) + distance(points[prev], points[i])) as f32;
                }
            }
        }
        return uv.map(|pair| pair.map(|v| v / 64.));
    }
    if rim.len() == 5 {
        let a = distance(brush.point(grid[0]), brush.point(grid[1])) as f32 / 64.;
        let b = distance(brush.point(grid[0]), cap_center(brush, index, rim, false)) as f32 / 64.;
        return [
            [0., -b],
            [-a, -b],
            [-a, b],
            [0., -b],
            [0., 0.],
            [0., b],
            [0., -b],
            [a, -b],
            [a, b],
        ];
    }
    if rim.len() == 9 {
        // Opposite spans can differ even on a parallelogram after
        // stored winding rounding.
        let mut p = grid.map(|c| brush.point(c));
        p[4] = cap_center(brush, index, rim, false);
        let span = |a: usize, b: usize| distance(p[a], p[b]) as f32 / 64.;
        let (u, v, w, t) = (span(0, 4), span(1, 0), span(3, 0), span(5, 2));
        let mut uv = [
            [-u, 0.],
            [-u, v],
            [0., v],
            [-u, -w],
            [0., 0.],
            [t, v],
            [0., -w],
            [t, -w],
            [t, 0.],
        ];
        if matches!(index, 0 | 1 | 4) {
            for pair in &mut uv {
                pair.swap(0, 1);
            }
            // These builders measure V again for the last two controls.
            uv[7][1] = span(7, 6);
            uv[8][1] = uv[7][1];
        }
        return uv;
    }
    // The 2A builders choose signs by control slot, independently of
    // which way the rim runs. Three -Y builders reuse the X half-span.
    let bend_15 = z == 1 && rim[1][x] == 2 && rim[1][y] == 2;
    let [a, b] = bend_spans(brush, index);
    let [u, v] = match index {
        1 | 3 => [b, a],
        2 if !bend_15 => [a; 2],
        _ => [a, b],
    };
    let flip = index.is_multiple_of(2) ^ (z == 2 && rim[1][y] == 2);
    std::array::from_fn(|i| {
        let (neg_u, neg_v) = if alternate {
            let swap = z == 0 || bend_15;
            if swap {
                (i == 6, i != 0)
            } else {
                (i != 0, i == 6)
            }
        } else {
            (
                i == 5 || i == if flip { 8 } else { 2 },
                i == 5 || i == if flip { 2 } else { 8 },
            )
        };
        [if neg_u { -u } else { u }, if neg_v { -v } else { v }]
    })
}

// 00405590 emits two strips for a cylinder. Patch preparation reverses
// their order. A vault already provides the five controls of one strip.
fn outer_caps<'a>(
    brush: &Cage<'_>,
    face: &Face<'a>,
    materials: &Materials,
    index: usize,
    rim: &[Control],
) -> Vec<Patch<'a>> {
    let z = index / 2;
    let [x, y] = match z {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let mut result = Vec::new();
    for half in 0..if rim.len() == 9 { 2 } else { 1 } {
        let mut grid = [[1; 3]; 15];
        for (i, p) in grid.iter_mut().enumerate() {
            let col = if i < 5 { i } else { (i % 5).clamp(1, 3) };
            if rim.len() == 5 {
                *p = rim[col];
            } else {
                let [a, b] = [[0, 2], [0, 0], [1, 0], [2, 0], [2, 2]][col];
                p[x] = if matches!(index, 1 | 2 | 5) ^ (half == 0) {
                    2 - a
                } else {
                    a
                };
                p[y] = if half == 0 { 2 - b } else { b };
            }
            p[z] = 2 * (index % 2);
        }
        let mut patch = projected_grid(brush, face, materials, index, grid, None);
        if materials.image_less_effector(face.material) {
            let mid = brush.point(grid[2]);
            let u = distance(mid, brush.point(grid[1])) as f32 / 64.;
            let v = distance(mid, cap_center(brush, index, rim, true)) as f32 / 64.;
            for (i, point) in patch.points.iter_mut().enumerate() {
                point[3] = [-u, -u, 0., u, u][i % 5];
                point[4] = if i == 0 || i == 4 { v } else { -v };
            }
        }
        if half == 0 && face.overrides.unwrap_or_default()[1] & 0x100000 != 0 {
            for i in 0..5 {
                patch.points.swap(i, 10 + i);
            }
        }
        result.push(patch);
    }
    result
}

// 00427bb0 stores normalized texels, then removes whole repeats.
fn projected_grid<'a, const N: usize>(
    brush: &Cage<'_>,
    face: &Face<'a>,
    materials: &Materials,
    index: usize,
    grid: [Control; N],
    center: Option<[f32; 3]>,
) -> Patch<'a> {
    let [_, flags, value] = face.overrides.unwrap_or_default();
    let axes = draw::projection(brush.sides[index].plane.normal, face.texture);
    let size = materials.size(face.material);
    let mut positions = grid.map(|control| brush.point(control));
    if let Some(center) = center {
        positions[4] = center;
    }
    let mut points = positions.map(|[x, y, z]| {
        let uv = |k: usize| {
            let [a, b, c, d] = axes[k].map(f64::from);
            (a * f64::from(x) + b * f64::from(y) + c * f64::from(z) + d) as f32 / size[k] as f32
        };
        [x, y, z, uv(0), uv(1)]
    });
    for k in [3, 4] {
        let offset = points
            .iter()
            .map(|p| p[k])
            .fold(f32::INFINITY, f32::min)
            .floor();
        for p in &mut points {
            p[k] -= offset;
        }
    }
    Patch {
        material: face.material,
        projection: Some(axes),
        parameters: [flags as f64, value as f64, 0.],
        width: N / 3,
        height: 3,
        points: points.to_vec(),
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f64 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| f64::from(x - y).powi(2))
        .sum::<f64>()
        .sqrt()
}
