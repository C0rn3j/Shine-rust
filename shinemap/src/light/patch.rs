//! Quadratic patches use separate meshes for lightmap samples and shadow facets.
use super::*;
use crate::{map::Patch, slv::patch::grid::normals};

pub(super) struct Mesh {
    points: Vec<Point>,
    pub columns: Vec<usize>,
    pub rows: Vec<usize>,
}

fn midpoint(a: Point, b: Point) -> Point {
    scale(add(a, b), 0.5)
}

fn curve(a: Point, b: Point, c: Point) -> Point {
    midpoint(midpoint(a, b), midpoint(b, c))
}

// 00428ef0: retain the original control ordinal at each sample. 004319c0
// finds its first occurrence to assign each original vertex's atlas UV.
fn subdivide(lines: &mut [Vec<Point>], limit: f64) -> Vec<usize> {
    let mut ids: Vec<_> = (0..lines[0].len()).collect();
    let mut i = 1;
    while i + 1 < ids.len() && ids.len() + 2 <= 64 {
        let split = lines.iter().any(|line| {
            let (a, b, c) = (line[i - 1], line[i], line[i + 1]);
            length(sub(a, b)) > limit
                || length(sub(b, c)) > limit
                || length(sub(b, curve(a, b, c))) > 8.
        });
        if !split {
            i += 2;
            continue;
        }
        let (left, center) = (ids[i - 1], ids[i]);
        ids.splice(i..=i, [left, center, center]);
        for line in &mut *lines {
            let (a, b, c) = (line[i - 1], line[i], line[i + 1]);
            line.splice(i..=i, [midpoint(a, b), curve(a, b, c), midpoint(b, c)]);
        }
    }
    ids
}

impl Mesh {
    pub fn from_disk(s: &[u8], vertices: &[u8], limit: f64) -> Result<Self, String> {
        let [w, h] = [128, 132].map(|i| word(s, i) as usize);
        if [w, h].iter().any(|n| !(3..=65).contains(n) || n % 2 == 0)
            || w * h * 44 != vertices.len()
        {
            return Err("invalid patch lightmap control grid".into());
        }
        let mut lines: Vec<Vec<Point>> = vertices
            .as_chunks::<44>()
            .0
            .chunks_exact(w)
            .map(|line| line.iter().map(|v| vector(v, 0)).collect())
            .collect();
        if lines
            .iter()
            .flatten()
            .flatten()
            .any(|x| !x.is_finite() || x.abs() > 32768.)
        {
            return Err("patch control outside lighting bounds".into());
        }
        let columns = subdivide(&mut lines, limit);
        let mut transposed: Vec<Vec<Point>> = (0..columns.len())
            .map(|i| lines.iter().map(|line| line[i]).collect())
            .collect();
        let rows = subdivide(&mut transposed, limit);
        let mut points = Vec::with_capacity(rows.len() * columns.len());
        for y in 0..rows.len() {
            points.extend(transposed.iter().map(|column| column[y]));
        }
        Ok(Self {
            points,
            columns,
            rows,
        })
    }

    // 00428710 smooths odd controls before 00428250 computes normals.
    // The BSP normal helper includes that smoothing on its own private copy.
    pub fn samples(mut self, wide: bool) -> Vec<(Point, Point)> {
        let (width, height) = (self.columns.len(), self.rows.len());
        let patch = Patch {
            width,
            height,
            parameters: [0.; 3],
            material: b"",
            points: self
                .points
                .iter()
                .map(|&[x, y, z]| [x as f32, y as f32, z as f32, 0., 0.])
                .collect(),
        };
        for stride in [width, 1] {
            for i in 0..self.points.len() {
                let coordinate = if stride == 1 { i % width } else { i / width };
                if coordinate % 2 == 1 {
                    self.points[i] = curve(
                        self.points[i - stride],
                        self.points[i],
                        self.points[i + stride],
                    );
                }
            }
        }
        let samples: Vec<_> = self.points.into_iter().zip(normals(&patch)).collect();
        if !wide {
            return samples;
        }
        let vertical = double_and_transpose(&samples, width);
        double_and_transpose(&vertical, height)
    }
}

// 0043b6d0: copy the endpoints, generate two samples per interval,
// and normalize interpolated normals before processing the second axis.
fn double_and_transpose(samples: &[(Point, Point)], width: usize) -> Vec<(Point, Point)> {
    let mut result = Vec::with_capacity(samples.len() * 2);
    for x in 0..2 * width {
        for row in samples.chunks_exact(width) {
            let (p, n) = row[x / 2];
            if x == 0 || x == 2 * width - 1 {
                result.push((p, n));
            } else {
                let (q, m) = row[if x % 2 == 1 { x / 2 + 1 } else { x / 2 - 1 }];
                result.push((
                    add(scale(p, 0.75), scale(q, 0.25)),
                    normalized(add(scale(n, 3.), m)),
                ));
            }
        }
    }
    result
}

fn plane(a: Point, b: Point, c: Point) -> Option<Plane> {
    let normal = crate::brush::unit(cross(sub(c, a), sub(b, a))).ok()?;
    Some(Plane {
        normal,
        distance: dot(normal, a),
    })
}

impl Scene<'_> {
    // 004394c0 uses the unsmoothed mesh, accepting quads within 0.1 of
    // their plane. The same windings feed area sources at 00437e20.
    pub(super) fn patch_facets(
        &mut self,
        index: usize,
        mesh: Mesh,
        emission: Emission,
    ) -> Result<(), String> {
        let w = mesh.columns.len();
        for x in 0..w - 1 {
            for y in 0..mesh.rows.len() - 1 {
                let i = y * w + x;
                let [a, b, c, d] =
                    [i, i + w, i + w + 1, i + 1].map(|k| add(mesh.points[k], self.origins[index]));
                if let Some(first) = plane(a, b, c) {
                    if first.signed(d).abs() <= 0.1 {
                        self.patch_facet(index, first, &[a, b, c, d], emission)?;
                        continue;
                    }
                    self.patch_facet(index, first, &[a, b, c], emission)?;
                }
                if let Some(second) = plane(a, c, d) {
                    self.patch_facet(index, second, &[a, c, d], emission)?;
                }
            }
        }
        Ok(())
    }

    fn patch_facet(
        &mut self,
        index: usize,
        plane: Plane,
        points: &[Point],
        emission: Emission,
    ) -> Result<(), String> {
        self.sources
            .emitter(emission, points.iter().copied(), plane.normal)?;
        if emission.flags & 0x10 != 0 {
            return Ok(());
        }
        let facet = self.detail.len();
        if facet >= 1 << 20 {
            return Err("too many lighting facets".into());
        }
        self.detail.push(Facet::new(plane, points, Some(index)));
        // Patches don't split the tree. Register this facet on each side
        // of a BSP split touched by its convex hull.
        let mut nodes = vec![0];
        while let Some(id) = nodes.pop() {
            match &self.world.nodes[id] {
                Node::Leaf(leaf) => {
                    if leaf.cluster.is_some() {
                        self.patch_links += 1;
                        if self.patch_links > 1 << 23 {
                            return Err("too many patch lighting leaf references".into());
                        }
                        self.leaf_facets[id].push(facet);
                    }
                }
                Node::Split { plane, children } => {
                    let cut = self.world.planes.planes()[*plane as usize];
                    if points.iter().any(|&p| cut.signed(p) >= -0.1) {
                        nodes.push(children[0]);
                    }
                    if points.iter().any(|&p| cut.signed(p) <= 0.1) {
                        nodes.push(children[1]);
                    }
                }
            }
        }
        Ok(())
    }
}
