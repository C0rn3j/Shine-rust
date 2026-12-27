//! Collect shared edges per model. Planar vertices snap to eighths, but
//! straight patch borders contribute their actual floating-point endpoints.
use crate::{
    brush::{Point, cross, dot, sub, unit},
    map::Patch,
};
use std::collections::{BTreeMap, HashMap, VecDeque};

const TOLERANCE: f64 = 0.25;
pub(super) fn snap(p: Point) -> Point {
    // Draw surfaces read stored float corners. Keep the underlying BSP
    // coordinates precise for subsequent splits and outer portal bounds.
    p.map(|v| (stored(v) * 8. + 0.5).floor() / 8.)
}
fn stored(x: f64) -> f64 {
    f64::from(x as f32)
}

struct Line {
    start: Point,
    dir: Point,
    planes: [(Point, f64); 2],
    vertices: BTreeMap<i32, Point>,
}

// Monotonic signed key for finite f32 projections, combining both zeros.
fn key(t: f64) -> i32 {
    let bits = (t.abs() as f32).to_bits() as i32;
    if t < 0. { -bits } else { bits }
}

impl Line {
    fn new(start: Point, dir: Point) -> Self {
        // BuildOrthonormalBasis (0044f600).
        let seed = [dir[2], -dir[0], dir[1]];
        let projection = dot(seed, dir);
        let residual = sub(seed, dir.map(|x| x * projection)).map(stored);
        let right = unit(residual).unwrap_or([0.; 3]).map(stored);
        let planes = [right, cross(right, dir).map(stored)].map(|n| (n, stored(dot(n, start))));
        Self {
            start,
            dir,
            planes,
            vertices: BTreeMap::new(),
        }
    }
    fn contains(&self, p: Point) -> bool {
        self.planes
            .iter()
            .all(|&(n, d)| (dot(n, p) - d).abs() <= TOLERANCE)
    }
    fn distance(&self, p: Point) -> f64 {
        stored(dot(sub(p, self.start), self.dir))
    }
    fn insert(&mut self, p: Point) {
        // 0042cd10 keeps the first representative; the duplicate test
        // is strict, unlike the inclusive two-plane membership test.
        let t = self.distance(p);
        if self
            .vertices
            .range(key(t - TOLERANCE)..=key(t + TOLERANCE))
            .all(|(_, q)| (self.distance(*q) - t).abs() >= TOLERANCE)
        {
            self.vertices.insert(key(t), p);
        }
    }
}

enum Corner {
    Face(usize),
    Patch(usize, usize),
}

struct Segment {
    corner: Option<Corner>,
    a: Point,
    b: Point,
    dir: Point,
    length: f32,
}

// 0042d800 returns -1 or 0, never +1. In the CRT sort at 00453bde
// the forward scan therefore always reaches the end, and the short
// selection sort (00453d32) always swaps the first item with the last.
fn order_diagonals(mut items: &mut [Segment]) {
    while items.len() > 8 {
        items.swap(0, items.len() / 2);
        let pivot = items[0].length;
        let end = items.iter().rposition(|s| s.length < pivot).unwrap_or(0);
        items.swap(0, end);
        items = &mut items[..end];
    }
    if !items.is_empty() {
        items.rotate_left(1);
    }
}

pub(super) struct Vertex {
    pub position: Point,
    pub edge: f32,
    pub interpolation: Option<(Point, Point, f64)>,
}

#[derive(Default)]
pub(super) struct Edges {
    lines: Vec<Line>,
    axial: HashMap<(usize, i32, i32), Vec<usize>>,
    oblique: Vec<usize>,
    deferred: Vec<Segment>,
    // Both world and inline emission consume faces in registration order.
    corners: VecDeque<Option<usize>>,
    patch_count: usize,
    patch_starts: Vec<usize>,
    patch_edges: Vec<(usize, usize, usize)>,
    // 0042d3d0 / 0042e790 reuse the same stack buffer across models.
    // Preserve only IDs written by earlier corners in this build.
    pub scratch_edges: Vec<f32>,
    disabled: bool,
    legacy_bugs: bool,
    rotate_after_split: bool,
}

impl Edges {
    pub fn new(options: super::BspOptions) -> Self {
        Self {
            disabled: options.no_tjunctions,
            legacy_bugs: options.legacy_bugs,
            rotate_after_split: options.format == super::Format::V51,
            ..Default::default()
        }
    }

    // Index axial lines by their two fixed coordinates. Search neighboring
    // cells in both dimensions, retaining the earliest qualifying line.
    fn find(&self, a: Point, b: Point) -> Option<usize> {
        let mut best = None;
        let mut consider = |id: usize| {
            if best.is_none_or(|old| id < old)
                && self.lines[id].contains(a)
                && self.lines[id].contains(b)
            {
                best = Some(id);
            }
        };
        for axis in 0..3 {
            let (j, k) = ((axis + 1) % 3, (axis + 2) % 3);
            if (a[j] - b[j]).abs() > 2. * TOLERANCE || (a[k] - b[k]).abs() > 2. * TOLERANCE {
                continue;
            }
            let cells =
                |x: f64| ((x - TOLERANCE).floor() as i32)..=((x + TOLERANCE).floor() as i32);
            for x in cells(a[j]) {
                for y in cells(a[k]) {
                    if let Some(ids) = self.axial.get(&(axis, x, y)) {
                        for &id in ids {
                            consider(id);
                        }
                    }
                }
            }
        }
        for &id in &self.oblique {
            consider(id);
        }
        best
    }

    fn add(&mut self, s: Segment) -> Result<(), String> {
        let Segment { a, b, dir, .. } = s;
        let id = if let Some(id) = self.find(a, b) {
            id
        } else {
            let id = self.lines.len();
            if id >= 65536 {
                return Err("more than 65536 T-junction lines".into());
            }
            if let Some(i) = (0..3).find(|&i| dir[(i + 1) % 3] == 0. && dir[(i + 2) % 3] == 0.) {
                self.axial
                    .entry((
                        i,
                        a[(i + 1) % 3].floor() as i32,
                        a[(i + 2) % 3].floor() as i32,
                    ))
                    .or_default()
                    .push(id);
            } else {
                self.oblique.push(id);
            }
            self.lines.push(Line::new(a, dir));
            id
        };
        match s.corner {
            Some(Corner::Face(i)) => self.corners[i] = Some(id),
            Some(Corner::Patch(p, i)) => self.patch_edges.push((p, i, id)),
            None => (),
        }
        self.lines[id].insert(a);
        self.lines[id].insert(b);
        Ok(())
    }

    fn measure(a: Point, b: Point) -> (Point, f64) {
        // 0042ce07 multiplies live Z by its stored copy. The edge length
        // stays in the FPU through normalization, then rounds for sorting.
        let raw = sub(b, a);
        let delta = raw.map(stored);
        let [x, y, z] = delta;
        (delta, (raw[2] * z + y * y + x * x).sqrt())
    }

    fn segment(&mut self, a: Point, b: Point, corner: Option<Corner>) -> Result<(), String> {
        let (delta, magnitude) = Self::measure(a, b);
        let length = magnitude as f32;
        if length < 0.1 {
            return Ok(());
        }
        let scale = magnitude.recip();
        let dir = delta.map(|v| stored(v * scale));
        let mut segment = Segment {
            a,
            b,
            dir,
            length,
            corner,
        };
        if dir.iter().sum::<f64>().abs() == 1. {
            // 0042d230 ignores the immediate return for patch borders.
            if matches!(segment.corner, Some(Corner::Patch(..))) {
                segment.corner = None;
            }
            return self.add(segment);
        }
        if self.deferred.len() >= 65536 {
            return Err("more than 65536 deferred T-junction edges".into());
        }
        self.deferred.push(segment);
        Ok(())
    }

    pub fn finish(&mut self) -> Result<(), String> {
        let mut deferred = std::mem::take(&mut self.deferred);
        order_diagonals(&mut deferred);
        for segment in deferred {
            self.add(segment)?;
        }
        Ok(())
    }
    pub fn emitting_patch(&mut self, byte_offset: usize) {
        if self.legacy_bugs && !self.disabled {
            self.patch_starts.push(byte_offset);
        }
    }

    // 0042d820 stores deferred line numbers at +20 even on patches.
    // A later lightmap allocation replaces them on lit receivers.
    pub fn write_patch_edges(&self, vertices: &mut [u8]) {
        for &(patch, control, id) in &self.patch_edges {
            let offset = self.patch_starts[patch] + control * 44 + 20;
            vertices[offset..offset + 4].copy_from_slice(&(id as f32).to_le_bytes());
        }
    }

    // 0042d230 only registers straight quadratic spans on the four borders.
    // The middle control is a curvature test, never a split vertex.
    pub fn register_patch(&mut self, patch: &Patch<'_>) -> Result<(), String> {
        if self.disabled {
            return Ok(());
        }
        let (w, h) = (patch.width, patch.height);
        let patch_index = self.patch_count;
        self.patch_count += 1;
        for (opposite, stride, len) in [((h - 1) * w, 1, w), (w - 1, w, h)] {
            for i in (0..len - 2).step_by(2) {
                for start in [0, opposite] {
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
                        let corner = self
                            .legacy_bugs
                            .then_some(Corner::Patch(patch_index, start + i * stride));
                        self.segment(a, c, corner)?;
                    }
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
            let corner = self.corners.len();
            self.corners.push_back(None);
            self.segment(
                p,
                polygon[(i + 1) % polygon.len()],
                Some(Corner::Face(corner)),
            )?;
        }
        Ok(())
    }

    pub fn split(&mut self, polygon: &[Point]) -> Result<Vec<Vertex>, String> {
        debug_assert!(self.deferred.is_empty());
        let mut points = Vec::new();
        for (i, &a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            // 0042d820 saves the line ID on the corner, including after
            // sorting diagonals. A (1,1,-1) direction is parallel to the
            // basis seed, so searching again can miss its own line.
            let id = if self.disabled {
                None
            } else {
                self.corners.pop_front().ok_or("unregistered draw corner")?
            };
            if a == b && !self.legacy_bugs {
                continue;
            }
            // 0042cde0 returns -1 before searching the line table for
            // short edges. A collapsed corner can lie on several lines.
            let short = self.legacy_bugs && !self.disabled && id.is_none();
            points.push(Vertex {
                position: a,
                edge: if short { -1. } else { id.unwrap_or(0) as f32 },
                interpolation: None,
            });
            if let Some(id) = id {
                let line = &self.lines[id];
                let (lo, hi) = (line.distance(a), line.distance(b));
                let first = points.len();
                for (_, &p) in line.vertices.range(key(lo.min(hi))..=key(lo.max(hi))) {
                    let t = line.distance(p);
                    if (t - lo).abs() <= 0.1 || (t - hi).abs() < 0.1 {
                        continue;
                    }
                    if points.len() >= 256 {
                        return Err("T-junction repair exceeds 256 vertices".into());
                    }
                    points.push(Vertex {
                        position: p,
                        edge: 0.,
                        interpolation: Some((a, b, (t - lo) / (hi - lo))),
                    });
                }
                if lo > hi {
                    points[first..].reverse();
                }
            }
            if points.len() > 256 {
                return Err("T-junction repair exceeds 256 vertices".into());
            }
        }
        // 0042d3d0 copies full corner records but leaves the lightmap
        // field untouched for inserted vertices. Reuse initialized slots
        // in pre-rotation order; only unlightmapped faces expose them.
        if self.legacy_bugs {
            if self.scratch_edges.len() < points.len() {
                self.scratch_edges.resize(points.len(), 0.);
            }
            for (p, slot) in points.iter_mut().zip(&mut self.scratch_edges) {
                if p.interpolation.is_some() {
                    p.edge = *slot;
                } else {
                    *slot = p.edge;
                }
            }
        }
        // A clipped sliver can collapse to a line on the eighth-unit grid.
        // Discard it before assigning surface IDs or leaf references.
        if points.len() < 3
            || !self.legacy_bugs
                && points[2..].iter().all(|v| {
                    let a = points[0].position;
                    crate::brush::cross(sub(points[1].position, a), sub(v.position, a)) == [0.; 3]
                })
        {
            return Ok(Vec::new());
        }
        // v51 0042e790 groups inserted vertices with their source edge.
        // Start where both adjacent vertices begin a new edge group.
        let n = points.len();
        if self.rotate_after_split
            && let Some(start) = (0..n).find(|&i| {
                points[(i + 1) % n].interpolation.is_none()
                    && points[(i + n - 1) % n].interpolation.is_none()
            })
        {
            points.rotate_left(start);
        }
        Ok(points)
    }
}

#[cfg(test)]
fn positions(edges: &mut Edges, polygon: &[Point]) -> Vec<Point> {
    edges.finish().unwrap();
    edges
        .split(polygon)
        .unwrap()
        .iter()
        .map(|v| v.position)
        .collect()
}

#[test]
fn draw_snap_reads_the_stored_split_intersection() {
    // halls brush 1132, cut by Z = -96 halfway along this edge.
    let y = (-1292.6868896484375 - 1292.688232421875) * 0.5;
    assert_eq!(stored(y), -1292.6875);
    assert_eq!(snap([760., y, -96.]), [760., -1292.625, -96.]);
}

#[test]
fn thin_clipped_faces_collapse_before_leaf_linking() {
    let mut edges = Edges {
        disabled: true,
        ..Default::default()
    };
    let polygon = [[0., 0., 0.], [8., 0., 0.], [4., 0.001, 0.]].map(snap);
    assert!(edges.split(&polygon).unwrap().is_empty());
    let mut legacy = Edges {
        disabled: true,
        legacy_bugs: true,
        ..Default::default()
    };
    assert_eq!(legacy.split(&polygon).unwrap().len(), 3);
    let repeated = [[0.; 3], [0.01, 0., 0.], [8., 0., 0.], [0., 8., 0.]].map(snap);
    let mut legacy = Edges {
        legacy_bugs: true,
        ..Default::default()
    };
    legacy.register(&repeated).unwrap();
    legacy.finish().unwrap();
    let corners = legacy.split(&repeated).unwrap();
    assert_eq!(corners.len(), 4);
    assert_eq!(corners[0].edge, -1.);
    assert_eq!(corners[1].edge, 0.);
    let mut edges = Edges::default();
    edges.register(&repeated).unwrap();
    edges.finish().unwrap();
    assert_eq!(edges.split(&repeated).unwrap().len(), 3);
}

#[test]
fn near_lines_keep_first_projected_vertex_and_both_plane_limits() {
    let mut edges = Edges::default();
    let (a, b, c) = ([0., -1., 0.], [16., -1., 0.], [0., -1., 16.]);
    edges.register(&[a, b, c]).unwrap();
    let p = [4., -1.25, 0.25];
    let q = [8., -1.25, 0.25];
    edges.segment(p, q, None).unwrap();
    // Both spans are axial so the first pair wins before diagonal sorting.
    edges
        .segment([4.125, -1., 0.], [4.25, -1., 0.], None)
        .unwrap();
    edges
        .segment([9., -1.251, 0.], [10., -1., 0.], None)
        .unwrap();
    edges.register(&[a, b, c]).unwrap();
    assert_eq!(
        positions(&mut edges, &[a, b, c]),
        [a, p, [4.25, -1., 0.], q, b, c]
    );
    let split = edges.split(&[a, b, c]).unwrap();
    assert_eq!(split[1].interpolation, Some((a, b, 0.25)));
}

#[test]
fn diagonal_parallel_to_basis_seed_keeps_registered_id() {
    let mut edges = Edges::default();
    let points = [[1664., 0., 384.], [1632., -32., 416.], [1664., 0., 416.]];
    edges.register(&points).unwrap();
    edges.finish().unwrap();
    assert_eq!(edges.find(points[0], points[1]), None);
    let id = edges.split(&points).unwrap()[0].edge as usize;
    assert_eq!(edges.lines[id].start, points[0]);
}

#[test]
fn diagonal_membership_checks_both_ends() {
    let mut edges = Edges::default();
    let a = [0., 0., 0.];
    let b = [32., 32., 0.];
    let c = [0., 0., 32.];
    edges.register(&[a, b, c]).unwrap();
    edges.finish().unwrap();
    assert!(edges.find([8., 8., 0.125], [16., 16., 0.125]).is_some());
    assert!(edges.find([8., 8., 0.125], [16., 16., 1.]).is_none());
}

#[test]
fn deferred_patch_edges_only_write_legacy_lightmap_u() {
    let patch = Patch {
        projection: None,
        width: 3,
        height: 3,
        material: b"grid",
        parameters: [0.; 3],
        points: (0..9)
            .map(|i| {
                let x = (i % 3) as f32;
                [x, x, (i / 3) as f32, 0., 0.]
            })
            .collect(),
    };
    for (legacy_bugs, no_tjunctions) in [(true, false), (true, true), (false, false)] {
        let mut edges = Edges::new(super::BspOptions {
            legacy_bugs,
            no_tjunctions,
            ..Default::default()
        });
        edges.register_patch(&patch).unwrap();
        edges.finish().unwrap();
        edges.emitting_patch(44);
        let mut vertices = [0; 440];
        edges.write_patch_edges(&mut vertices);
        let mut expected = [0; 440];
        if legacy_bugs && !no_tjunctions {
            // Both vertical lines register first. The two diagonal
            // borders are then processed in reverse registration order.
            expected[64..68].copy_from_slice(&3f32.to_le_bytes());
            expected[328..332].copy_from_slice(&2f32.to_le_bytes());
        }
        assert_eq!(vertices, expected);
    }
}

#[test]
fn patch_border_registers_only_straight_span_endpoints() {
    let mut patch = Patch {
        projection: None,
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
    edges.register(&[a, b, c]).unwrap();
    assert_eq!(
        positions(&mut edges, &[a, b, c]),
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
    edges.register(&[b, a, d]).unwrap();
    edges.register(&[b, c, [32., 0., 0.]]).unwrap();
    assert_eq!(positions(&mut edges, &[a, b, d]), [a, c, b, d]);
    assert_eq!(positions(&mut edges, &[b, a, d]), [b, c, a, d]);
}
