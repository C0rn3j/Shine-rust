//! Quadratic patches use separate meshes for lightmap samples and shadow facets.
use super::*;
use crate::{
    map::Patch,
    slv::patch::grid::{normals, subdivide},
};
mod v51;

pub(super) struct Mesh {
    points: Vec<Point>,
    uv: Vec<Point>,
    pub(super) atlas_uv: Vec<Point>,
    sample_normals: Vec<Point>,
    pub columns: Vec<usize>,
    pub rows: Vec<usize>,
}

fn midpoint(a: Point, b: Point) -> Point {
    scale(add(a, b), 0.5)
}

fn curve(a: Point, b: Point, c: Point) -> Point {
    midpoint(midpoint(a, b), midpoint(b, c))
}

// 00429140 leaves Y and Z from the last horizontal test intact when
// testing a vertical span. Alternate bend caps have a coincident middle
// row, so all columns can pass that test without a single vertical split.
fn unsplit_cap(lines: &[Vec<Point>], limit: f64) -> bool {
    let [top, middle, bottom] = lines else {
        return false;
    };
    let center = middle[0];
    let [.., a, b, c] = bottom.as_slice() else {
        return false;
    };
    let smooth = |a, b, c| stored(scale(add(add(a, c), scale(b, 2.)), 0.25));
    let [_, y, z] = smooth(*a, *b, *c);
    top.iter().zip(bottom).all(|(&a, &b)| {
        let test = [smooth(a, center, b)[2], y, z];
        length(sub(center, test)) <= 8.
            && (a[2] - center[2]).abs() <= limit
            && (b[2] - center[2]).abs() <= limit
    })
}

impl Mesh {
    pub fn lightmap(
        s: &[u8],
        vertices: &[u8],
        format: Format,
        legacy: bool,
        spacing: f64,
    ) -> Result<Self, String> {
        if format == Format::V51 {
            let mut mesh = Self::build(s, vertices, 999., false, 128, legacy, false)?;
            mesh.resample(Some(spacing), false);
            Ok(mesh)
        } else {
            Self::build(s, vertices, 20., false, 64, false, false)
        }
    }
    pub(super) fn volume_grid(
        s: &[u8],
        vertices: &[u8],
        legacy: bool,
        spacing: f64,
        filtered: bool,
    ) -> Result<Self, String> {
        let mut mesh = Self::build(s, vertices, 999., filtered, 128, legacy, true)?;
        // 0045c070 still builds occluders for vertex-lit patches, but
        // does not subdivide their facets into a receiver grid.
        mesh.resample((word(s, 44) != u32::MAX).then_some(spacing), true);
        Ok(mesh)
    }

    pub(super) fn take_facet_uv(&mut self) -> Vec<Point> {
        std::mem::take(&mut self.uv)
    }

    pub fn shadow(s: &[u8], vertices: &[u8], filtered: bool) -> Result<Self, String> {
        Self::build(s, vertices, 9999., filtered, 64, false, false)
    }
    fn build(
        s: &[u8],
        vertices: &[u8],
        limit: f64,
        filtered: bool,
        cap: usize,
        legacy_rows: bool,
        atlas: bool,
    ) -> Result<Self, String> {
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
        // 004394c0: split texture controls at the same parameters as XYZ.
        // Only geometry can trigger subdivision.
        // 00429080 interpolates both UV pairs. Keep each channel in
        // separate rows so neither can trigger geometric subdivision.
        let mut uv_lines = Vec::<Vec<Point>>::new();
        for (enabled, offset) in [(filtered, 12), (atlas, 20)] {
            if enabled {
                uv_lines.extend(
                    vertices
                        .as_chunks::<44>()
                        .0
                        .chunks_exact(w)
                        .map(|row| row.iter().map(|v| vector(v, offset)).collect::<Vec<_>>()),
                );
            }
        }
        let bend_cap = legacy_rows
            && w == 3
            && h == 3
            && [1, 2, 3, 4, 5, 7, 8]
                .into_iter()
                .all(|i| lines[i / 3][i % 3] == lines[1][1]);
        let columns = subdivide(&mut lines, &mut uv_lines, limit, cap, false);
        let mut transposed: Vec<Vec<Point>> = (0..columns.len())
            .map(|i| lines.iter().map(|line| line[i]).collect())
            .collect();
        let mut uv_columns = Vec::<Vec<Point>>::new();
        for channel in uv_lines.chunks_exact(h) {
            uv_columns.extend(
                (0..columns.len()).map(|i| channel.iter().map(|line| line[i]).collect::<Vec<_>>()),
            );
        }
        // v51 004295d3 writes only the Z result to the first component
        // of each test vector. Ordinary maps repeatedly split row one.
        let rows = if bend_cap && unsplit_cap(&lines, limit) {
            vec![0, 1, 2]
        } else {
            subdivide(&mut transposed, &mut uv_columns, limit, cap, legacy_rows)
        };
        let mut points = Vec::with_capacity(rows.len() * columns.len());
        let mut uv = Vec::new();
        let mut atlas_uv = Vec::new();
        let (texture, lightmap) = uv_columns.split_at(usize::from(filtered) * columns.len());
        for y in 0..rows.len() {
            points.extend(transposed.iter().map(|column| column[y]));
            uv.extend(texture.iter().map(|column| column[y]));
            atlas_uv.extend(lightmap.iter().map(|column| column[y]));
        }
        Ok(Self {
            sample_normals: Vec::new(),
            points,
            uv,
            atlas_uv,
            columns,
            rows,
        })
    }

    pub fn samples(mut self, wide: bool) -> Vec<(Point, Point)> {
        let (width, height) = (self.columns.len(), self.rows.len());
        if self.sample_normals.is_empty() {
            self.smooth();
        }
        expand_samples(
            self.points.into_iter().zip(self.sample_normals).collect(),
            width,
            height,
            wide,
        )
    }

    // 00428710 smooths odd controls before 00428250 computes normals.
    // The BSP normal helper includes that smoothing on its own private copy.
    fn smooth(&mut self) {
        let (width, height) = (self.columns.len(), self.rows.len());
        let patch = Patch {
            projection: None,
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
                    self.points[i] = stored(curve(
                        self.points[i - stride],
                        self.points[i],
                        self.points[i + stride],
                    ));
                }
            }
        }
        self.sample_normals = normals(&patch);
    }
}

fn expand_samples(
    mut samples: Vec<(Point, Point)>,
    width: usize,
    height: usize,
    wide: bool,
) -> Vec<(Point, Point)> {
    if !wide {
        return samples;
    }
    // Both passes read BakeVertex records, including the first pass on
    // normals computed in registers by the mesh builder.
    for (p, n) in &mut samples {
        *p = stored(*p);
        *n = stored(*n);
    }
    let vertical = double_and_transpose(&samples, width);
    double_and_transpose(&vertical, height)
}

// Some shipped patch grids (including even dimensions in both v51 maps)
// differ from 00428ef0. Even control ordinals mark the ends of each
// quadratic span in atlas space. Interior controls need not lie on the curve.
fn weights(knots: &[usize], count: usize) -> Result<Vec<(usize, Point)>, String> {
    if count < 2
        || knots.len() < 2
        || knots.first() != Some(&0)
        || knots.last() != Some(&(count - 1))
        || knots.windows(2).any(|p| p[0] >= p[1])
    {
        return Err("invalid patch lightmap endpoints".into());
    }
    let mut result = Vec::with_capacity(count);
    for (i, pair) in knots.windows(2).enumerate() {
        for j in pair[0]..pair[1] {
            let t = (j - pair[0]) as f64 / (pair[1] - pair[0]) as f64;
            result.push((2 * i, [(1. - t) * (1. - t), 2. * t * (1. - t), t * t]));
        }
    }
    result.push((2 * (knots.len() - 2), [0., 0., 1.]));
    Ok(result)
}

// Approximate archived layouts that neither known subdivision reproduces.
pub(super) fn archived_samples(
    s: &[u8],
    vertices: &[u8],
    wide: bool,
) -> Result<Vec<(Point, Point)>, String> {
    let [w, h] = [56, 60].map(|i| word(s, i) as usize);
    let width = word(s, 128) as usize;
    let axis = |k: usize, stride: usize, count: usize| {
        let origin = f64::from(word(s, 48 + 4 * k));
        let mut knots = Vec::new();
        for j in (0..word(s, 128 + 4 * k) as usize).step_by(2) {
            let uv = f32::from_bits(word(vertices, j * stride * 44 + 20 + 4 * k));
            let pos = f64::from(uv) * 128. - origin - 0.5;
            if !pos.is_finite() || pos < 0. || pos.fract() != 0. {
                return Err("invalid patch lightmap coordinate".into());
            }
            knots.push(pos as usize);
        }
        weights(&knots, count)
    };
    let xs = axis(0, 1, w)?;
    let ys = axis(1, width, h)?;
    let mut samples = Vec::with_capacity(w * h);
    for (y, wy) in ys {
        for &(x, wx) in &xs {
            let (mut p, mut n) = (BLACK, BLACK);
            for (j, b) in wy.into_iter().enumerate() {
                for (i, a) in wx.into_iter().enumerate() {
                    let offset = ((y + j) * width + x + i) * 44;
                    p = add(p, scale(vector(vertices, offset), a * b));
                    n = add(n, scale(vector(vertices, offset + 28), a * b));
                }
            }
            samples.push((p, normalized(n)));
        }
    }
    Ok(expand_samples(samples, w, h, wide))
}

#[test]
fn archived_even_patch_uses_span_endpoints() {
    let mut surface = [0u8; 136];
    for (offset, value) in [(48, 10u32), (52, 8), (56, 6), (60, 4), (128, 5), (132, 3)] {
        surface[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut vertices = Vec::new();
    for (y, v) in [0., 3., 3.].into_iter().enumerate() {
        for (x, u) in [0., 1., 2., 5., 5.].into_iter().enumerate() {
            let record = [
                x as f32,
                y as f32,
                0.,
                0.,
                0.,
                (10.5 + u) / 128.,
                (8.5 + v) / 128.,
                0.,
                0.,
                1.,
                0.,
            ];
            vertices.extend(record.into_iter().flat_map(f32::to_le_bytes));
        }
    }
    let samples = archived_samples(&surface, &vertices, false).unwrap();
    assert_eq!(samples.len(), 24);
    assert_eq!(samples[2].0, [2., 0., 0.]);
    assert_eq!(samples[23], ([4., 2., 0.], [0., 0., 1.]));
    assert_eq!(
        archived_samples(&surface, &vertices, true).unwrap().len(),
        96
    );
    assert!(weights(&[0, 0, 5], 6).is_err());
    assert!(weights(&[0, 2, 7], 6).is_err());
    vertices[20..24].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(archived_samples(&surface, &vertices, false).is_err());
}

// 0043b6d0 / 0043f820: copy the endpoints, generate two samples per
// interval and reload the weighted normal from floats before normalizing.
fn double_and_transpose(samples: &[(Point, Point)], width: usize) -> Vec<(Point, Point)> {
    let mut result = Vec::with_capacity(samples.len() * 2);
    for x in 0..2 * width {
        for row in samples.chunks_exact(width) {
            let (p, n) = row[x / 2];
            if x == 0 || x == 2 * width - 1 {
                result.push((p, n));
            } else {
                let (q, m) = row[if x % 2 == 1 { x / 2 + 1 } else { x / 2 - 1 }];
                let blend = |a, b| stored(add(scale(a, 0.75), scale(b, 0.25)));
                result.push((blend(p, q), stored(normalized(blend(n, m)))));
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
    // BuildLightingFacets calls slot +0x10 in the ProcTree vtable
    // (0047d450), which points to 00448500. The generated vertices are
    // translated by the effect origin, independently of brush models.
    pub(super) fn tree_facets(
        &mut self,
        textures: &[u8],
        surfaces: &[u8],
        materials: &Materials,
    ) -> Result<(), String> {
        let mut budget = 128_000;
        for (index, s) in surfaces.as_chunks::<136>().0.iter().enumerate() {
            if word(s, 8) != 4 {
                continue;
            }
            let tex = textures
                .as_chunks::<TEX_SIZE>()
                .0
                .get(word(s, 0) as usize)
                .ok_or("invalid tree texture")?;
            let Some(tree) = materials.tree(tex) else {
                continue;
            };
            tree.positions(&mut budget)?;
            let origin = vector(s, 64);
            let translate = |p: [f32; 3]| stored(add(origin, p.map(f64::from)));
            for tri in tree.triangles() {
                let points = tri.map(translate);
                if let Some(face) = plane(points[0], points[1], points[2]) {
                    self.register_facet(index, face, &points, 0, None)?;
                }
            }
            for quad in tree.leaves() {
                let points = quad.map(translate);
                if let Some(face) = plane(points[0], points[1], points[2]) {
                    self.register_facet(index, face, &points, 0, None)?;
                }
            }
        }
        Ok(())
    }

    // 00439300: the indices are local to the surface's vertex span.
    pub(super) fn mesh_facets(
        &mut self,
        textures: &[u8],
        surfaces: &[u8],
        vertices: &[u8],
        indices: &[u8],
        materials: &Materials,
    ) -> Result<(), String> {
        for (index, s) in surfaces.as_chunks::<136>().0.iter().enumerate() {
            if word(s, 8) != 3 {
                continue;
            }
            let tex = textures
                .as_chunks::<TEX_SIZE>()
                .0
                .get(word(s, 0) as usize)
                .ok_or("invalid mesh texture")?;
            let filter = materials.texture_filter(tex);
            let verts = vertices
                .as_chunks::<44>()
                .0
                .get(word(s, 12) as usize..)
                .and_then(|v| v.get(..word(s, 16) as usize))
                .ok_or("invalid mesh vertices")?;
            let ix = indices
                .as_chunks::<4>()
                .0
                .get(word(s, 20) as usize..)
                .and_then(|v| v.get(..word(s, 24) as usize))
                .ok_or("invalid mesh indices")?;
            if !ix.len().is_multiple_of(3) {
                return Err("invalid mesh triangle count".into());
            }
            for tri in ix.as_chunks::<3>().0 {
                let mut v = [[0u8; 44]; 3];
                for (dst, id) in v.iter_mut().zip(tri) {
                    *dst = *verts
                        .get(word(id, 0) as usize)
                        .ok_or("invalid mesh vertex index")?;
                }
                let points = v.map(|p| add(vector(&p, 0), self.origins[index]));
                if let Some(face) = plane(points[0], points[1], points[2]) {
                    let projection =
                        filter.map(|f| Box::new(SurfaceFilter::planar(f, tex, &v, true)));
                    self.register_facet(index, face, &points, word(tex, 32), projection)?;
                }
            }
        }
        Ok(())
    }

    // 004394c0 uses the unsmoothed mesh, accepting quads within 0.1 of
    // their plane. The same windings feed area sources at 00437e20.
    pub(super) fn patch_facets(
        &mut self,
        index: usize,
        mesh: Mesh,
        emission: Emission,
        filter: Option<&std::sync::Arc<crate::slv::materials::Filter>>,
    ) -> Result<(), String> {
        let w = mesh.columns.len();
        let origin = self.origins[index];
        for x in 0..w - 1 {
            for y in 0..mesh.rows.len() - 1 {
                let i = y * w + x;
                let [a, b, c, d] =
                    [i, i + w, i + w + 1, i + 1].map(|k| add(mesh.points[k], self.origins[index]));
                let projected = |indices: [usize; 3]| {
                    filter.map(|material| {
                        let xyz = indices.map(|k| add(mesh.points[k], origin));
                        let uv = indices.map(|k| mesh.uv[k]);
                        let axes = SurfaceFilter::projection(material, xyz, uv, true)
                            .unwrap_or_else(|| {
                                from_fn(|k| [0., 0., 0., uv[0][k] * material.dimension(k)])
                            });
                        Box::new(SurfaceFilter {
                            material: material.clone(),
                            axes,
                        })
                    })
                };
                if let Some(first) = plane(a, b, c) {
                    let filter = projected([i, i + w, i + w + 1]);
                    if first.signed(d).abs() <= 0.1 {
                        self.patch_facet(index, first, &[a, b, c, d], emission, filter)?;
                        continue;
                    }
                    self.patch_facet(index, first, &[a, b, c], emission, filter)?;
                }
                if let Some(second) = plane(a, c, d) {
                    self.patch_facet(
                        index,
                        second,
                        &[a, c, d],
                        emission,
                        projected([i, i + w + 1, i + 1]),
                    )?;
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
        filter: Option<Box<SurfaceFilter>>,
    ) -> Result<(), String> {
        self.sources
            .emitter(emission, points.iter().copied(), plane.normal)?;
        self.register_facet(index, plane, points, emission.flags, filter)
    }

    fn register_facet(
        &mut self,
        index: usize,
        plane: Plane,
        points: &[Point],
        flags: u32,
        filter: Option<Box<SurfaceFilter>>,
    ) -> Result<(), String> {
        if flags & 0x10 != 0 && filter.is_none() {
            return Ok(());
        }
        let facet = self.facets.len();
        if facet >= 1 << 20 {
            return Err("too many lighting facets".into());
        }
        let mut surface = Facet::new(plane, points, index);
        surface.filter = filter;
        self.facets.push(surface);
        // Meshes and patches don't split the tree. Register on each side
        // of a BSP split touched by its convex hull.
        let mut nodes = vec![0];
        while let Some(id) = nodes.pop() {
            match &self.world.nodes[id] {
                Node::Leaf(leaf) => {
                    if leaf.cluster.is_some() {
                        self.facet_links += 1;
                        if self.facet_links > 1 << 23 {
                            return Err("too many lighting facet leaf references".into());
                        }
                        self.leaf_facets[id].push(FacetLink::new(facet));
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
