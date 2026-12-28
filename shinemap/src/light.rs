//! SBSP world lighting. Positions and colors stay in floating point
//! until the final RGB packing (including the style crop test).
mod atlas;
mod extended;
mod grid;
mod patch;
mod sources;
mod volume;

use crate::{
    brush::{Plane, Point, cross, dot, sub},
    bsp::{Node, World, visible::RebuiltWorld},
    map::Entity,
    slv::{Format, TEX_SIZE, materials::Materials},
    spck::word,
};
use sources::Sources;
use std::array::from_fn;

const BLACK: Point = [0.; 3];
#[derive(Clone, Copy)]
struct Emission {
    style: i32,
    emit_back: bool,
    flags: u32,
    value: f64,
    color: Point,
}
fn add(a: Point, b: Point) -> Point {
    from_fn(|i| a[i] + b[i])
}
fn scale(v: Point, k: f64) -> Point {
    v.map(|x| x * k)
}
// 0043cba9 and 0043cd4b spill X and Y while Z stays on the FPU stack.
fn stored_xy([x, y, z]: Point) -> Point {
    [f64::from(x as f32), f64::from(y as f32), z]
}

fn stored(v: Point) -> Point {
    v.map(|c| f64::from(c as f32))
}
fn length(v: Point) -> f64 {
    dot(v, v).sqrt()
}
fn normalized(v: Point) -> Point {
    let d = length(v);
    if d == 0. { BLACK } else { scale(v, d.recip()) }
}
fn peak([r, g, b]: Point) -> f64 {
    r.max(g).max(b)
}
fn vector(bytes: &[u8], offset: usize) -> Point {
    from_fn(|i| f32::from_bits(word(bytes, offset + 4 * i)) as f64)
}

// 0043c5ee: Wine's single-worker path rounds the quotient and product
// with 64 significand bits. When the exact ratio is an integer, the
// rounded product can land one ulp below it, even for non-peak red.
fn scaled_red(red: f64, max: f64, extended: bool) -> u8 {
    let scaled = red * (255. / max);
    if !extended || red <= 0. || !max.is_finite() {
        return scaled as u8;
    }
    // Both inputs are stored floats, so these integer multiples are
    // exact in f64. Nonintegral ratios are too far from a byte boundary
    // for the extra precision to affect truncation.
    let byte = scaled.round() as u8;
    if byte == 0 || red * 255. != f64::from(byte) * max {
        return scaled as u8;
    }
    let peak = (max as f32).to_bits();
    let channel = (red as f32).to_bits();
    let mantissa = |bits: u32| u128::from((bits & 0x7fffff) | 0x800000);
    let m = mantissa(peak);
    // Scale the quotient to [2^63, 2^64), then restore the exponent
    // difference when comparing the product with the integer boundary.
    let shift = if m > 255 << 16 { 80 } else { 79 };
    let quotient = ((255u128 << shift) + m / 2) / m;
    let product = quotient * mantissa(channel);
    let bits = shift + (peak >> 23) - (channel >> 23);
    let target = u128::from(byte) << bits;
    // The spacing immediately below a power of two is half that above.
    let half_ulp = 1u128 << (target.ilog2() - 64 - u32::from(byte.is_power_of_two()));
    byte - u8::from(product + half_ulp < target)
}

#[test]
fn extended_red_rounds_at_integer_boundaries() {
    // Checked against a 64-significand-bit long double quotient/product.
    for (red, max, expected) in [
        (204., 510., 102),
        (6222., 15555., 101),
        (2624., 10455., 63),
        (5248., 10455., 127),
        (10455., 10455., 254),
        (0., 510., 0),
        (205., 510., 102),
    ] {
        assert_eq!(scaled_red(red, max, true), expected, "{red}/{max}");
    }
}

// 00441150: keep the distance ready for the common axial test. Oblique
// normals already passed through disk floats, so widen them on demand.
enum TraceNode {
    Leaf {
        solid: bool,
    },
    Split {
        distance: f64,
        normal: [f32; 3],
        children: [u32; 2],
        axis: u8,
    },
}

impl TraceNode {
    fn build(world: &World) -> Vec<Self> {
        assert!(u32::try_from(world.nodes.len()).is_ok());
        world
            .nodes
            .iter()
            .map(|node| match *node {
                Node::Leaf(ref leaf) => Self::Leaf {
                    solid: leaf.cluster.is_none(),
                },
                Node::Split { plane, children } => {
                    let plane = world.planes.stored_plane(plane as usize);
                    let axis = plane.normal.iter().position(|&n| n == 1.).unwrap_or(3);
                    Self::Split {
                        distance: plane.distance,
                        normal: plane.normal.map(|x| x as f32),
                        children: children.map(|i| i as u32),
                        axis: axis as u8,
                    }
                }
            })
            .collect()
    }
}

#[test]
fn trace_nodes_fit_two_per_64_bytes() {
    assert!(size_of::<TraceNode>() <= 32);
}

struct Scene<'a> {
    legacy_bugs: bool,
    strict_patch_spacing: bool,
    indices: &'a [u8],
    volume_emissions: Vec<Emission>,
    format: Format,
    x87: bool,
    world: &'a World,
    world_count: usize,
    portals: Option<&'a [crate::bsp::portals::Portal]>,
    trace_nodes: Vec<TraceNode>,
    sources: Sources,
    no_trace: bool,
    no_surface_trace: bool,
    facets: Vec<Facet>,
    leaf_facets: Vec<Vec<FacetLink>>,
    patch_leaves: Option<Vec<Vec<usize>>>,
    bounds: Vec<Option<ShadowSphere>>,
    facet_links: usize,
    origins: Vec<Point>,
}

// Each worker has a private traversal stack and surface exclusion. The scene
// is immutable once the emitters and shadow facets have been collected.
struct Tracer<'a> {
    scene: &'a Scene<'a>,
    pending: Vec<(usize, Point, Point)>,
    leaves: Vec<usize>,
    transmitted: Vec<usize>,
    excluded: Option<usize>,
    transmission: [f32; 3],
    volume: Option<VolumeOptions>,
    volume_ray_start: Option<Point>,
}

impl<'a> std::ops::Deref for Tracer<'a> {
    type Target = Scene<'a>;
    fn deref(&self) -> &Self::Target {
        self.scene
    }
}

// Shadow facets use the front and edge tolerances of 0043a230.
struct Facet {
    plane: Plane,
    edges: Vec<Plane>,
    surface: usize,
    filter: Option<Box<SurfaceFilter>>,
}

// Consecutive facets on a shared plane need only one ray intersection.
#[derive(Clone, Copy)]
struct FacetLink {
    index: u32,
    count: u32,
    axis: u32,
    coord: f32,
}

impl FacetLink {
    fn new(index: usize) -> Self {
        Self {
            index: index as u32,
            count: 1,
            axis: 3,
            coord: 0.,
        }
    }

    fn group(links: &mut [Self], facets: &[Facet]) {
        let plane = |link: &Self| facets[link.index as usize].plane;
        // Keep filtered facets in material order for transmission.
        if links.len() > 2
            && links
                .iter()
                .all(|l| facets[l.index as usize].filter.is_none())
        {
            links.sort_unstable_by_key(|l| {
                let p = plane(l);
                (p.normal.map(f64::to_bits), p.distance.to_bits())
            });
        }
        for run in links.chunk_by_mut(|a, b| {
            let (a, b) = (plane(a), plane(b));
            a.normal == b.normal && a.distance == b.distance
        }) {
            run[0].count = run.len() as u32;
            let p = plane(&run[0]);
            if let Some(k) = (0..3).find(|&k| {
                p.normal[k].abs() == 1.
                    && p.normal[(k + 1) % 3] == 0.
                    && p.normal[(k + 2) % 3] == 0.
            }) {
                let coord = p.distance * p.normal[k];
                if f64::from(coord as f32) == coord {
                    run[0].axis = k as u32;
                    run[0].coord = coord as f32;
                }
            }
        }
    }
}

struct ShadowSphere {
    center: Point,
    radius: f64,
}

impl ShadowSphere {
    fn new(vertices: &[[u8; 44]], origin: Point) -> Self {
        let mut lo = vector(&vertices[0], 0);
        let mut hi = lo;
        for v in vertices {
            let p = vector(v, 0);
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let center = stored(scale(add(lo, hi), 0.5));
        Self {
            center: add(center, origin),
            radius: f64::from(length(sub(hi, center)) as f32),
        }
    }

    // 00441240 uses length * radius for the upper projection bound.
    fn rejects(&self, start: Point, end: Point) -> bool {
        let delta = stored(sub(end, start));
        let len = length(delta);
        let dir = stored(normalized(delta));
        let along = dot(sub(self.center, start), dir);
        along > len * self.radius
            || along < -self.radius
            || length(sub(add(start, scale(dir, along)), self.center)) > self.radius
    }
}

struct SurfaceFilter {
    material: std::sync::Arc<crate::slv::materials::Filter>,
    axes: [[f64; 4]; 2],
}

impl SurfaceFilter {
    fn transmission(&self, p: Point, accurate: bool) -> [f32; 3] {
        let [s, t] = self
            .axes
            .map(|[x, y, z, w]| z * p[2] + x * p[0] + y * p[1] + w);
        // 00439edf / 0044147f spill T before wrapping and S after it.
        let t = f64::from(t as f32);
        let uv = [
            f64::from((s - s.floor()) as f32) * self.material.dimension(0),
            (t - t.floor()) * self.material.dimension(1),
        ];
        if accurate {
            self.material.accurate_factor(uv)
        } else {
            self.material.factor(uv)
        }
    }

    // 00438b40 fits a zero-bias projection to three stored UVs. Moving
    // the whole-repeat UV offset into the normal matters because the
    // trace samples 0.1 units in front of the plane. On a singular plane
    // through the origin retain the BSP's affine texture projection.
    fn planar(
        material: &std::sync::Arc<crate::slv::materials::Filter>,
        texture: &[u8],
        vertices: &[[u8; 44]],
        normalized: bool,
    ) -> Self {
        let a = vector(&vertices[0], 0);
        let b = vector(&vertices[1], 0);
        let mut axes = from_fn(|i| {
            from_fn(|j| {
                f64::from(f32::from_bits(word(texture, i * 16 + j * 4))) / material.dimension(i)
            })
        });
        for c in &vertices[2..] {
            let p = vector(c, 0);
            let uv = [&vertices[0], &vertices[1], c].map(|v| vector(v, 12));
            if let Some(projection) = Self::projection(material, [a, b, p], uv, normalized) {
                axes = projection;
                break;
            }
        }
        Self {
            material: material.clone(),
            axes,
        }
    }

    fn projection(
        material: &crate::slv::materials::Filter,
        [a, b, c]: [Point; 3],
        uv: [Point; 3],
        normalized: bool,
    ) -> Option<[[f64; 4]; 2]> {
        if dot(a, cross(b, c)).abs() < 1e-8 {
            return None;
        }
        // 00438b40 / 0043d4b0 solve in normalized UV space. Keep the
        // reciprocals live, spilling the row entries after elimination.
        let float = |x: f64| f64::from(x as f32);
        let mut rows: [[f64; 5]; 3] = from_fn(|i| {
            let [x, y, z] = [a, b, c][i];
            let coord = |k: usize| {
                if normalized {
                    uv[i][k]
                } else {
                    float(uv[i][k] / material.dimension(k))
                }
            };
            [x, y, z, coord(0), coord(1)]
        });
        for i in 0..2 {
            let pivot = (i + 1..3)
                .find(|&j| (i..3).all(|k| k == j || rows[j][i].abs() > rows[k][i].abs()))
                .unwrap_or(i);
            rows.swap(i, pivot);
            let divisor = rows[i][i];
            if divisor == 0. {
                return None;
            }
            for k in i + 1..5 {
                let value = rows[i][k] / divisor;
                rows[i][k] = if i == 1 && k >= 3 {
                    value
                } else {
                    float(value)
                };
                for j in i + 1..3 {
                    let next = rows[j][k] - rows[j][i] * rows[i][k];
                    rows[j][k] = if i == 1 && k >= 3 { next } else { float(next) };
                }
            }
        }
        if rows[2][2] == 0. {
            return None;
        }
        Some(from_fn(|k| {
            let z = rows[2][3 + k] / rows[2][2];
            let y = rows[1][3 + k] - z * rows[1][2];
            let x = rows[0][3 + k] - float(z) * rows[0][2] - y * rows[0][1];
            [x, y, z, 0.].map(float)
        }))
    }
}

#[derive(Clone, Copy)]
enum FacetMode {
    Classic { legacy_bugs: bool },
    Volume,
}

impl Facet {
    // Both versions skip unfiltered translucent surfaces, except for
    // lightmapped v51 faces (004396f0 / 0043e160).
    fn uses_indices(format: Format, s: &[u8], flags: u32, filtered: bool) -> bool {
        word(s, 24) != 0
            && (flags & 0x10 == 0 || filtered || (format == Format::V51 && word(s, 44) != u32::MAX))
    }

    fn indices<'a>(s: &[u8], indices: &'a [u8]) -> Result<&'a [[u8; 4]], String> {
        indices
            .as_chunks::<4>()
            .0
            .get(word(s, 20) as usize..)
            .and_then(|v| v.get(..word(s, 24) as usize))
            .ok_or_else(|| "invalid lighting facet indices".into())
    }

    fn new(plane: Plane, points: &[Point], surface: usize) -> Self {
        Self::with_edges::<false>(plane, points, surface)
    }

    fn with_edges<const VOLUME: bool>(plane: Plane, points: &[Point], surface: usize) -> Self {
        let edges = points
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let b = points[(i + 1) % points.len()];
                // VL_BuildTriangleFacet (0045b46d) stores the edge before
                // crossing it with the normal, including fan-center edges.
                let edge = sub(b, a);
                let edge = if VOLUME { stored(edge) } else { edge };
                let normal = stored(normalized(stored(cross(plane.normal, edge))));
                Plane {
                    normal,
                    distance: f64::from(dot(normal, a) as f32),
                }
            })
            .collect();
        Self {
            plane,
            edges,
            surface,
            filter: None,
        }
    }

    fn intersection(&self, start: Point, end: Point) -> Option<(f64, Point)> {
        let a = self.plane.signed(start);
        let b = self.plane.signed(end);
        if a * b >= 0. || a.abs() < 1. || b.abs() < 1. {
            return None;
        }
        // 0043a2bc / 0044185c reload the start distance but keep the
        // end distance live. The edge tests use the stored fraction.
        let a = f64::from(a as f32);
        let t = f64::from(((a - 0.1) / (a - b)) as f32);
        if t <= 0. || t >= 1. {
            return None;
        }
        let hit = stored(add(start, scale(sub(end, start), t)));
        Some((t, hit))
    }

    // Both indexed faces and patch quads (00439060) call 0044f730.
    // 0044f757 / 0046b4d7 spill only X and Y of c-a. With repeated
    // fan corners the residual can cast a line shadow.
    fn classic_plane(a: Point, b: Point, c: Point, legacy_bugs: bool) -> Option<Plane> {
        let mut ca = sub(c, a);
        if legacy_bugs {
            ca = stored_xy(ca);
        }
        let normal = stored(crate::brush::unit(stored(cross(ca, sub(b, a)))).ok()?);
        Some(Plane {
            normal,
            distance: f64::from(dot(normal, a) as f32),
        })
    }

    // 0043dc30 pairs (a,b,d), (d,b,c) only when the fourth
    // point lies within 0.1 of the plane through the first three.
    fn indexed(
        mode: FacetMode,
        mut indices: &[[u8; 4]],
        vertices: &[[u8; 44]],
        mut emit: impl FnMut(Plane, &[[u8; 44]]) -> Result<(), String>,
    ) -> Result<(), String> {
        let vertex = |id: [u8; 4]| {
            vertices
                .get(u32::from_le_bytes(id) as usize)
                .copied()
                .ok_or("invalid shadow vertex index")
        };
        let plane = |a, b, c| {
            let FacetMode::Classic { legacy_bugs } = mode else {
                return volume::cast::facet_plane(a, b, c);
            };
            Self::classic_plane(a, b, c, legacy_bugs)
        };
        while let [i, j, k, rest @ ..] = indices {
            let [a, b, d] = [vertex(*i)?, vertex(*j)?, vertex(*k)?];
            let [pa, pb, pd] = [a, b, d].map(|v| vector(&v, 0));
            indices = rest;
            if let [l, m, n, tail @ ..] = rest
                && l == k
                && m == j
                && let c = vertex(*n)?
                && let Some(face) = plane(pa, pb, vector(&c, 0))
                && face.signed(pd).abs() <= 0.1
                && (!matches!(mode, FacetMode::Volume)
                    || volume::cast::quad_matches(face, [pa, pb, vector(&c, 0), pd]))
            {
                emit(face, &[a, b, c, d])?;
                indices = tail;
            } else if let Some(face) = plane(pa, pb, pd) {
                emit(face, &[a, b, d])?;
            }
        }
        if !indices.is_empty() {
            return Err("invalid shadow triangle count".into());
        }
        Ok(())
    }
}

#[test]
fn shadow_sphere_uses_original_projection_product() {
    let sphere = ShadowSphere {
        center: [12., 0., 0.],
        radius: 2.,
    };
    assert!(!sphere.rejects(BLACK, [6., 0., 0.]));
    assert!(sphere.rejects(BLACK, [5.99, 0., 0.]));
    assert!(sphere.rejects(BLACK, [-12., 0., 0.]));
    assert!(sphere.rejects([0., 2.01, 0.], [12., 2.01, 0.]));
}

#[cfg(test)]
fn shadow_vertex(p: [f32; 3]) -> [u8; 44] {
    let mut v = [0; 44];
    for (dst, x) in v.as_chunks_mut::<4>().0.iter_mut().zip(p) {
        *dst = x.to_le_bytes();
    }
    v
}

#[test]
fn curved_shadow_plane_keeps_grid_ray_outside_edge_tolerance() {
    // konst patch 0, Wine facet 1982, grid point 97044.
    let points = [
        [-84.375, -216.625, -1786.],
        [-123.75, -198.25, -1780.],
        [-132., -223., -1780.],
        [-90., -233.5, -1786.],
    ];
    let plane = Facet::classic_plane(points[0], points[1], points[2], true).unwrap();
    assert_eq!(plane.distance, 1770.5811767578125);
    let facet = Facet::new(plane, &points, 0);
    let (_, hit) = facet
        .intersection([-1536., 1408., -1280.], [2014., -2698., -2543.])
        .unwrap();
    assert!(facet.edges[1].signed(hit) > 0.1);
}

#[test]
fn indexed_shadow_quad_requires_shared_edge_and_planarity() {
    let sizes = |z: f32, ids: [u32; 6]| {
        let vertices = [[0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., z]].map(shadow_vertex);
        let mut sizes = Vec::new();
        Facet::indexed(
            FacetMode::Classic { legacy_bugs: false },
            &ids.map(u32::to_le_bytes),
            &vertices,
            |_, facet| {
                sizes.push(facet.len());
                Ok(())
            },
        )?;
        Ok::<_, String>(sizes)
    };
    let pair = [0, 1, 3, 3, 1, 2];
    assert_eq!(sizes(0.09, pair).unwrap(), [4]);
    assert_eq!(sizes(0.11, pair).unwrap(), [3, 3]);
    assert_eq!(sizes(0., [0, 1, 3, 1, 2, 3]).unwrap(), [3, 3]);
    assert_eq!(sizes(0., [0, 0, 3, 3, 1, 2]).unwrap(), [3]);
    assert!(sizes(0., [0, 1, 3, 3, 1, 4]).is_err());
}

#[test]
fn legacy_blade_fan_blocks_a_sky_ray_at_a_collapsed_edge() {
    // blade surface 529, second fan triangle. Wine blocks this sky
    // emitter at grid point 44479 even outside the repeated corner.
    let fan = [
        [6.4, -2352., -170.4],
        [32., -2352., -188.],
        [32., -2352., -188.],
    ]
    .map(shadow_vertex);
    for legacy_bugs in [false, true] {
        let mut blocked = false;
        Facet::indexed(
            FacetMode::Classic { legacy_bugs },
            &[0u32, 1, 2].map(u32::to_le_bytes),
            &fan,
            |plane, points| {
                let points: Vec<_> = points.iter().map(|v| vector(v, 0)).collect();
                let facet = Facet::new(plane, &points, 529);
                let (_, hit) = facet
                    .intersection([-576., -2560., 256.], [1140., -1893., -1007.])
                    .unwrap();
                blocked = facet.edges.iter().all(|edge| edge.signed(hit) <= 0.1);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(blocked, legacy_bugs);
    }
}

impl Scene<'_> {
    // 0043e160 builds facets from indexed draw surfaces, including
    // structural faces. Both LIGHT paths use the snapped disk polygons.
    fn index_planar(
        &mut self,
        materials: &Materials,
        textures: &[u8],
        surfaces: &[u8],
        vertices: &[u8],
        indices: &[u8],
        legacy_fans: bool,
    ) -> Result<(), String> {
        let textures = textures.as_chunks::<TEX_SIZE>().0;
        let vertices = vertices.as_chunks::<44>().0;
        for (surface, s) in surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .take(self.world_count)
            .enumerate()
        {
            if word(s, 8) != 1 || word(s, 24) == 0 {
                continue;
            }
            let t = textures
                .get(word(s, 0) as usize)
                .ok_or("invalid lighting texture")?;
            let material = materials.texture_filter(t);
            if !Facet::uses_indices(self.format, s, word(t, 32), material.is_some()) {
                continue;
            }
            let plane_index = word(s, 124);
            if plane_index as usize >= self.world.planes.planes().len() {
                return Err("invalid shadow plane".into());
            }
            let first = word(s, 12) as usize;
            let n = word(s, 16) as usize;
            if !(3..=257).contains(&n) {
                return Err("invalid shadow polygon".into());
            }
            let polygon = vertices
                .get(first..)
                .and_then(|v| v.get(..n))
                .ok_or("invalid shadow vertices")?;
            let ix = Facet::indices(s, indices)?;
            let index = self.facets.len();
            Facet::indexed(
                FacetMode::Classic {
                    legacy_bugs: self.legacy_bugs || legacy_fans,
                },
                ix,
                polygon,
                |plane, verts| {
                    if self.facets.len() >= 1 << 20 {
                        return Err("too many lighting facets".into());
                    }
                    let points: Vec<_> = verts.iter().map(|v| vector(v, 0)).collect();
                    let mut facet = Facet::new(plane, &points, surface);
                    facet.filter = material
                        .map(|m| Box::new(SurfaceFilter::planar(m, t, verts, word(s, 120) != 0)));
                    self.facets.push(facet);
                    Ok(())
                },
            )?;
            let end = self.facets.len();
            self.bounds[surface] = Some(ShadowSphere::new(polygon, BLACK));
            let corners = if ix.len() == 3 * (n - 1) { n - 1 } else { n };
            let points = polygon[..corners].iter().map(|v| vector(v, 0)).collect();
            self.world
                .visit_winding(Some(plane_index as u16), points, |id, _| {
                    self.facet_links += end - index;
                    if self.facet_links > 1 << 23 {
                        return Err("too many lighting facet leaf references".into());
                    }
                    self.leaf_facets[id].extend((index..end).map(FacetLink::new));
                    Ok(())
                })?;
        }
        Ok(())
    }

    fn tracer(&self, excluded: Option<usize>) -> Tracer<'_> {
        Tracer {
            scene: self,
            pending: Vec::new(),
            leaves: Vec::new(),
            transmitted: Vec::new(),
            excluded,
            transmission: [1.; 3],
            volume: None,
            volume_ray_start: None,
        }
    }
}

impl Tracer<'_> {
    // 004399d0, 00439a90. A point on a split belongs to both sides.
    // A ray in the tolerance band goes to the front child first.
    fn trace<const POINT: bool, const SKY: bool>(
        &mut self,
        start: Point,
        end: Point,
    ) -> Option<Point> {
        self.transmission = [1.; 3];
        self.pending.clear();
        self.leaves.clear();
        self.transmitted.clear();
        // Descend directly through single-child tests and the near side
        // of a split. Only deferred far segments need stack storage.
        let (mut id, mut a, mut b) = (0, start, end);
        let solid = loop {
            match self.scene.trace_nodes[id] {
                TraceNode::Leaf { solid } => {
                    if solid {
                        if !SKY {
                            return Some(a);
                        }
                        break Some(a);
                    }
                    if !POINT && !self.no_surface_trace && !self.leaf_facets[id].is_empty() {
                        self.leaves.push(id);
                    }
                    let Some(segment) = self.pending.pop() else {
                        break None;
                    };
                    (id, a, b) = segment;
                }
                TraceNode::Split {
                    distance,
                    normal,
                    axis,
                    children: [front, back],
                } => {
                    let (front, back) = (front as usize, back as usize);
                    let signed = |p: Point| {
                        if axis < 3 {
                            p[axis as usize] - distance
                        } else {
                            dot(normal.map(f64::from), p) - distance
                        }
                    };
                    let da = signed(a);
                    if POINT {
                        if da == 0. {
                            self.pending.push((back, a, b));
                        }
                        id = if da < 0. { back } else { front };
                        continue;
                    }
                    let db = signed(b);
                    if da >= -0.1 && db >= -0.1 {
                        id = front;
                    } else if da < 0.1 && db < 0.1 {
                        id = back;
                    } else {
                        // 00441b18 keeps the fraction live and stores all
                        // three coordinates before descending either child.
                        let mid = stored(add(a, scale(sub(b, a), da / (da - db))));
                        let (near, far) = if da < 0. {
                            (back, front)
                        } else {
                            (front, back)
                        };
                        self.pending.push((far, mid, b));
                        id = near;
                        b = mid;
                    }
                }
            }
        };
        // 00441b80 walks the BSP first. Only sky rays need the nearest
        // facet when a later segment already entered a solid leaf.
        // Leaves select candidates; 00441b80 tests the whole ray, even
        // when the 0.1-unit bias moves the hit across a leaf boundary.
        let lo: Point = from_fn(|k| start[k].min(end[k]) + 1.);
        let hi: Point = from_fn(|k| start[k].max(end[k]) - 1.);
        for &id in &self.leaves {
            let mut hit = None;
            let mut links = self.scene.leaf_facets[id].as_slice();
            while let Some(first) = links.first() {
                let (group, rest) = links.split_at(first.count as usize);
                links = rest;
                let axis = first.axis as usize;
                if axis < 3
                    && (f64::from(first.coord) < lo[axis] || f64::from(first.coord) > hi[axis])
                {
                    continue;
                }
                let Some((t, p)) = self.scene.facets[first.index as usize].intersection(start, end)
                else {
                    continue;
                };
                for link in group {
                    let i = link.index as usize;
                    let facet = &self.scene.facets[i];
                    if self.excluded == Some(facet.surface)
                        || self
                            .volume
                            .is_some_and(|v| !v.no_backface_culling && facet.plane.signed(end) < 0.)
                        || facet.edges.iter().any(|edge| edge.signed(p) > 0.1)
                    {
                        continue;
                    }
                    // Delay the surface test until a facet hits. The sphere
                    // rejects extensions of very thin triangles at edge tolerance.
                    if self.scene.bounds[facet.surface]
                        .as_ref()
                        .is_some_and(|sphere| sphere.rejects(start, end))
                    {
                        continue;
                    }
                    if let Some(filter) = &facet.filter {
                        if self.volume.is_some_and(|v| v.no_filter) {
                            continue;
                        }
                        if self.transmitted.contains(&i) {
                            continue;
                        }
                        self.transmitted.push(i);
                        let factor =
                            filter.transmission(p, self.volume.is_some_and(|v| v.accurate_filter));
                        self.transmission = from_fn(|k| self.transmission[k] * factor[k]);
                    } else if !SKY {
                        return Some(p);
                    } else if hit.is_none_or(|(old, _)| t < old) {
                        hit = Some((t, p));
                    }
                }
            }
            if let Some((_, p)) = hit {
                return Some(p);
            }
        }
        // 0043a3d0 / 00441b80 overwrite the BSP hit with start + delta *
        // fraction after the facet pass. Solid leaves leave fraction at
        // one, so only an actual facet can stop a sun ray here.
        if SKY && !self.no_surface_trace {
            Some(end)
        } else {
            solid
        }
    }

    fn open(&mut self, p: Point) -> bool {
        self.trace::<true, false>(p, p).is_none()
    }

    // Grid lights always trace (0043c700); -notrace affects planar samples.
    fn contributions<'a>(
        &mut self,
        p: Point,
        normal: Option<Point>,
        style: usize,
        lights: impl DoubleEndedIterator<Item = &'a sources::Light>,
        mut emit: impl FnMut(Point, Point),
    ) {
        let mut count = 0;
        for light in lights.rev() {
            let Some((dir, color)) =
                light.evaluate(p, normal, self.format, self.volume.is_some(), || {
                    (normal.is_none() || !self.no_trace)
                        && self
                            .trace::<false, false>(self.volume_ray_start.unwrap_or(p), light.origin)
                            .is_some()
                })
            else {
                continue;
            };
            // 0043c700 tests blockage only. Surface lighting (0043aee0)
            // also multiplies by the accumulated transmission.
            let color = if normal.is_some() && !self.no_trace {
                from_fn(|k| color[k] * f64::from(self.transmission[k]))
            } else {
                color
            };
            emit(dir, color);
            count += 1;
            if normal.is_none() && count == 1023 {
                break;
            }
        }
        let dir = stored(self.sources.sun_dir);
        // 0043b557 / 004408de spill the cosine before tracing.
        let cosine = normal.map_or(1., |n| f64::from(dot(n, dir) as f32));
        if style == 0
            && cosine > 0.
            && self.sources.sun != BLACK
            && !self.sources.sky.is_empty()
            && let Some(hit) = self.trace::<false, true>(p, stored(add(p, scale(dir, 8192.))))
            && self
                .sources
                .sky
                .iter()
                .any(|&(lo, hi)| (0..3).all(|k| hit[k] >= lo[k] - 1. && hit[k] <= hi[k] + 1.))
        {
            // 0043ad90 / 00440760 trace again to the sky hit. Only filters and
            // blockers before that endpoint affect direct sunlight.
            if !self.no_surface_trace && self.trace::<false, true>(p, hit).is_some_and(|q| q != hit)
            {
                return;
            }
            let sun = from_fn(|k| self.sources.sun[k] * f64::from(self.transmission[k]));
            emit(dir, scale(stored(sun), cosine));
        }
    }
}

pub(crate) fn layout(
    entries: &mut [(&str, Vec<u8>)],
    materials: &Materials,
    options: crate::slv::BspOptions,
) -> Result<(), String> {
    let (mut textures, mut surfaces, mut vertices, mut models) = (None, None, None, None);
    let mut planes = None;
    for (name, data) in entries {
        match *name {
            "SPlanes" => planes = Some(data),
            "STexInfo" => textures = Some(data),
            "SSurfaces" => surfaces = Some(data),
            "SVertexes" => vertices = Some(data),
            "SModels" => models = Some(data),
            _ => (),
        }
    }
    atlas::Layout::layout(
        planes.ok_or("missing SPlanes")?,
        models.ok_or("missing SModels")?,
        textures.ok_or("missing STexInfo")?,
        surfaces.ok_or("missing SSurfaces")?,
        vertices.ok_or("missing SVertexes")?,
        materials,
        options,
    )?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sampling {
    #[default]
    Normal,
    Extra,
    ExtraWide,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VolumeOptions {
    pub radiosity: i32,
    pub no_stitching: bool,
    pub no_filter: bool,
    pub accurate_filter: bool,
    pub no_backface_culling: bool,
    pub trace_light: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightOptions {
    pub volume: Option<VolumeOptions>,
    /// Emulate extended precision when packing saturated red samples.
    pub x87: bool,
    /// Reproduce the original planar fan shadow precision independently
    /// of other legacy behavior, including shadows from collapsed edges.
    pub legacy_fans: bool,
    /// Skip lightmap styles without local sources, as in 0043b9c0.
    pub legacy_bugs: bool,
    pub workers: crate::Workers,
    pub sampling: Sampling,
    pub no_trace: bool,
    pub no_surface_trace: bool,
    /// Skip v51 procedural tree facets without changing BSP leaf links.
    pub no_trace_trees: bool,
    /// v51 CLI override for both BSP packing and LIGHT sampling.
    pub sample_size: Option<u32>,
    /// v51 switched-style crop threshold, applied before RGB packing.
    pub styles_min: Option<i32>,
    pub no_vertex: bool,
    pub no_grid: bool,
    pub no_flare_lights: bool,
    /// v51 compatibility switch. The facet builder still skips zero-index patches.
    pub patch_shadows: bool,
    pub border: bool,
    /// Print classic v51 occlusion masks before hole filling.
    pub dump: bool,
    /// Multiplier relative to 7500. A stored f32 power divided by 7500
    /// needs more than 24 significant bits to round-trip.
    pub point_scale: f64,
    pub area_scale: f32,
    /// LIGHT sample offset spacing. BSP owns the stored atlas layout.
    /// Leave this and `sample_size` unset to recover archived v51 spacing.
    /// The legacy CLI supplies 16 when neither setting was specified.
    pub lm_resolution: Option<u32>,
}

impl LightOptions {
    pub fn point_power_scale(self) -> f32 {
        (7500. * self.point_scale) as f32
    }
}

impl Default for LightOptions {
    fn default() -> Self {
        Self {
            volume: None,
            x87: false,
            legacy_fans: false,
            legacy_bugs: false,
            workers: Default::default(),
            sampling: Sampling::Normal,
            no_trace: false,
            no_surface_trace: false,
            no_trace_trees: false,
            sample_size: None,
            styles_min: None,
            no_vertex: false,
            no_grid: false,
            no_flare_lights: false,
            patch_shadows: false,
            border: false,
            dump: false,
            point_scale: 1.,
            area_scale: 1.,
            lm_resolution: None,
        }
    }
}

impl From<(bool, bool)> for LightOptions {
    fn from((wide, no_trace): (bool, bool)) -> Self {
        Self {
            sampling: if wide {
                Sampling::ExtraWide
            } else {
                Sampling::Normal
            },
            no_trace,
            ..Default::default()
        }
    }
}

/// Bake planar faces, meshes and world patches from disk lumps. Headerless inputs
/// retain the original v50 convention.
pub fn bake(
    entries: &mut Vec<(&'static str, Vec<u8>)>,
    entities: &[Entity<'_>],
    level: &RebuiltWorld,
    extra_wide: bool,
    no_trace: bool,
) -> Result<(), String> {
    let format = entries
        .iter()
        .find(|e| e.0 == "SHeader")
        .map(|e| Format::parse(&e.1))
        .transpose()?
        .unwrap_or_default();
    let table = &mut entries
        .iter_mut()
        .find(|e| e.0 == "STexInfo")
        .ok_or("missing STexInfo")?
        .1;
    let expanded = format.expand(table, false)?;
    let mut original = std::mem::replace(table, expanded);
    let result = bake_with_materials(
        entries,
        entities,
        level,
        (extra_wide, no_trace).into(),
        &Materials::default(),
        format,
        BakeSource::Combined(&[]),
    );
    let table = &mut entries.iter_mut().find(|e| e.0 == "STexInfo").unwrap().1;
    if result.is_ok() {
        format.copy_baked_values(&mut original, table);
    }
    *table = original;
    result
}

pub(crate) enum BakeSource<'a> {
    Combined(&'a [Vec<i32>]),
    Archived(Vec<Vec<usize>>),
}

pub(crate) fn bake_with_materials(
    entries: &mut Vec<(&'static str, Vec<u8>)>,
    entities: &[Entity<'_>],
    level: &RebuiltWorld,
    options: LightOptions,
    materials: &Materials,
    format: Format,
    source: BakeSource<'_>,
) -> Result<(), String> {
    let lump = |name, stride| {
        entries
            .iter()
            .find(|e| e.0 == name)
            .map(|e| &e.1)
            .filter(|data| !data.is_empty() && data.len() % stride == 0)
            .ok_or_else(|| format!("missing or malformed {name} for lighting"))
    };
    if options.volume.is_some() && format != Format::V51 {
        return Err("volume lighting requires v51 LIGHT".into());
    }
    if options.patch_shadows && format != Format::V51 {
        return Err("-patchshadows requires v51 LIGHT".into());
    }
    if format != Format::V51
        && (options.no_vertex
            || options.no_grid
            || options.no_flare_lights
            || options.sample_size.is_some()
            || (options.legacy_bugs && options.styles_min.is_some()))
    {
        return Err(
            "-novertex, -nogrid, -noflarelights, -samplesize and legacy -stylesmin require v51 LIGHT"
                .into(),
        );
    }
    let model = lump("SModels", 56usize)?;
    let textures = lump("STexInfo", TEX_SIZE)?;
    let mut surfaces = lump("SSurfaces", 136)?.clone();
    let mut vertices = lump("SVertexes", 44)?.clone();
    // 00438a80: inline vertices and projection vectors are model-local.
    // The sample translation comes from the entity, not the disk model.
    let mut origins = vec![BLACK; surfaces.len() / 136];
    let mut inline = entities.iter().enumerate().skip(1).filter(|(_, e)| {
        !e.patches.is_empty() || e.brushes.iter().any(|b| !crate::brush::is_origin(b))
    });
    for m in model.as_chunks::<56>().0.iter().skip(1) {
        let (index, entity) = inline.next().ok_or("missing inline light origin")?;
        let origin = crate::objects::brush_origin(index, entity)?
            .map(|v| v.map(f64::from))
            .unwrap_or_else(|| sources::vec3(entity, b"origin"));
        let first = word(m, 40) as usize;
        let count = word(m, 44) as usize;
        origins
            .get_mut(first..)
            .and_then(|s| s.get_mut(..count))
            .ok_or("invalid inline surface span")?
            .fill(origin);
    }
    let indices = entries
        .iter()
        .find(|e| e.0 == "SIndexes")
        .map_or(&[][..], |e| e.1.as_slice());
    let disk_order = matches!(source, BakeSource::Archived(_));
    let patch_leaves = match source {
        BakeSource::Archived(leaves) => (!leaves.is_empty()).then_some(leaves),
        BakeSource::Combined(links) if format == Format::V50 && !links.is_empty() => {
            let mut leaves = vec![Vec::new(); surfaces.len() / 136];
            for (id, faces) in links.iter().enumerate() {
                for &face in faces {
                    if word(&surfaces, face as usize * 136 + 8) == 2 {
                        leaves[face as usize].push(id);
                    }
                }
            }
            Some(leaves)
        }
        _ => None,
    };
    let mut scene = Scene {
        patch_leaves,
        legacy_bugs: options.legacy_bugs,
        // Standalone LIGHT can infer missing BSP settings. An explicit
        // legacy override must instead reproduce Wine's grid check.
        strict_patch_spacing: options.legacy_bugs
            && options.sample_size.or(options.lm_resolution).is_some(),
        indices,
        volume_emissions: Vec::new(),
        format,
        x87: options.x87,
        world: &level.world,
        world_count: word(model, 44) as usize,
        portals: (level.clusters != 0).then_some(&level.portals),
        trace_nodes: TraceNode::build(&level.world),
        sources: Sources::new(
            entities,
            &level.world,
            options,
            materials,
            format,
            disk_order,
        )?,
        no_trace: options.no_trace,
        no_surface_trace: options.no_surface_trace,
        facets: Vec::new(),
        bounds: (0..surfaces.len() / 136).map(|_| None).collect(),
        leaf_facets: vec![Vec::new(); level.world.nodes.len()],
        facet_links: 0,
        origins,
    };
    // The volume caster also uses planar facets to resolve filters and
    // vertex-lit occluders, even when classic surface tracing is disabled.
    let beams = options.volume.is_some_and(|v| !v.trace_light);
    if !options.no_surface_trace || beams {
        scene.index_planar(
            materials,
            textures,
            &surfaces,
            &vertices,
            indices,
            options.legacy_fans,
        )?;
        if format == Format::V51 && !options.no_trace_trees && !options.no_surface_trace {
            scene.tree_facets(textures, &surfaces, materials)?;
        }
    }
    if surfaces
        .as_chunks::<136>()
        .0
        .iter()
        .any(|s| word(s, 8) == 3)
    {
        scene.mesh_facets(
            textures,
            &surfaces,
            &vertices,
            lump("SIndexes", 4)?,
            materials,
        )?;
    }
    let mut atlas = atlas::Atlas::allocate(
        &mut scene,
        textures,
        &mut surfaces,
        &mut vertices,
        indices,
        materials,
        options,
    )?;
    if options.legacy_bugs && options.volume.is_some() && entries.iter().any(|e| e.0 == "SLStyles")
    {
        atlas.styles.clone_from(lump("SLStyles", 24)?);
        atlas.data.clone_from(lump("SLStyleData", 1)?);
        // Beam lighting leaves the world's original style spans in place.
        // The classic sampler replaces spans on every surface it visits.
        if beams {
            let original = lump("SSurfaces", 136)?;
            for (s, old) in surfaces
                .as_chunks_mut::<136>()
                .0
                .iter_mut()
                .zip(original.as_chunks::<136>().0)
                .take(scene.world_count)
            {
                let count = word(old, 112) as usize;
                let first = word(old, 116) as usize;
                if count != 0
                    && first
                        .checked_add(count)
                        .is_none_or(|end| end > atlas.styles.len() / 24)
                {
                    return Err("invalid world light style span".into());
                }
                s[112..120].copy_from_slice(&old[112..120]);
            }
        }
    }
    let previous_grid = entries
        .iter()
        .find(|e| e.0 == "SGridPoints")
        .map(|e| e.1.as_slice());
    let grid = scene.grid(model, options, previous_grid)?;
    if let Some(volume) = options.volume.filter(|v| !v.trace_light) {
        let world_count = scene.world_count;
        atlas.render(&scene, &mut surfaces, &vertices, options, world_count)?;
        scene.volume_patches(&surfaces, &vertices, textures, materials, world_count)?;
        atlas.render_volume(&scene, &surfaces, &vertices, options, volume, world_count)?;
    } else {
        atlas.render(&scene, &mut surfaces, &vertices, options, 0)?;
    }
    // 00437ebd / 004429f0 store the truncated length of the diffuse
    // sky RGB vector in each referenced sky texture.
    let sky = scene.sources.sky_value();
    if sky.is_some() || format == Format::V50 {
        let table = &mut entries.iter_mut().find(|e| e.0 == "STexInfo").unwrap().1;
        for surface in surfaces.as_chunks::<136>().0 {
            let Some(tex) = table
                .as_chunks_mut::<TEX_SIZE>()
                .0
                .get_mut(word(surface, 0) as usize)
            else {
                continue;
            };
            if let Some(value) = sky
                && word(tex, 32) & 4 != 0
            {
                tex[36..40].copy_from_slice(&value.to_le_bytes());
            } else if format == Format::V50
                && word(surface, 8) == 4
                && materials.default_flare_power(tex)
            {
                tex[36..40].copy_from_slice(&200i32.to_le_bytes());
            }
        }
    }
    entries.retain(|e| {
        !matches!(
            e.0,
            "SLighting" | "SGridPoints" | "SLStyles" | "SLStyleData"
        )
    });
    for (name, data) in entries.iter_mut() {
        match *name {
            "SSurfaces" => *data = std::mem::take(&mut surfaces),
            "SVertexes" => *data = std::mem::take(&mut vertices),
            _ => {}
        }
    }
    entries.push(("SLighting", atlas.pages));
    if !grid.is_empty() {
        entries.push(("SGridPoints", grid));
    }
    if !atlas.styles.is_empty() {
        entries.push(("SLStyles", atlas.styles));
        entries.push(("SLStyleData", atlas.data));
    }
    Ok(())
}
