//! Alternate planar meshes for SES Params/TessSize (0042b100..0042baf0).
use crate::spck::word;

// XYZ, texture ST, lightmap ST. The pool leaves normal and color zero.
type Vertex = [f32; 7];

fn split(poly: &[Vertex], axis: usize, cut: f32) -> [Vec<Vertex>; 2] {
    let mut halves = [Vec::new(), Vec::new()];
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let da = f64::from(a[axis] - cut);
        let db = f64::from(b[axis] - cut);
        if da <= 0.1 {
            halves[0].push(a);
        }
        if da >= -0.1 {
            halves[1].push(a);
        }
        if (da < -0.1 && db > 0.1) || (da > 0.1 && db < -0.1) {
            let t = f64::from((da / (da - db)) as f32);
            let mut p = std::array::from_fn(|k| {
                let x = f64::from(a[k]);
                (x + (f64::from(b[k]) - x) * t) as f32
            });
            // The splitter negates the plane distance. At the origin the
            // dot product with the negative axis is +0, producing -0 here.
            p[axis] = if cut == 0. { -0. } else { cut };
            halves[0].push(p);
            halves[1].push(p);
        }
    }
    halves
}

fn weld(pool: &mut Vec<Vertex>, v: Vertex) -> Result<i32, String> {
    if let Some(i) = pool
        .iter()
        .position(|p| (0..3).all(|k| (f64::from(p[k]) - f64::from(v[k])).abs() <= 0.001))
    {
        return Ok(i as i32);
    }
    // The original 0x9000-byte vertex pool holds 1024 records.
    if pool.len() >= 1024 {
        return Err("TessSize exceeds 1024 vertices per face".into());
    }
    pool.push(v);
    Ok(pool.len() as i32 - 1)
}

pub(super) fn append(
    vertices: &mut Vec<u8>,
    indices: &mut Vec<u8>,
    first: usize,
    grid: u32,
) -> Result<[i32; 4], String> {
    let start = vertices.len() / 44;
    let offset = indices.len() / 4;
    let source: Vec<Vertex> = vertices[first * 44..]
        .as_chunks::<44>()
        .0
        .iter()
        .map(|v| std::array::from_fn(|k| f32::from_bits(word(v, k * 4))))
        .collect();
    let mut pending = vec![source];
    let mut pool = Vec::new();
    let mut local = Vec::new();
    let step = f64::from(grid);
    while let Some(poly) = pending.pop() {
        if !(3..=64).contains(&poly.len()) {
            return Err("invalid TessSize polygon (expected 3..64 vertices)".into());
        }
        // 0042b850 visits the low half first, restarting at X after each cut.
        let boundary = (0..3).find_map(|axis| {
            let lo = poly.iter().map(|p| p[axis]).fold(f32::INFINITY, f32::min);
            let hi = poly
                .iter()
                .map(|p| p[axis])
                .fold(f32::NEG_INFINITY, f32::max);
            let cut = (((f64::from(lo) + f64::from(0.1f32)) / step).floor() + 1.) * step;
            (cut < f64::from(hi) - f64::from(0.1f32)).then_some((axis, cut as f32))
        });
        if let Some((axis, cut)) = boundary {
            if pending.len() + local.len() / 3 + 2 > 2048 {
                return Err("TessSize exceeds 2048 triangles per face".into());
            }
            let [low, high] = split(&poly, axis, cut);
            pending.extend([high, low]);
            continue;
        }
        if local.len() / 3 + poly.len() - 2 > 2048 {
            return Err("TessSize exceeds 2048 triangles per face".into());
        }
        for pair in poly[1..].windows(2) {
            for v in [poly[0], pair[0], pair[1]] {
                local.push(weld(&mut pool, v)?);
            }
        }
    }
    if start + pool.len() > 0x80000 || offset + local.len() > 0x80000 {
        return Err("alternate geometry exceeds SLV limits".into());
    }
    let spans = [
        start as i32,
        pool.len() as i32,
        offset as i32,
        local.len() as i32,
    ];
    for v in pool {
        vertices.extend(v.into_iter().flat_map(f32::to_le_bytes));
        vertices.extend([0; 16]);
    }
    super::collision::words(indices, local);
    Ok(spans)
}

#[test]
fn weld_keeps_first_uv_and_checks_each_component() {
    let mut pool = vec![[0.; 7]];
    let mut v = [0.0009, -0.0009, 0.0009, 1., 2., 3., 4.];
    assert_eq!(weld(&mut pool, v), Ok(0));
    assert_eq!(pool[0], [0.; 7]);
    v[2] = 0.0011;
    assert_eq!(weld(&mut pool, v), Ok(1));
}

#[test]
fn split_interpolates_both_uv_pairs_and_shares_on_plane_vertices() {
    let a = [-2., 0., 0., 0., 0., 0., 0.];
    let b = [6., 0., 0., 4., 8., 12., 16.];
    let c = [0.05, 1., 0., 1., 1., 1., 1.];
    let p = [0., 0., 0., 1., 2., 3., 4.];
    assert_eq!(split(&[a, b, c], 0, 0.), [vec![a, p, c], vec![p, b, c]]);
}
