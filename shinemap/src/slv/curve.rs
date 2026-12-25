//! Convert axial six-sided curve brushes before the first BSP (00426b60).
use super::{draw, materials::Materials};
use crate::{
    brush::Brush,
    map::{Face, Patch},
};

pub(super) fn convert<'a>(
    brush: &Brush,
    faces: &[Face<'a>],
    materials: &Materials,
    legacy: bool,
) -> Result<Vec<Patch<'a>>, String> {
    if brush.sides.len() != 6 || faces.len() != 6 {
        return Err("curved brush requires six axial sides".into());
    }
    let mut corners = Vec::new();
    let mut rounds = Vec::new();
    let mut caps = Vec::new();
    let mut invert = false;
    for (i, side) in brush.sides.iter().enumerate() {
        let face = &faces[side.source.ok_or("curved brush has a bevel")?];
        let flags = face.overrides.unwrap_or_default()[1];
        invert |= flags & 0x6000 != 0 && flags & 0x100000 != 0;
        match flags & 0x4e000 {
            0 => (),
            0x2000 => corners.push(i),
            0x4000 => rounds.push(i),
            0x8000 | 0x40000 => caps.push(i),
            _ => return Err(format!("unsupported curved side flags {flags:#x}")),
        }
    }
    let mut patches = Vec::new();
    let active = corners.iter().chain(&rounds).min().copied();
    if let Some(i) = active {
        let Some((body, axis, reverse)) =
            sweep(brush, faces, materials, legacy, &corners, &rounds, invert)
        else {
            // 00426b60 warns and discards a zero-sized patch, leaving
            // its already interned planes and textures in the archive.
            if legacy && caps.is_empty() {
                eprintln!("ShineMap: skipping curved brush with unsupported side combination");
                return Ok(Vec::new());
            }
            return Err("unsupported curved brush side combination".into());
        };
        patches.push((i, body));
        if !caps.is_empty()
            && (corners.len() + rounds.len() >= 5 || caps.iter().any(|c| c / 2 != axis))
        {
            return Err("curve cap must be perpendicular to the sweep".into());
        }
        for cap in caps {
            let body = &patches[0].1;
            let mut rim = body.points[..body.width].to_vec();
            if reverse ^ (body.width == 5) ^ (cap % 2 == 0) {
                rim.reverse();
            }
            let face = &faces[brush.sides[cap].source.unwrap()];
            if face.overrides.unwrap_or_default()[1] & 0x40000 != 0 && rim.len() >= 5 {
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
    } else {
        return Err("curved brush has no marked sides".into());
    }
    patches.sort_by_key(|(i, _)| *i);
    Ok(patches.into_iter().map(|(_, patch)| patch).collect())
}

fn sweep<'a>(
    brush: &Brush,
    faces: &[Face<'a>],
    materials: &Materials,
    legacy: bool,
    corners: &[usize],
    rounds: &[usize],
    invert: bool,
) -> Option<(Patch<'a>, usize, bool)> {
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
    let lo = brush.mins.map(|x| x as f32);
    let hi = brush.maxs.map(|x| x as f32);
    let mid = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let levels = [lo, mid, hi];
    let [x, y, z] = axes;
    let width = profile.len();
    let mut points = Vec::new();
    let pole = |h: usize, v: f32| [mid[0], mid[1], levels[h][2], 0., v];
    if sphere {
        points.resize(width, pole(0, -1.));
    }
    for row in 0..if dome { 2 } else { 3 } {
        let mut u = 0.;
        let mut prev: Option<[f32; 3]> = None;
        for &[mut a, mut b] in profile {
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
            let mut xyz = mid;
            xyz[x] = levels[a][x];
            xyz[y] = levels[b][y];
            let step = if dome && corners.is_empty() {
                row * 2
            } else {
                row
            };
            xyz[z] = levels[if reverse { 2 - step } else { step }][z];
            // 00406a10 passes corner +0xec twice to the fourth
            // quad average, pulling control 13 toward the open end.
            if legacy && corners == [0, 1, 2, 3, 4] && points.len() == 13 {
                xyz[z] = (mid[z] + hi[z]) * 0.5;
            }
            if let Some(p) = prev {
                u += distance(p, xyz);
            }
            prev = Some(xyz);
            points.push([
                xyz[0],
                xyz[1],
                xyz[2],
                u / sw,
                (xyz[z] - if reverse { hi[z] } else { lo[z] }).abs() / sh,
            ]);
        }
    }
    if dome {
        let mut tip = mid;
        tip[z] = if reverse { lo[z] } else { hi[z] };
        let [a, b, c, _, v] = points[width];
        let end = v + distance([a, b, c], tip) / sh;
        for i in width..2 * width {
            points.push([tip[0], tip[1], tip[2], points[i][3], end]);
        }
    }
    if sphere {
        points.resize(width * 5, pole(2, 1. + (hi[z] - lo[z]) / sh));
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
            parameters: [flags as f32, value as f32, 0.],
            points,
        },
        z,
        reverse,
    ))
}

// 00425f10 and the cap branches of the 2A, 2A1B and 4B builders.
fn project_cap<'a>(
    brush: &Brush,
    faces: &[Face<'a>],
    materials: &Materials,
    index: usize,
    rim: &[[f32; 5]],
) -> Patch<'a> {
    let side = &brush.sides[index];
    let face = &faces[side.source.unwrap()];
    let [_, flags, _] = face.overrides.unwrap_or_default();
    let lo = brush.mins.map(|x| x as f32);
    let hi = brush.maxs.map(|x| x as f32);
    let mid = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let levels = [lo, mid, hi];
    let z = index / 2;
    let [x, y] = match z {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let mut grid = [[0.; 3]; 9];
    for (i, p) in grid.iter_mut().enumerate() {
        let row = i / 3;
        let col = i % 3;
        match rim.len() {
            0 => {
                let right = (col == 2) ^ matches!(index, 1 | 2 | 5);
                p[x] = levels[2 * usize::from(right)][x];
                p[y] = levels[2 - row][y];
            }
            3 => {
                for k in [x, y] {
                    p[k] = if flags & 0x40000 != 0 {
                        rim[if col == 0 { row } else { 1 }][k]
                    } else if col == 2 {
                        rim[row][k]
                    } else {
                        lo[k] + hi[k] - rim[1][k]
                    };
                }
            }
            5 => {
                let v = match col {
                    0 => rim[2],
                    1 if row == 1 => [mid[0], mid[1], mid[2], 0., 0.],
                    1 => rim[1 + row],
                    _ if row == 1 => std::array::from_fn(|k| (rim[0][k] + rim[4][k]) * 0.5),
                    _ => rim[row * 2],
                };
                p.copy_from_slice(&v[..3]);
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
                p[x] = levels[if matches!(index, 0 | 3) { 2 - a } else { a }][x];
                p[y] = levels[b][y];
            }
            _ => unreachable!(),
        }
        p[z] = levels[2 * (index % 2)][z];
    }
    if (index == 4 && rim.len() == 9) ^ (flags & 0x100000 != 0) {
        for i in 0..3 {
            grid.swap(i, 6 + i);
        }
    }
    projected_grid(brush, face, materials, index, grid)
}

// 00405590 emits two strips for a cylinder. Patch preparation reverses
// their order. A vault already provides the five controls of one strip.
fn outer_caps<'a>(
    brush: &Brush,
    face: &Face<'a>,
    materials: &Materials,
    index: usize,
    rim: &[[f32; 5]],
) -> Vec<Patch<'a>> {
    let z = index / 2;
    let [x, y] = match z {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let lo = brush.mins.map(|x| x as f32);
    let hi = brush.maxs.map(|x| x as f32);
    let mid = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let levels = [lo, mid, hi];
    let mut result = Vec::new();
    for half in 0..if rim.len() == 9 { 2 } else { 1 } {
        let mut grid = [[0.; 3]; 15];
        for (i, p) in grid.iter_mut().enumerate() {
            let col = if i < 5 { i } else { (i % 5).clamp(1, 3) };
            if rim.len() == 5 {
                p.copy_from_slice(&rim[col][..3]);
            } else {
                let [a, b] = [[0, 2], [0, 0], [1, 0], [2, 0], [2, 2]][col];
                p[x] = levels[if matches!(index, 1 | 2 | 5) ^ (half == 0) {
                    2 - a
                } else {
                    a
                }][x];
                p[y] = levels[if half == 0 { 2 - b } else { b }][y];
            }
            p[z] = levels[2 * (index % 2)][z];
        }
        if half == 0 && face.overrides.unwrap_or_default()[1] & 0x100000 != 0 {
            for i in 0..5 {
                grid.swap(i, 10 + i);
            }
        }
        result.push(projected_grid(brush, face, materials, index, grid));
    }
    result
}

// 00427bb0 stores normalized texels, then removes whole repeats.
fn projected_grid<'a, const N: usize>(
    brush: &Brush,
    face: &Face<'a>,
    materials: &Materials,
    index: usize,
    grid: [[f32; 3]; N],
) -> Patch<'a> {
    let [_, flags, value] = face.overrides.unwrap_or_default();
    let axes = draw::projection(brush.sides[index].plane.normal, face.texture);
    let size = materials.size(face.material);
    let mut points = grid.map(|[x, y, z]| {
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
        parameters: [flags as f32, value as f32, 0.],
        width: N / 3,
        height: 3,
        points: points.to_vec(),
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| f64::from(x - y).powi(2))
        .sum::<f64>()
        .sqrt() as f32
}
