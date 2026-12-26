use crate::{
    brush::{Point, cross, dot, sub},
    bsp::Bounds,
    map::Patch,
};
use std::{array::from_fn, collections::HashMap};

fn position(&[x, y, z, ..]: &[f32; 5]) -> Point {
    [x, y, z].map(f64::from)
}

fn midpoint(a: Point, b: Point) -> Point {
    from_fn(|i| (a[i] + b[i]) * 0.5)
}

fn split(a: Point, b: Point, c: Point) -> [Point; 3] {
    let left = midpoint(a, b);
    let right = midpoint(b, c);
    [left, midpoint(left, right), right]
}

fn squared_distance(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    dot(d, d)
}

// 004295d3 writes only the final (Z) iteration into slot 0, 2, ...
// of the previous horizontal test's vectors. The two edge vectors are
// adjacent, so slot 4 of the outgoing edge aliases slot 1 of the incoming
// edge. Model only the values read by the test, never out-of-bounds writes.
#[derive(Default)]
pub(crate) struct SpanTest {
    edges: [f64; 6],
    center: Point,
}

impl SpanTest {
    fn exceeds(&mut self, a: Point, b: Point, c: Point, slot: Option<usize>, limit: f64) -> bool {
        let right = stored(sub(c, b));
        let left = stored(sub(b, a));
        let center = stored(split(a, b, c)[1]);
        if let Some(k) = slot {
            if k < 3 {
                self.center[k] = center[2];
                self.edges[3 + k] = left[2];
            }
            if k < 6 {
                self.edges[k] = right[2];
            }
        } else {
            self.edges[..3].copy_from_slice(&right);
            self.edges[3..].copy_from_slice(&left);
            self.center = center;
        }
        self.edges
            .as_chunks::<3>()
            .0
            .iter()
            .any(|&v| dot(v, v) > limit * limit)
            || squared_distance(b, self.center) > 64.
    }

    // 00428ef0 splits a span in every row when any row exceeds the length
    // or curvature threshold. Retry the left half before advancing.
    // 004319c0 uses the first occurrence of each control ordinal for atlas UVs.
    pub(crate) fn subdivide(
        &mut self,
        rows: &mut [Vec<Point>],
        uv: &mut [Vec<Point>],
        limit: f64,
        cap: usize,
        legacy_vertical: bool,
    ) -> Vec<usize> {
        let mut ids: Vec<_> = (0..rows[0].len()).collect();
        let mut i = 1;
        while i + 1 < rows[0].len() {
            let split_span = rows.iter().any(|row| {
                let (a, b, c) = (row[i - 1], row[i], row[i + 1]);
                if cap == 128 {
                    return self.exceeds(a, b, c, legacy_vertical.then_some(i - 1), limit);
                }
                squared_distance(a, b) > limit * limit
                    || squared_distance(b, c) > limit * limit
                    || squared_distance(b, split(a, b, c)[1]) > 8. * 8.
            });
            if rows[0].len() + 2 > cap {
                break;
            }
            if split_span {
                let (left, center) = (ids[i - 1], ids[i]);
                ids.splice(i..=i, [left, center, center]);
                for row in rows.iter_mut().chain(uv.iter_mut()) {
                    // 00428e30 stores both half-edges before the center.
                    let left = stored(midpoint(row[i - 1], row[i]));
                    let right = stored(midpoint(row[i], row[i + 1]));
                    let points = [left, stored(midpoint(left, right)), right];
                    row.splice(i..=i, points);
                }
            } else {
                i += 2;
            }
        }
        ids
    }
}

pub(super) fn columns(patch: &Patch<'_>, extended: bool, legacy: bool) -> Vec<Vec<Point>> {
    let mut rows: Vec<Vec<_>> = patch
        .points
        .chunks_exact(patch.width)
        .map(|r| r.iter().map(position).collect())
        .collect();
    let cap = if extended { 128 } else { 64 };
    let mut test = SpanTest::default();
    test.subdivide(&mut rows, &mut [], 32., cap, false);
    let mut cols: Vec<Vec<_>> = (0..rows[0].len())
        .map(|x| rows.iter().map(|r| r[x]).collect())
        .collect();
    test.subdivide(&mut cols, &mut [], 32., cap, extended && legacy);
    cols
}

// 00428710 / 00428250. Smooth odd controls vertically then horizontally,
// searching up to three steps for noncoincident neighbours at poles.
pub(crate) fn normals(patch: &Patch<'_>) -> Vec<Point> {
    let (w, h) = (patch.width, patch.height);
    let mut p: Vec<_> = patch.points.iter().map(position).collect();
    for stride in [w, 1] {
        for i in 0..p.len() {
            let coordinate = if stride == w { i / w } else { i % w };
            if coordinate % 2 == 1 {
                // 00428710 writes each pass back into the float mesh.
                p[i] = stored(split(p[i - stride], p[i], p[i + stride])[1]);
            }
        }
    }
    let wrap_x = (0..h).all(|y| squared_distance(p[y * w], p[y * w + w - 1]) <= 1.);
    let wrap_y = (0..w).all(|x| squared_distance(p[x], p[(h - 1) * w + x]) <= 1.);
    let coordinate = |n: i32, len: usize, wrap: bool| {
        let len = len as i32;
        let n = if wrap && n < 0 {
            n + len - 1
        } else if wrap && n >= len {
            n - len + 1
        } else {
            n
        };
        (0..len).contains(&n).then_some(n as usize)
    };
    // Direction table at 00462294.
    let directions = [
        (0, 1),
        (1, 1),
        (1, 0),
        (1, -1),
        (0, -1),
        (-1, -1),
        (-1, 0),
        (-1, 1),
    ];
    // Both neighbor deltas (00428463) and triangle normals (004285c3)
    // multiply live Z by its stored copy and reload XYZ for scaling.
    let normalize = |raw: Point| {
        let [x, y, z] = stored(raw);
        let len = (raw[2] * z + y * y + x * x).sqrt();
        (len > 0.).then(|| stored([x, y, z].map(|v| v / len)))
    };
    (0..p.len())
        .map(|i| {
            let neighbours = directions.map(|(dx, dy)| {
                (1..=3).find_map(|step| {
                    let x = coordinate((i % w) as i32 + dx * step, w, wrap_x)?;
                    let y = coordinate((i / w) as i32 + dy * step, h, wrap_y)?;
                    normalize(sub(p[y * w + x], p[i]))
                })
            });
            let mut sum = [0.; 3];
            for k in 0..8 {
                if let (Some(a), Some(b)) = (neighbours[(k + 1) % 8], neighbours[k]) {
                    let Some(n) = normalize(cross(a, b)) else {
                        continue;
                    };
                    sum = from_fn(|j| sum[j] + n[j]);
                }
            }
            let len = dot(sum, sum).sqrt();
            if len == 0. {
                return [0.; 3];
            }
            // 0042864a spills Y for the final scaling only.
            sum[1] = f64::from(sum[1] as f32);
            sum.map(|v| v / len)
        })
        .collect()
}

fn stored(p: Point) -> Point {
    p.map(|v| f64::from(v as f32))
}

// 00428a40 / 004289f0: shared LOD bounds for the connected component
// of patches whose controls match within one unit along each axis.
pub(super) fn group_bounds(patches: &[Patch<'_>]) -> Vec<Bounds> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<_> = (0..patches.len()).collect();
    let mut cells: HashMap<[i64; 3], Vec<(usize, Point)>> = HashMap::new();
    for (i, patch) in patches.iter().enumerate() {
        if patches.len() == 1 {
            break;
        }
        for p in patch.points.iter().map(position) {
            let cell = p.map(|x| x.floor() as i64);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let key = from_fn(|k| cell[k].saturating_add([dx, dy, dz][k]));
                        if let Some(others) = cells.get(&key) {
                            for &(j, q) in others {
                                if sub(p, q).iter().all(|d| d.abs() < 1.) {
                                    let a = root(&mut parent, i);
                                    let b = root(&mut parent, j);
                                    parent[a] = b;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
        for p in patch.points.iter().map(position) {
            cells
                .entry(p.map(|x| x.floor() as i64))
                .or_default()
                .push((i, p));
        }
    }
    let mut bounds = vec![Bounds::empty(); patches.len()];
    // 00428c90 scans the prepended patch list. The first equal extreme
    // determines the sign of zero for the whole group (af, patches 42–44).
    for (i, patch) in patches.iter().enumerate().rev() {
        let group = root(&mut parent, i);
        for p in patch.points.iter().map(position) {
            bounds[group].include(p);
        }
    }
    (0..patches.len())
        .map(|i| bounds[root(&mut parent, i)])
        .collect()
}
