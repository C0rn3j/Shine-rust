//! Collect shared edges on the compiler's eighth-unit vertex lattice.
use crate::brush::Point;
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
pub(super) struct Edges(HashMap<Line, BTreeMap<i64, Vertex>>);

impl Edges {
    pub fn register(&mut self, polygon: &[Point]) -> Result<(), String> {
        for (i, &p) in polygon.iter().enumerate() {
            let a = snap(p);
            let b = snap(polygon[(i + 1) % polygon.len()]);
            let Some((key, k)) = line(a, b) else { continue };
            let row = self.0.entry(key).or_default();
            row.insert(a[k], a);
            row.insert(b[k], b);
            if self.0.len() > 65536 {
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
            if let Some(row) = self.0.get(&key) {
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
