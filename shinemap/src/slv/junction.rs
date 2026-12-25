//! Collect shared edges on the compiler's eighth-unit vertex lattice.
use crate::{
    brush::{Point, dot, sub, unit},
    map::Patch,
};
use std::collections::{BTreeMap, HashMap};

type Vertex = [i64; 3];
type Line = (Vertex, Vertex);

fn snap(p: Point) -> Vertex {
    p.map(|v| (v * 8. + 0.5).floor() as i64)
}
fn point(p: Vertex) -> Point {
    p.map(|v| v as f64 / 8.)
}

fn gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

// A primitive direction and the moment about the origin are invariant
// along a line. Canonicalize the direction so opposite edges share a key.
fn line(a: Vertex, b: Vertex) -> Option<(Line, usize)> {
    let d: Vertex = std::array::from_fn(|i| b[i] - a[i]);
    let axis = d.iter().position(|&x| x != 0)?;
    let divisor = d.map(i64::abs).into_iter().fold(0, gcd) * d[axis].signum();
    let u = d.map(|x| x / divisor);
    let moment = std::array::from_fn(|i| {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        a[j] * u[k] - a[k] * u[j]
    });
    Some(((u, moment), axis))
}

#[derive(Default)]
pub(super) struct Edges {
    lines: HashMap<Line, (usize, BTreeMap<i64, Vertex>)>,
    axial: usize,
    disabled: bool,
}

impl Edges {
    pub fn new(options: super::BspOptions) -> Self {
        Self {
            disabled: options.no_tjunctions,
            ..Default::default()
        }
    }

    // 0042d820 stores a temporary edge number in lightmap S. Surfaces
    // without an atlas allocation retain it in the final vertex record.
    pub fn number(&self, a: Point, b: Point) -> f32 {
        line(snap(a), snap(b))
            .and_then(|(key, _)| {
                self.lines
                    .get(&key)
                    .map(|(id, _)| if axial(key.0) { *id } else { self.axial + id })
            })
            .unwrap_or(0) as f32
    }
    // 0042d230 only registers straight quadratic spans on the four borders.
    // The middle control is a curvature test, never a split vertex.
    pub fn register_patch(&mut self, patch: &Patch<'_>) -> Result<(), String> {
        if self.disabled {
            return Ok(());
        }
        let (w, h) = (patch.width, patch.height);
        for (start, stride, len) in [(0, 1, w), ((h - 1) * w, 1, w), (0, w, h), (w - 1, w, h)] {
            for i in (0..len - 2).step_by(2) {
                let [a, b, c] = [i, i + 1, i + 2].map(|j| {
                    let [x, y, z, ..] = patch.points[start + j * stride];
                    [x, y, z].map(f64::from)
                });
                let Ok(axis) = unit(sub(c, a)) else { continue };
                let delta = sub(b, a);
                let t = dot(axis, delta);
                let residual = sub(delta, axis.map(|v| v * t));
                if dot(residual, residual) < 0.01 {
                    if a.into_iter().chain(c).any(|x| x.abs() > 32768.) {
                        return Err("patch edge outside map bounds".into());
                    }
                    self.register(&[a, c])?;
                }
            }
        }
        Ok(())
    }

    pub fn register(&mut self, polygon: &[Point]) -> Result<(), String> {
        if self.disabled {
            return Ok(());
        }
        for (i, &p) in polygon.iter().enumerate() {
            let a = snap(p);
            let b = snap(polygon[(i + 1) % polygon.len()]);
            let Some((key, k)) = line(a, b) else { continue };
            // 0042cde0 defers diagonal edges until after all axial lines.
            let count = self.lines.len();
            let (_, row) = self.lines.entry(key).or_insert_with(|| {
                let id = if axial(key.0) {
                    self.axial += 1;
                    self.axial - 1
                } else {
                    count - self.axial
                };
                (id, BTreeMap::new())
            });
            row.insert(a[k], a);
            row.insert(b[k], b);
            if self.lines.len() > 65536 {
                return Err("more than 65536 T-junction lines".into());
            }
        }
        Ok(())
    }

    pub fn split(&self, polygon: &[Point]) -> Result<Vec<Point>, String> {
        let mut points = Vec::new();
        for (i, &p) in polygon.iter().enumerate() {
            let a = snap(p);
            let b = snap(polygon[(i + 1) % polygon.len()]);
            let Some((key, k)) = line(a, b) else { continue };
            points.push(point(a));
            if let Some((_, row)) = self.lines.get(&key) {
                let range = row.range(a[k].min(b[k]) + 1..a[k].max(b[k]));
                if a[k] < b[k] {
                    points.extend(range.map(|(_, v)| point(*v)));
                } else {
                    points.extend(range.rev().map(|(_, v)| point(*v)));
                }
            }
            if points.len() > 256 {
                return Err("T-junction repair exceeds 256 vertices".into());
            }
        }
        if points.len() < 3 {
            return Err("degenerate face after vertex snapping".into());
        }
        Ok(points)
    }
}

fn axial(direction: Vertex) -> bool {
    direction.into_iter().filter(|&x| x != 0).count() == 1
}

#[test]
fn patch_border_registers_only_straight_span_endpoints() {
    let mut patch = Patch {
        width: 5,
        height: 3,
        material: b"grid",
        parameters: [0.; 3],
        points: Vec::new(),
    };
    for y in 0..3 {
        for x in 1..=5 {
            patch
                .points
                .push([x as f32 * 8., y as f32 * 8., 0., 0., 0.]);
        }
    }
    patch.points[1][2] = 0.09;
    patch.points[3][2] = 0.11;
    let mut edges = Edges::default();
    edges.register_patch(&patch).unwrap();
    let [a, b, c] = [[0., 0., 0.], [48., 0., 0.], [0., 0., 8.]];
    assert_eq!(
        edges.split(&[a, b, c]).unwrap(),
        [a, [8., 0., 0.], [24., 0., 0.], b, c]
    );
}

#[test]
fn shared_diagonal_keeps_each_winding_order() {
    let a = [0., 0., 0.];
    let b = [32., 16., 8.];
    let c = [16., 8., 4.];
    let d = [0., 0., 32.];
    let mut edges = Edges::default();
    edges.register(&[a, b, d]).unwrap();
    edges.register(&[b, c, [32., 0., 0.]]).unwrap();
    assert_eq!(edges.split(&[a, b, d]).unwrap(), [a, c, b, d]);
    assert_eq!(edges.split(&[b, a, d]).unwrap(), [b, c, a, d]);
}
