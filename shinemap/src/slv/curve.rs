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
) -> Result<Patch<'a>, String> {
    if brush.sides.len() != 6 || faces.len() != 6 {
        return Err("curved brush requires six axial sides".into());
    }
    let mut corners = Vec::new();
    let mut rounds = Vec::new();
    let mut invert = false;
    for (i, side) in brush.sides.iter().enumerate() {
        let face = &faces[side.source.ok_or("curved brush has a bevel")?];
        let flags = face.overrides.unwrap_or_default()[1];
        invert |= flags & 0x6000 != 0 && flags & 0x100000 != 0;
        match flags & 0x4e000 {
            0 => (),
            0x2000 => corners.push(i),
            0x4000 => rounds.push(i),
            _ => return Err(format!("unsupported curved side flags {flags:#x}")),
        }
    }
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
    let dome = matches!((corners.len(), rounds.len()), (5, 0) | (0, 5));
    let (axes, reverse, profile): ([usize; 3], bool, &[[usize; 2]]) =
        match (corners.as_slice(), rounds.as_slice()) {
            _ if dome => {
                let open = 15 - corners.iter().chain(&rounds).sum::<usize>();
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
            _ => return Err("unsupported curved brush side combination".into()),
        };
    let active = corners.first().or(rounds.first()).unwrap();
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
            if dome {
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
        if legacy || !sphere {
            for i in 0..width {
                points.swap(i, last + i);
            }
        } else {
            for i in 0..width {
                points.swap(i, last + i);
                points.swap(width + i, last - width + i);
            }
        }
    }
    Ok(Patch {
        projection: Some(draw::projection(side.plane.normal, face.texture)),
        material: face.material,
        width,
        height: points.len() / width,
        parameters: [flags as f32, value as f32, 0.],
        points,
    })
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| f64::from(x - y).powi(2))
        .sum::<f64>()
        .sqrt() as f32
}
