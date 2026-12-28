//! Project planar facets into the six point-light pyramids (00462ae0).
//! Each cut keeps its original plane: recomputing it from the far
//! winding loses enough precision to change saturated lightmap bytes.
use super::*;
mod seams;

fn float(x: f64) -> f64 {
    f64::from(x as f32)
}

// Both SplitVolumeWinding (00459a6a) and ChopVolumeWinding (0045c7d9)
// spill the dot product before subtracting the plane distance.
pub(super) fn winding_distance(edge: Plane, p: Point) -> f64 {
    float(float(dot(edge.normal, p)) - edge.distance)
}

pub(super) fn chop(poly: &mut Vec<Point>, scratch: &mut Vec<Point>, edge: Plane, epsilon: f64) {
    let dist = |p| {
        let d = winding_distance(edge, p);
        if d.abs() <= epsilon { 0. } else { d }
    };
    scratch.clear();
    let mut front = false;
    let mut back = false;
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (da, db) = (dist(a), dist(b));
        front |= da > 0.;
        back |= da < 0.;
        if da >= 0. {
            scratch.push(a);
        }
        if da * db < 0. {
            let f = float(da / (da - db));
            scratch.push(from_fn(|k| {
                if edge.normal[k].abs() == 1. {
                    edge.normal[k] * edge.distance
                } else {
                    crate::extended::winding_coordinate(a[k], b[k], f)
                }
            }));
        }
    }
    // 0045c790 returns BACK even if three or more vertices are on
    // the plane. Keeping them can cast a degenerate outline into a
    // nonempty sample when rasterization clips again at epsilon zero.
    if back && !front {
        poly.clear();
    } else {
        std::mem::swap(poly, scratch);
    }
}

// 00459ec0 links a coplanar facet to both children. 0045ce10 measures
// a coplanar receiver only on the side selected by its normal. Both visit
// the back fragment first and split using the stored BSP plane.
pub(super) fn visit_volume(
    world: &World,
    polygon: Vec<Point>,
    receiver: Option<Point>,
    mut visit: impl FnMut(usize, Vec<Point>) -> Result<(), String>,
) -> Result<(), String> {
    volume_area(world, polygon, receiver, |id, part| {
        visit(id, part)?;
        Ok(0.)
    })?;
    Ok(())
}

pub(super) fn volume_area(
    world: &World,
    polygon: Vec<Point>,
    receiver: Option<Point>,
    mut visit: impl FnMut(usize, Vec<Point>) -> Result<f32, String>,
) -> Result<f32, String> {
    // 0045ce10 recurses into the back child with a fresh float sum,
    // adds its result to the caller's sum, then loops down the front.
    let mut pending = vec![(0, polygon, 0f32)];
    let mut sum = 0f32;
    let mut scratch = Vec::new();
    let eps = float(0.1);
    while let Some((id, points, saved)) = pending.pop() {
        sum += saved;
        match &world.nodes[id] {
            Node::Leaf(leaf) => {
                if leaf.cluster.is_some() {
                    sum += visit(id, points)?;
                }
            }
            Node::Split { plane, children } => {
                let p = world.planes.stored_plane(*plane as usize);
                let front = points.iter().any(|&v| winding_distance(p, v) > eps);
                let back = points.iter().any(|&v| winding_distance(p, v) < -eps);
                match (front, back) {
                    (true, true) => {
                        for (child, edge) in children.iter().zip([p, reverse(p)]) {
                            let mut part = points.clone();
                            chop(&mut part, &mut scratch, edge, eps);
                            if part.len() > 128 {
                                return Err("clipped face exceeds 128 points".into());
                            }
                            if part.len() >= 3 {
                                pending.push((*child, part, std::mem::take(&mut sum)));
                            }
                        }
                    }
                    (false, false) => {
                        if let Some(normal) = receiver {
                            pending.push((
                                children[usize::from(dot(normal, p.normal) <= 0.)],
                                points,
                                0.,
                            ));
                        } else {
                            pending.push((children[0], points.clone(), 0.));
                            pending.push((children[1], points, 0.));
                        }
                    }
                    _ => pending.push((children[usize::from(back)], points, 0.)),
                }
            }
        }
    }
    Ok(sum)
}

pub(super) fn reverse(p: Plane) -> Plane {
    Plane {
        normal: scale(p.normal, -1.),
        distance: -p.distance,
    }
}

fn plane(n: Point, p: Point) -> Plane {
    let normal = stored(normalized(stored(n)));
    Plane {
        normal,
        distance: float(dot(normal, p)),
    }
}

pub(in crate::light) fn facet_plane(a: Point, b: Point, c: Point) -> Option<Plane> {
    let p = plane(cross(stored(sub(c, a)), stored(sub(b, a))), a);
    (p.normal != BLACK).then_some(p)
}

// 0045b790 checks the other three cyclic triples against the first
// plane. A near-planar fourth point alone cannot establish convexity.
pub(in crate::light) fn quad_matches(first: Plane, v: [Point; 4]) -> bool {
    (1..4).all(|i| {
        facet_plane(v[i], v[(i + 1) % 4], v[(i + 2) % 4]).is_some_and(|p| {
            (p.distance - first.distance).abs() < 0.02
                && sub(p.normal, first.normal).iter().all(|n| n.abs() < 0.0001)
        })
    })
}

// 00459fb0 fits normalized texture coordinates without an affine bias.
// The reciprocal and every row operation are stored as floats. A single
// ULP can select the opposite end of a repeating texture.
fn texture_axes(xyz: [Point; 3], uv: [Point; 3]) -> [Point; 2] {
    solve_axes::<false>(xyz, uv)
}

fn solve_axes<const LIGHTMAP: bool>(xyz: [Point; 3], uv: [Point; 3]) -> [Point; 2] {
    let mut rows: [[f64; 5]; 3] = from_fn(|i| {
        let [x, y, z] = xyz[i];
        [x, y, z, uv[i][0], uv[i][1]]
    });
    for i in 0..3 {
        // 00459fb0 swaps only for a strict maximum. When the second
        // and third X magnitudes tie above the first, keep row zero.
        // The resulting float UVs can select different filter texels.
        // 0045a310 instead picks the first maximum and skips elimination
        // at zero pivots. Even a patch lying in Z=0 retains seam axes.
        let pivot = if LIGHTMAP {
            (i..3).find(|&j| (i..3).all(|k| rows[j][i].abs() >= rows[k][i].abs()))
        } else {
            (i + 1..3).find(|&j| (i..3).all(|k| k == j || rows[j][i].abs() > rows[k][i].abs()))
        }
        .unwrap_or(i);
        rows.swap(i, pivot);
        if LIGHTMAP && rows[i][i] == 0. {
            continue;
        }
        let inv = float(rows[i][i].recip());
        if !inv.is_finite() {
            return [BLACK; 2];
        }
        rows[i] = rows[i].map(|v| float(v * inv));
        for j in i + 1..3 {
            let factor = rows[j][i];
            rows[j] = from_fn(|k| float(rows[j][k] - factor * rows[i][k]));
        }
    }
    from_fn(|k| {
        let z = rows[2][3 + k];
        let y = float(rows[1][3 + k] - z * rows[1][2]);
        let x = float(rows[0][3 + k] - z * rows[0][2] - y * rows[0][1]);
        [x, y, z]
    })
}

#[test]
fn equal_larger_pivots_keep_the_first_filter_row() {
    // PONR surface 4494 filters a light from (-2696, 2800, -256)
    // reaching surface 4450. Swapping the tied rows selects V=38.
    let axes = texture_axes(
        [
            [-2368., 2692.5, -436.],
            [-2540., 2692.5, -436.],
            [-2540., 2692.5, -512.],
        ],
        [
            [0.625, 0.0625, 0.],
            [3.3125, 0.0625, 0.],
            [3.3125, 1.25, 0.],
        ],
    );
    // Both rows read from the original facet at +0xa8 and +0xb8.
    assert_eq!(
        axes,
        [
            stored([-0.0156249963, -0.0135097457, -4.48897169e-10]),
            stored([1.18308946e-10, -0.00250696368, -0.015625]),
        ]
    );
    let p = [-2366.78125, 2692.5, -471.];
    assert_eq!(
        axes.map(|a| (float(dot(a, p)).fract() * 64.) as i32),
        [38, 39]
    );
}

#[test]
fn flat_patch_keeps_lightmap_axes_at_zero_z_pivot() {
    // Recovered halls surface 132, last quad at 0045dfa0. A zero
    // projection would blend column 33 instead of the outer column 34.
    let axes = solve_axes::<true>(
        [
            [289.625, -2305.75, 0.],
            [289.625, -2416., 0.],
            [288., -2416., 0.],
        ],
        [
            [31.75 / 128., 0., 0.],
            [31.75 / 128., 10. / 128., 0.],
            [34. / 128., 10. / 128., 0.],
        ],
    );
    assert_eq!(
        axes,
        [
            stored([-0.00036951693, -0.0001539925, -0.01697766]),
            stored([-0.00504896, -0.0006341993, 0.008204561]),
        ]
    );
}

struct Face {
    two_sided: bool,
    patch: Option<[usize; 4]>,
    index: usize,
    polygon: Vec<Point>,
    plane: Plane,
    filter: Option<usize>,
    texture_uv: Option<Box<[Point; 2]>>,
    base: Point,
    projection_origin: Point,
    axes: [Point; 2],
    steps: [Point; 2],
    width: usize,
    offset: [usize; 2],
    atlas_uv: Vec<[f32; 2]>,
}

impl Face {
    // 0045ec40 clips the light-to-sample segment at the facet plane.
    // Negative normalized coordinates clamp to zero before wrapping.
    fn transmission(
        &self,
        scene: &Scene<'_>,
        origin: Point,
        sample: Point,
        accurate: bool,
    ) -> [f32; 3] {
        let material = &scene.facets[self.filter.unwrap()]
            .filter
            .as_ref()
            .unwrap()
            .material;
        let Some(axes) = &self.texture_uv else {
            return material.factor([0.; 2]);
        };
        let a = float(self.plane.signed(origin));
        let b = float(self.plane.signed(sample));
        if (a < 0.) == (b < 0.) {
            return [1.; 3];
        }
        let p = stored(add(origin, scale(sub(sample, origin), float(a / (a - b)))));
        let uv = from_fn(|k| float(dot(axes[k], p)).max(0.).fract() * material.dimension(k));
        if accurate {
            material.accurate_factor(uv)
        } else {
            material.factor(uv)
        }
    }
}

struct Opening {
    to: usize,
    plane: Plane,
    polygon: Vec<Point>,
    center: Point,
    radius: f64,
}

impl Opening {
    fn new(to: usize, plane: Plane, polygon: Vec<Point>) -> Self {
        // 004659b0 stores each addition and each displacement as a float.
        // Recompute for the reversed winding, whose sum can round differently.
        let sum = polygon.iter().fold(BLACK, |s, &p| stored(add(s, p)));
        let center = sum.map(|v| float(v / polygon.len() as f64));
        let radius = polygon
            .iter()
            .map(|&p| length(stored(sub(p, center))))
            .fold(0., f64::max);
        Self {
            to,
            plane,
            polygon,
            center,
            radius: float(radius),
        }
    }

    fn reaches(&self, cap: Plane) -> bool {
        // 00461970 rejects the entire sphere without the corner tolerance.
        // A spurious split changes the areas of the fragments painted later.
        cap.signed(self.center) >= -self.radius
            && self.polygon.iter().any(|&p| cap.signed(p) > -0.01)
    }
}

#[test]
fn narrow_portal_behind_receiver_does_not_split_the_beam() {
    // ruscus58 SPRT1, clusters 297 -> 295, behind surface 1745.
    let polygon = [
        [-333.607635, 235.856949, 2368.286865],
        [-333.690491, 236., 2368.],
        [-278.266602, 268., 2368.],
        [-278.183777, 267.855743, 2368.286865],
    ]
    .map(stored);
    let cap = Plane {
        normal: stored([-0.86601317, -0.5000211, -0.0003490916]),
        distance: float(170.154434),
    };
    let split = plane(
        cross(sub(polygon[0], polygon[1]), sub(polygon[2], polygon[1])),
        polygon[0],
    );
    let portal = Opening::new(295, split, polygon.to_vec());
    assert_eq!(portal.radius, 31.999732971191406);
    assert!((-0.01..0.).contains(&cap.signed(polygon[0])));
    assert!(!portal.reaches(cap));
    assert!(portal.reaches(Plane {
        distance: cap.distance - 0.01,
        ..cap
    }));
}

#[derive(Default)]
struct Cell {
    faces: Vec<std::ops::Range<usize>>,
    portals: Vec<Opening>,
}

pub(super) struct Geometry(Vec<Face>, Vec<Cell>);

#[derive(Clone)]
struct Visited(Vec<u64>);

impl Visited {
    fn new(count: usize) -> Self {
        Self(vec![0; count.div_ceil(64)])
    }

    fn contains(&self, id: usize) -> bool {
        self.0[id / 64] & (1 << (id % 64)) != 0
    }

    fn insert(&mut self, id: usize) -> bool {
        let fresh = !self.contains(id);
        self.0[id / 64] |= 1 << (id % 64);
        fresh
    }
}

impl Geometry {
    // VL_PointInSolidLeaf (0045eb90) tries both children within 0.1
    // units of a split. Edge texels often lie on a second wall.
    fn source_leaf(world: &World, origin: Point) -> Option<usize> {
        let mut stack = vec![0];
        while let Some(id) = stack.pop() {
            match &world.nodes[id] {
                Node::Leaf(l) if l.cluster.is_some() => return Some(id),
                Node::Leaf(_) => (),
                Node::Split { plane, children } => {
                    // 0045ebd9 rounds only after the subtraction.
                    let distance = float(world.planes.stored_plane(*plane as usize).signed(origin));
                    if distance <= float(0.1) {
                        stack.push(children[1]);
                    }
                    if distance >= -float(0.1) {
                        stack.push(children[0]);
                    }
                }
            }
        }
        None
    }

    pub(super) fn new(
        scene: &Scene<'_>,
        surfaces: &[[u8; 136]],
        vertices: &[u8],
        spacing: &[f64],
        options: LightOptions,
        no_cull: bool,
    ) -> Result<Option<Self>, String> {
        let legacy = options.legacy_bugs;
        let reproject = legacy && options.sample_size.or(options.lm_resolution).is_some();
        let mut faces = Vec::new();
        let mut filters = vec![None; surfaces.len()];
        let mut active = vec![false; surfaces.len()];
        for (i, facet) in scene.facets.iter().enumerate() {
            if let Some(slot) = active.get_mut(facet.surface) {
                *slot = true;
            }
            if facet.filter.is_some()
                && let Some(slot) = filters.get_mut(facet.surface)
            {
                slot.get_or_insert(i);
            }
        }
        let mut cells: Vec<Cell> = scene.world.nodes.iter().map(|_| Cell::default()).collect();
        for (index, s) in surfaces.iter().enumerate() {
            let two_sided = no_cull || scene.volume_emissions[index].emit_back;
            let texture = filters[index]
                .and_then(|id| scene.facets[id].filter.as_ref())
                .filter(|f| f.material.per_pixel());
            let indexed_uv = |points: &[[u8; 44]]| {
                texture.map(|_| {
                    Box::new(texture_axes(
                        from_fn(|k| vector(&points[k], 0)),
                        from_fn(|k| vector(&points[k], 12)),
                    ))
                })
            };
            if word(s, 8) != 2 && word(s, 24) == 0 {
                continue;
            }
            if word(s, 44) == u32::MAX && matches!(word(s, 8), 1 | 3) {
                // Vertex-lit meshes can stop a beam but have no atlas rectangle.
                if !active[index] {
                    continue;
                }
                let verts = vertices[atlas::span(s, vertices)?].as_chunks::<44>().0;
                Facet::indexed(
                    FacetMode::Volume,
                    Facet::indices(s, scene.indices)?,
                    verts,
                    |plane, points| {
                        let polygon: Vec<_> = points.iter().map(|p| vector(p, 0)).collect();
                        faces.push(Face {
                            two_sided,
                            patch: None,
                            index,
                            polygon,
                            plane,
                            filter: filters[index],
                            texture_uv: indexed_uv(points),
                            width: 0,
                            base: BLACK,
                            projection_origin: BLACK,
                            axes: [BLACK; 2],
                            steps: [BLACK; 2],
                            offset: [0; 2],
                            atlas_uv: Vec::new(),
                        });
                        Ok(())
                    },
                )?;
                continue;
            }
            if word(s, 8) == 2 {
                let receiver = word(s, 44) != u32::MAX;
                let filter = filters[index];
                let controls = &vertices[atlas::span(s, vertices)?];
                let grid = |rows, step| {
                    patch::Mesh::volume_grid(s, controls, rows, step, texture.is_some())
                };
                let mut mesh = grid(legacy, spacing[index])?;
                let fits = |m: &patch::Mesh| {
                    m.columns.len() == word(s, 56) as usize && m.rows.len() == word(s, 60) as usize
                };
                if receiver && !fits(&mesh) {
                    let Some((_, rows, step)) =
                        atlas::alternate_patch_grid(s, controls, legacy, spacing[index])
                    else {
                        return Err(format!(
                            "surface {index}: Mesh lightmap miscount ({}x{} archived, {}x{} rebuilt)",
                            word(s, 56),
                            word(s, 60),
                            mesh.columns.len(),
                            mesh.rows.len()
                        ));
                    };
                    mesh = grid(rows, step)?;
                    if !fits(&mesh) {
                        return Err(format!("surface {index}: Mesh lightmap miscount"));
                    }
                }
                let uv = mesh.take_facet_uv();
                let lightmap = std::mem::take(&mut mesh.atlas_uv);
                let width = mesh.columns.len();
                // 0045c070 assigns each original mesh facet a rectangle
                // in the expanded sample grid, excluding the far edges.
                let breaks = |ids: &[usize]| {
                    (0..ids.len())
                        .filter(|&i| i == 0 || ids[i] != ids[i - 1])
                        .collect::<Vec<_>>()
                };
                let xs = breaks(&mesh.columns);
                let ys = breaks(&mesh.rows);
                let grid = mesh.samples(false);
                for (col, x) in xs.windows(2).enumerate() {
                    for (row, y) in ys.windows(2).enumerate() {
                        let [a, b, c, d] = [(x[0], y[0]), (x[0], y[1]), (x[1], y[1]), (x[1], y[0])]
                            .map(|(i, j)| grid[j * width + i].0);
                        let mut emit = |polygon: Vec<Point>,
                                        plane: Plane,
                                        second: bool|
                         -> Result<(), String> {
                            let i = row * xs.len() + col;
                            let j = i + xs.len();
                            let ids = if second {
                                [i, j + 1, i + 1, j]
                            } else {
                                [i, j, j + 1, i + 1]
                            };
                            let patch_uv = texture.map(|_| {
                                let xyz = from_fn(|k| polygon[k]);
                                Box::new(texture_axes(xyz, from_fn(|k| uv[ids[k]])))
                            });
                            let offset = [48, 52].map(|i| word(s, i) as usize);
                            let atlas_uv: Vec<[f32; 2]> = ids[..polygon.len()]
                                .iter()
                                .map(|&id| from_fn(|k| lightmap[id][k] as f32 * 128.))
                                .collect();
                            let axes = solve_axes::<true>(
                                from_fn(|i| polygon[i]),
                                from_fn(|i| {
                                    [
                                        (f64::from(atlas_uv[i][0]) - offset[0] as f64 - 0.5) / 128.,
                                        (f64::from(atlas_uv[i][1]) - offset[1] as f64 - 0.5) / 128.,
                                        0.,
                                    ]
                                }),
                            );
                            faces.push(Face {
                                two_sided,
                                patch: Some([x[0], y[0], x[1], y[1]]),
                                atlas_uv,
                                index,
                                polygon,
                                plane,
                                filter,
                                texture_uv: patch_uv,
                                width: if receiver { width } else { 0 },
                                base: BLACK,
                                projection_origin: BLACK,
                                axes,
                                steps: [BLACK; 2],
                                offset,
                            });
                            Ok(())
                        };
                        if let Some(first) = facet_plane(a, b, c) {
                            if first.signed(d).abs() <= 0.1 && quad_matches(first, [a, b, c, d]) {
                                emit(vec![a, b, c, d], first, false)?;
                                continue;
                            }
                            emit(vec![a, b, c], first, false)?;
                        }
                        if let Some(second) = facet_plane(a, c, d) {
                            emit(vec![a, c, d], second, true)?;
                        }
                    }
                }
                continue;
            }
            if word(s, 8) != 1 || word(s, 24) == 0 || word(s, 44) == u32::MAX {
                return Ok(None);
            }
            let verts = vertices[atlas::span(s, vertices)?].as_chunks::<44>().0;
            let filter = filters[index];
            let steps = [76, 88].map(|i| vector(s, i));
            // 0045a310 projects on two world axes. The stored steps
            // also contain the slope along the dropped component, so
            // normalizing them gives incorrect coordinates on tilted faces.
            let (_, components) = atlas::projection_axes(vector(s, 100));
            if steps[0][components[0]] == 0. || steps[1][components[1]] == 0. {
                return Ok(None);
            }
            let mut projection_origin = vector(s, 64);
            let axes = from_fn(|k| {
                let mut axis = BLACK;
                let i = components[k];
                axis[i] = float(steps[k][i].recip());
                // 0045a310 snaps the primary vertices again using the
                // current LIGHT spacing. Beam rasterization can disagree
                // with the archived sample positions after an INI change.
                if reproject {
                    let step = spacing[index];
                    let mut lo = f64::INFINITY;
                    let mut hi = f64::NEG_INFINITY;
                    for v in verts {
                        let p = vector(v, 0)[i];
                        lo = lo.min(p);
                        hi = hi.max(p);
                    }
                    let start = (lo / step).floor();
                    let size = (hi / step).ceil() - start + 1.;
                    projection_origin[i] = float(start * step);
                    axis[i] = float(step.recip());
                    if size > 128. {
                        axis[i] = float(axis[i] * 128. / size);
                    }
                }
                axis
            });
            // 0045bea0 combines adjacent triangles sharing a reversed
            // edge. Each facet casts independently into the same atlas map.
            Facet::indexed(
                FacetMode::Volume,
                Facet::indices(s, scene.indices)?,
                verts,
                |plane, points| {
                    let polygon: Vec<_> = points.iter().map(|p| vector(p, 0)).collect();
                    faces.push(Face {
                        two_sided,
                        patch: None,
                        index,
                        polygon,
                        plane,
                        filter,
                        texture_uv: indexed_uv(points),
                        base: vector(s, 64),
                        projection_origin,
                        axes,
                        steps,
                        width: word(s, 56) as usize,
                        offset: [48, 52].map(|i| word(s, i) as usize),
                        atlas_uv: points
                            .iter()
                            .map(|p| [20, 24].map(|k| f32::from_bits(word(p, k)) * 128.))
                            .collect(),
                    });
                    Ok(())
                },
            )?;
        }
        let world = scene.world;
        // 0045c400 splits each facet, but 00459db0 links its entire
        // parent surface once per leaf. Keep one range per such link.
        let mut start = 0;
        for group in faces.chunk_by(|a, b| a.index == b.index) {
            let range = start..start + group.len();
            for face in group {
                visit_volume(world, face.polygon.clone(), None, |id, _| {
                    if cells[id].faces.last() != Some(&range) {
                        cells[id].faces.push(range.clone());
                    }
                    Ok(())
                })?;
            }
            start = range.end;
        }
        // Combined LIGHT already has the exact second-pass SPRT1 order.
        // Standalone LIGHT reconstructs the same leaf lists from disk.
        let rebuilt;
        let openings = if let Some(portals) = scene.portals {
            portals
        } else {
            let rendered = vec![false; world.planes.planes().len()];
            rebuilt = world.ordered_portals(Some(&rendered))?.0;
            &rebuilt
        };
        let cluster = |i: usize| match world.nodes.get(i) {
            Some(Node::Leaf(l)) => l.cluster,
            _ => None,
        };
        let mut portals: Vec<_> = openings
            .iter()
            .filter(|p| p.leaves.iter().all(|&id| cluster(id).is_some()))
            .collect();
        portals.sort_by_key(|p| cluster(p.leaves[0]));
        for portal in portals {
            let [mut front, mut back] = portal.leaves;
            let Node::Split { plane: id, .. } = world.nodes[portal.split.unwrap()] else {
                unreachable!()
            };
            let mut polygon = portal.points.clone();
            let normal = normalized(cross(
                sub(polygon[2], polygon[0]),
                sub(polygon[1], polygon[0]),
            ));
            if dot(normal, world.planes.planes()[id as usize].normal) < 0.99 {
                std::mem::swap(&mut front, &mut back);
            }
            // 00465c00 reloads SPRT1 coordinates through double then
            // float. The opening plane uses vertex 1 as the edge origin.
            for p in &mut polygon {
                *p = p.map(crate::bsp::visible::portal_coordinate);
            }
            let split = plane(
                cross(
                    stored(sub(polygon[0], polygon[1])),
                    stored(sub(polygon[2], polygon[1])),
                ),
                polygon[0],
            );
            cells[front]
                .portals
                .push(Opening::new(back, reverse(split), polygon.clone()));
            polygon.reverse();
            cells[back]
                .portals
                .push(Opening::new(front, split, polygon));
        }
        Ok(Some(Self(faces, cells)))
    }

    pub(super) fn paint_emitters(
        &self,
        maps: &mut [Vec<Texel>],
        scene: &Scene<'_>,
        volume: VolumeOptions,
        area_scale: f32,
        surfaces: &[[u8; 136]],
        vertices: &[u8],
    ) -> Result<(), String> {
        // 00463ea0 emits entities in file order across styles. 00464970
        // then interleaves point flares and area lights in surface order.
        // Both float accumulation and filters depend on that ordering.
        let mut beams: Vec<_> = scene
            .sources
            .styles
            .values()
            .flatten()
            .filter_map(|light| Some((light.origin, light.volume_point()?)))
            .collect();
        beams.sort_by_key(|(_, (_, _, a))| a.beam_order());
        let mut beams = beams.into_iter().peekable();
        let mut paint_through = |index, maps: &mut [Vec<Texel>]| -> Result<(), String> {
            while let Some((origin, (power, color, attenuation))) =
                beams.next_if(|(_, (_, _, a))| a.beam_order() <= (true, index))
            {
                self.cast(scene.world, origin, power, attenuation)?.paint(
                    maps,
                    scene,
                    volume,
                    color,
                    usize::MAX,
                );
            }
            Ok(())
        };
        // 0045c400 builds facets only for the world. 00464970 still
        // visits inline emitters, reading one winding of stored vertices
        // per surface, including every control in a patch.
        // 00464970 finishes every facet of a surface before starting its
        // back side. Cull None adds another complete reverse pass.
        let sides = |i: usize| 0..2 + usize::from(scene.volume_emissions[i].emit_back);
        let world = self
            .0
            .chunk_by(|a, b| a.index == b.index)
            .flat_map(|faces| {
                sides(faces[0].index).flat_map(move |side| {
                    faces
                        .iter()
                        .map(move |f| (f.index, f.plane.normal, Some(&f.polygon), side))
                })
            });
        let inline = surfaces
            .iter()
            .enumerate()
            .skip(scene.world_count)
            .filter(|(_, s)| matches!(word(&s[..], 8), 1 | 2))
            .flat_map(|(i, s)| sides(i).map(move |side| (i, vector(s, 100), None, side)));
        for (index, normal, polygon, side) in world.chain(inline) {
            paint_through(index, maps)?;
            let emission = scene.volume_emissions[index];
            let (hue, value) = if emission.flags & 4 != 0 {
                let Some(sky) = scene.sources.volume_sky() else {
                    continue;
                };
                sky
            } else if emission.flags & 1 != 0 && emission.value > 0. {
                (emission.color, emission.value)
            } else {
                continue;
            };
            let power = float(0.25 * f64::from(area_scale) * value);
            let mut winding = match polygon {
                Some(points) => points.clone(),
                None => vertices[atlas::span(&surfaces[index], vertices)?]
                    .as_chunks::<44>()
                    .0
                    .iter()
                    .map(|p| vector(p, 0))
                    .collect(),
            };
            // Reverse the source before splitting. Reversing the children
            // instead changes their first vertex and interpolation order.
            let n = if side == 0 {
                normal
            } else {
                scale(normal, -1.)
            };
            if side != 0 {
                winding.reverse();
            }
            let mut pending = vec![winding];
            let mut subdivided = false;
            while let Some(winding) = pending.pop() {
                if winding.len() < 3 {
                    continue;
                }
                if sources::split_emitter(&winding, &mut pending, true)? {
                    subdivided = true;
                    continue;
                }
                let center = stored(scale(
                    winding
                        .iter()
                        .copied()
                        .fold(BLACK, |s, p| stored(add(s, p))),
                    1. / winding.len() as f64,
                ));
                // 004642f0 measures each winding after reversal. On
                // inline control grids the new fan can have nonzero
                // area even when the forward fan collapses entirely.
                let area = winding_area(&winding);
                let flux = float(power * area);
                if area <= 0. || area > 20_000_000. || flux < 0. {
                    continue;
                }
                let center = stored(add(center, n));
                let origin = stored(add(center, scale(n, float(0.1))));
                let mut cast =
                    self.cast(scene.world, origin, flux, sources::Attenuation::area(n))?;
                cast.area = Some(&winding);
                cast.paint(
                    maps,
                    scene,
                    volume,
                    stored(scale(hue, 3. * power)),
                    usize::MAX,
                );
                if subdivided {
                    continue;
                }
                self.cast(
                    scene.world,
                    stored(add(center, scale(n, 24.))),
                    float(flux * float(0.05)),
                    Default::default(),
                )?
                .paint(maps, scene, volume, emission.color, usize::MAX);
            }
        }
        paint_through(usize::MAX, maps)
    }

    // 00465010 builds the reversed brush side. 004629f0 splits that
    // aperture across open leaves before 00462700 extrudes each piece.
    pub(super) fn paint_sun(
        &self,
        maps: &mut [Vec<Texel>],
        scene: &Scene<'_>,
        volume: VolumeOptions,
    ) -> Result<(), String> {
        let sources = &scene.sources;
        if sources.sun == BLACK {
            return Ok(());
        }
        let dir = stored(sources.sun_dir);
        for &(index, side) in &sources.sky_portals {
            let brush = &scene.world.brushes[index];
            let face = &brush.sides[side];
            if dot(face.plane.normal, dir) <= 0. {
                continue;
            }
            let mut poly = reverse(face.plane).seed_winding::<true>()?;
            let mut scratch = Vec::new();
            for (k, other) in brush.sides.iter().enumerate() {
                if k != side {
                    chop(&mut poly, &mut scratch, reverse(other.plane), 0.1);
                }
            }
            if poly.len() < 3 {
                continue;
            }
            let mut cast = Cast {
                area: None,
                direction: Some(dir),
                origin: poly[0],
                power: 0.,
                attenuation: Default::default(),
                geometry: self,
                hits: Vec::new(),
            };
            // 004629f0 visits back leaves first, including both children
            // for coplanar sky fragments. Each hit rounds RGB in place.
            visit_volume(scene.world, poly, None, |leaf, part| {
                if part.len() < 3 {
                    return Ok(());
                }
                let edges: Vec<_> = part
                    .iter()
                    .enumerate()
                    .map(|(i, &a)| {
                        let delta = stored(sub(part[(i + 1) % part.len()], a));
                        (
                            stored(add(a, scale(dir, 65536.))),
                            plane(cross(dir, delta), a),
                        )
                    })
                    .collect();
                let cap = Plane {
                    normal: scale(dir, -1.),
                    distance: float(-dot(dir, edges[0].0)),
                };
                self.trace_beam(
                    &mut cast,
                    leaf,
                    Beam {
                        edges,
                        cap,
                        target: None,
                        filters: Vec::new(),
                    },
                )
            })?;
            cast.paint(maps, scene, volume, sources.sun, usize::MAX);
        }
        Ok(())
    }

    pub(super) fn cast(
        &self,
        world: &World,
        origin: Point,
        power: f64,
        attenuation: sources::Attenuation,
    ) -> Result<Cast<'_>, String> {
        let mut result = Cast {
            area: None,
            direction: None,
            origin,
            power,
            attenuation,
            geometry: self,
            hits: Vec::new(),
        };
        if attenuation.area_normal.is_none() && attenuation.volume_strength(power, 1., 16.) <= 1. {
            return Ok(result);
        }
        let Some(leaf) = Self::source_leaf(world, origin) else {
            return Ok(result);
        };
        let radius = float(attenuation.radius(power));
        let count = if attenuation.area_normal.is_some() {
            4
        } else if attenuation.cone.is_some() {
            1
        } else {
            6
        };
        for side in 0..count {
            let beam = match attenuation.cone {
                Some((axis, slope)) => {
                    if axis == BLACK
                        || !axis.iter().all(|v| v.is_finite())
                        || slope <= 0.
                        || !slope.is_finite()
                    {
                        return Ok(result);
                    }
                    Beam::spot(origin, axis, slope, radius)
                }
                None if let Some(n) = attenuation.area_normal => {
                    Beam::area(origin, n, radius, side)
                }
                None => Beam::new(origin, side / 2, [-1., 1.][side % 2], radius),
            };
            self.trace_beam(&mut result, leaf, beam)?;
        }
        Ok(result)
    }

    fn trace_beam(&self, result: &mut Cast<'_>, leaf: usize, beam: Beam) -> Result<(), String> {
        let origin = result.origin;
        let cut_plane = |a, b| match result.direction {
            Some(dir) => plane(cross(dir, stored(sub(b, a))), a),
            None => plane(cross(stored(sub(b, a)), stored(sub(origin, a))), a),
        };
        let mut hits = Vec::new();
        // Every facet and portal is tested sequentially. Pending fragments
        // own their beams, so the clipping buffers can stay with this cast.
        let mut polygon = Vec::new();
        let mut poly = Vec::new();
        let mut scratch = Vec::new();
        let mut pending = vec![(
            beam,
            leaf,
            0,
            Visited::new(self.0.len()),
            Visited::new(self.1.len()),
        )];
        let mut splits = 0;
        // 00462529 resumes the caller's portal loop with the same beam
        // after visiting a child. Outside fragments have their own call
        // root and never return into the parent's remaining openings.
        let mut callers = Vec::new();
        // 00461970: each outside fragment resumes after the
        // current facet or portal with its own visited masks.
        while let Some((mut beam, mut cell, mut start, mut seen, mut visited)) = pending.pop() {
            'path: loop {
                visited.insert(cell);
                let local = &self.1[cell];
                let first = local.faces.partition_point(|range| range.end <= start);
                'faces: for id in local.faces[first..]
                    .iter()
                    .flat_map(|r| r.start.max(start)..r.end)
                {
                    if !seen.insert(id) {
                        continue;
                    }
                    let face = &self.0[id];
                    let back = result.direction.is_none() && face.plane.signed(origin) < 0.;
                    if back && !face.two_sided {
                        continue;
                    }
                    if !beam.intersection(face, back, &mut polygon, &mut poly, &mut scratch) {
                        continue;
                    }
                    for (j, &a) in polygon.iter().enumerate() {
                        let b = polygon[(j + 1) % polygon.len()];
                        let cut = cut_plane(a, b);
                        if beam.outside(cut) {
                            continue 'faces;
                        }
                        if let Some(other) = beam.split(cut) {
                            splits += 1;
                            if splits > 16384 {
                                return Err("volume subdivision limit exceeded".into());
                            }
                            pending.push((other, cell, id + 1, seen.clone(), visited.clone()));
                        }
                    }
                    beam.target = Some((
                        id,
                        if back {
                            reverse(face.plane)
                        } else {
                            face.plane
                        },
                    ));
                }
                'portals: for (i, portal) in local
                    .portals
                    .iter()
                    .enumerate()
                    .skip(start.saturating_sub(self.0.len()))
                {
                    if visited.contains(portal.to)
                        || (result.direction.is_none() && portal.plane.signed(origin) > 0.)
                    {
                        continue;
                    }
                    let cap = beam.target.map_or(beam.cap, |(_, p)| p);
                    if !portal.reaches(cap) {
                        continue;
                    }
                    if result.direction.is_some() || portal.plane.signed(origin).abs() > 0.1 {
                        poly.clone_from(&portal.polygon);
                        for &(_, edge) in &beam.edges {
                            if !clip_crossing(&mut poly, &mut scratch, edge) {
                                continue 'portals;
                            }
                        }
                    }
                    for (j, &a) in portal.polygon.iter().enumerate() {
                        let b = portal.polygon[(j + 1) % portal.polygon.len()];
                        let cut = cut_plane(a, b);
                        if beam.outside(cut) {
                            continue 'portals;
                        }
                        if let Some(other) = beam.split(cut) {
                            splits += 1;
                            if splits > 16384 {
                                return Err("volume subdivision limit exceeded".into());
                            }
                            pending.push((
                                other,
                                cell,
                                self.0.len() + i + 1,
                                seen.clone(),
                                visited.clone(),
                            ));
                        }
                    }
                    if i + 1 < local.portals.len() {
                        callers.push((cell, self.0.len() + i + 1));
                    }
                    cell = portal.to;
                    start = 0;
                    continue 'path;
                }
                if let Some(resume) = callers.pop() {
                    (cell, start) = resume;
                    continue 'path;
                }
                break;
            }
            if let Some((index, _)) = beam.target {
                // 004616b0 restarts at the source leaf after the
                // nearest translucent facet. Only the crossed facets
                // remain visited, including individual patch triangles.
                if self.0[index].filter.is_some() {
                    if beam.filters.len() >= 32 {
                        return Err("light volume crossed more than 32 filters".into());
                    }
                    let mut transmitted = beam.clone();
                    transmitted.target = None;
                    transmitted.filters.push(index);
                    let mut crossed = Visited::new(self.0.len());
                    for &id in &transmitted.filters {
                        crossed.insert(id);
                    }
                    pending.push((transmitted, leaf, 0, crossed, Visited::new(self.1.len())));
                }
                hits.push((index, beam));
            }
        }
        // 00461810 visits each outside fragment before carrying
        // on with the inside. Reverse our iterative traversal.
        for (i, beam) in hits.into_iter().rev() {
            let face = &self.0[i];
            if face.width == 0 {
                continue;
            }
            poly.clone_from(&face.polygon);
            for &(_, edge) in &beam.edges {
                // Projected receivers keep entirely coplanar windings.
                // Portal traversal's clip_crossing discards them.
                chop(&mut poly, &mut scratch, edge, 0.01);
            }
            if poly.len() >= 3 {
                result.hits.push((i, Hit::new(face, &poly, beam)));
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
struct Beam {
    edges: Vec<(Point, Plane)>,
    target: Option<(usize, Plane)>,
    cap: Plane,
    filters: Vec<usize>,
}

// 00461970 rejects BACK and ON for both facets and portals. Final
// rasterization (0045f4ac) rejects only BACK, so keep chop distinct.
pub(super) fn clip_crossing(poly: &mut Vec<Point>, scratch: &mut Vec<Point>, p: Plane) -> bool {
    // Most side planes accept or reject the entire winding. Only split
    // when it actually straddles the plane; preserve ON vertices.
    let mut front = false;
    let mut back = false;
    for &v in poly.iter() {
        let d = winding_distance(p, v);
        front |= d > 0.01;
        back |= d < -0.01;
        if front && back {
            chop(poly, scratch, p, 0.01);
            return poly.len() >= 3;
        }
    }
    if !front {
        poly.clear();
    }
    poly.len() >= 3
}

impl Beam {
    fn area(origin: Point, n: Point, radius: f64, side: usize) -> Self {
        let major = atlas::projection_axes(n).0;
        let depth = radius.max(4096.);
        let tangent = |i, sign| {
            let mut seed = BLACK;
            seed[(major + i) % 3] = 1.;
            stored(add(origin, stored(scale(cross(n, seed), sign * depth))))
        };
        let mut corners = [
            tangent(1, [-1., 1.][side / 2]),
            tangent(2, [-1., 1.][side % 2]),
            stored(add(origin, scale(n, depth))),
        ];
        // 004634c4 starts with the tangent order set by the two signs.
        // 00463679 compares the live dot product to the stored cap distance
        // and retries once, including when the radius rounds to zero.
        if side == 1 || side == 2 {
            corners.swap(0, 1);
        }
        let far = stored(add(origin, scale(n, radius)));
        let make_cap =
            |[a, b, c]: [Point; 3]| plane(cross(stored(sub(c, a)), stored(sub(b, a))), far);
        let mut cap = make_cap(corners);
        if cap.signed(origin) <= 0. {
            corners.swap(0, 1);
            cap = make_cap(corners);
        }
        Self::pyramid(origin, corners, cap)
    }

    // 00462ae0: the spotlight uses one broad octagonal volume.
    // The narrower circular falloff is evaluated at each sample.
    fn spot(origin: Point, axis: Point, slope: f64, radius: f64) -> Self {
        let mut seed = BLACK;
        seed[axis.iter().position(|v| v.abs() < 0.9).unwrap()] = 1.;
        let reach = 2. * radius;
        let depth = reach.max(4096.);
        let u = stored(scale(cross(axis, seed), float(depth * slope * 8.)));
        let v = stored(cross(axis, u));
        let corners: [Point; 8] = from_fn(|i| {
            let (s, c) = (22.5 + 45. * i as f64).to_radians().sin_cos();
            let offset = stored(add(scale(u, c), scale(v, s)));
            stored(add(stored(add(origin, offset)), scale(axis, depth)))
        });
        let normal = scale(axis, -1.);
        let cap = Plane {
            normal,
            distance: float(dot(normal, stored(add(origin, scale(axis, reach))))),
        };
        Self::pyramid(origin, corners, cap)
    }

    fn new(origin: Point, axis: usize, sign: f64, radius: f64) -> Self {
        // 00462ae0 stores the far corners before subtracting the origin.
        // The rounding is visible on beams from fractional bounce origins.
        let extent = radius.max(65536.);
        let mut corners = [(1., 1.), (1., -1.), (-1., -1.), (-1., 1.)].map(|(u, v)| {
            let mut p = origin;
            p[axis] += extent * sign;
            p[(axis + 1) % 3] += extent * u;
            p[(axis + 2) % 3] += extent * v;
            stored(p)
        });
        if sign > 0. {
            corners.swap(0, 2);
        }
        let mut normal = BLACK;
        normal[axis] = -sign;
        let cap = Plane {
            normal,
            distance: -sign * float(origin[axis] + sign * radius),
        };
        Self::pyramid(origin, corners, cap)
    }

    fn pyramid<const N: usize>(origin: Point, corners: [Point; N], cap: Plane) -> Self {
        let edges = corners
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let b = corners[(i + 1) % N];
                (
                    a,
                    plane(
                        cross(stored(sub(a, origin)), stored(sub(b, origin))),
                        origin,
                    ),
                )
            })
            .collect();
        Self {
            edges,
            target: None,
            filters: Vec::new(),
            cap,
        }
    }

    fn intersection(
        &self,
        face: &Face,
        back: bool,
        polygon: &mut Vec<Point>,
        poly: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
    ) -> bool {
        polygon.clone_from(&face.polygon);
        if back {
            polygon.reverse();
        }
        let cap = self.target.map_or(self.cap, |(_, p)| p);
        if !clip_crossing(polygon, scratch, cap) {
            return false;
        }
        // The side planes only decide visibility. Cut the beam using the
        // polygon clipped to its cap, before applying any side planes.
        poly.clone_from(polygon);
        self.edges
            .iter()
            .all(|&(_, p)| clip_crossing(poly, scratch, p))
    }

    fn outside(&self, cut: Plane) -> bool {
        self.edges
            .iter()
            .any(|e| winding_distance(cut, e.0) < -float(0.1))
            && self
                .edges
                .iter()
                .all(|e| winding_distance(cut, e.0) <= float(0.1))
    }

    // 00461050 stores a plane for the outgoing edge of every point.
    fn split(&mut self, cut: Plane) -> Option<Self> {
        let side = |p| {
            let d = winding_distance(cut, p);
            if d.abs() <= float(0.1) { 0. } else { d }
        };
        if !self.edges.iter().any(|e| side(e.0) < 0.) || !self.edges.iter().any(|e| side(e.0) > 0.)
        {
            return None;
        }
        let mut front = Vec::new();
        let mut back = Vec::new();
        for (i, &(a, edge)) in self.edges.iter().enumerate() {
            let b = self.edges[(i + 1) % self.edges.len()].0;
            let (da, db) = (side(a), side(b));
            if da >= 0. {
                front.push((a, if da == 0. && db <= 0. { cut } else { edge }));
            }
            if da <= 0. {
                back.push((
                    a,
                    if da == 0. && db >= 0. {
                        reverse(cut)
                    } else {
                        edge
                    },
                ));
            }
            if da * db < 0. {
                let fraction = float(da / (da - db));
                let mid = from_fn(|k| {
                    if cut.normal[k].abs() == 1. {
                        cut.normal[k] * cut.distance
                    } else {
                        float(a[k] + fraction * (b[k] - a[k]))
                    }
                });
                front.push((mid, if da > 0. { cut } else { edge }));
                back.push((mid, if da < 0. { reverse(cut) } else { edge }));
            }
        }
        self.edges = front;
        Some(Self {
            edges: back,
            target: self.target,
            filters: self.filters.clone(),
            cap: self.cap,
        })
    }
}

struct Hit {
    first_row: usize,
    rows: Vec<u128>,
    edges: Vec<Plane>,
    filters: Vec<usize>,
}

// Receiver widths are validated against the 128-column lightmap page.
fn patch_mask(start: usize, end: usize) -> u128 {
    debug_assert!(start < end && end <= 128);
    (u128::MAX << start) & (u128::MAX >> (128 - end))
}

fn row_span(mask: u128, width: usize) -> std::ops::Range<usize> {
    // Include interior columns between clipped edges. Zero gives an empty scan.
    let start = mask.trailing_zeros() as usize;
    let end = 128 - mask.leading_zeros() as usize;
    start..end.min(width)
}

#[test]
fn receiver_masks_cover_patch_rectangles_and_planar_interiors() {
    assert!(row_span(0, 128).is_empty());
    for start in 0..128 {
        for end in start + 1..=128 {
            let mask = patch_mask(start, end);
            assert_eq!(mask.count_ones() as usize, end - start);
            assert_eq!(row_span(mask, 128), start..end);
            let edges = (1u128 << start) | (1u128 << (end - 1));
            assert_eq!(row_span(edges, 128), start..end);
            assert_eq!(row_span(edges, 63), start..end.min(63));
        }
    }
}

impl Hit {
    // 0045f3d0 walks each projected edge along its dominant axis.
    // Only marked pixels are clipped; interior pixels take full strength.
    fn new(face: &Face, poly: &[Point], beam: Beam) -> Self {
        if let Some([x, y, end, bottom]) = face.patch {
            // Every pixel in a patch facet's half-open rectangle is clipped.
            let mask = patch_mask(x, end);
            return Self {
                first_row: y,
                rows: vec![mask; bottom - y],
                edges: beam.edges.into_iter().map(|e| e.1).collect(),
                filters: beam.filters,
            };
        }
        let mut first_row = 128;
        let mut last_row = 0;
        let coords: Vec<[f64; 2]> = poly
            .iter()
            .map(|&p| {
                // 0045f64c stores the relative position before projection.
                // Preserve fractions in the final column until the page ends.
                let relative = stored(sub(p, face.projection_origin));
                let uv = from_fn(|k| {
                    let v = float(dot(relative, face.axes[k]) + face.offset[k] as f64 + 0.5);
                    if v >= 128. { 127.5 } else { v.max(0.) }
                });
                first_row = first_row.min(uv[1] as usize);
                last_row = last_row.max(uv[1] as usize);
                uv
            })
            .collect();
        let start = first_row.saturating_sub(face.offset[1]);
        let mut rows = Vec::with_capacity((last_row + 1).saturating_sub(first_row));
        let mut mark = |x: usize, y: usize| {
            // 0045f3d0 limits the scan to the vertex Y range. Repeated
            // float slope additions can mark a row beyond either end
            // (PONR surface 1714 reaches 36.999996 below row 37).
            if x < face.offset[0] || y < face.offset[1] || x >= 128 || y < first_row || y > last_row
            {
                return;
            }
            let (x, y) = (x - face.offset[0], y - face.offset[1] - start);
            if rows.len() <= y {
                rows.resize(y + 1, 0);
            }
            rows[y] |= 1u128 << x;
        };
        for (i, &a) in coords.iter().enumerate() {
            let b = coords[(i + 1) % coords.len()];
            let delta = [0, 1].map(|k| float(b[k] - a[k]));
            let m = usize::from(delta[1].abs() >= delta[0].abs());
            let n = 1 - m;
            let mut cell = a.map(|v| v as usize);
            let end = b[m] as usize;
            let step = if delta[m] > 0. { 1 } else { -1 };
            let start = a[m].floor() + f64::from(step < 0);
            let mut pos = float(a[n] + (start - a[m]) * delta[n] / delta[m]);
            let slope = float(delta[n] / delta[m].abs());
            loop {
                mark(cell[0], cell[1]);
                if cell[m] == end {
                    break;
                }
                pos = float(pos + slope);
                if delta[n] <= 0. && pos < cell[n] as f64 {
                    cell[n] = cell[n].saturating_sub(1);
                    mark(cell[0], cell[1]);
                } else if delta[n] > 0. && pos > cell[n] as f64 + 1. {
                    cell[n] += 1;
                    mark(cell[0], cell[1]);
                }
                cell[m] = cell[m].wrapping_add_signed(step);
            }
        }
        Self {
            first_row: start,
            rows,
            edges: beam.edges.into_iter().map(|e| e.1).collect(),
            filters: beam.filters,
        }
    }
}

pub(super) struct Cast<'a> {
    area: Option<&'a [Point]>,
    direction: Option<Point>,
    geometry: &'a Geometry,
    origin: Point,
    power: f64,
    attenuation: sources::Attenuation,
    hits: Vec<(usize, Hit)>,
}

impl Cast<'_> {
    pub(super) fn paint(
        &self,
        maps: &mut [Vec<Texel>],
        scene: &Scene<'_>,
        volume: VolumeOptions,
        color: Point,
        order: usize,
    ) {
        let mut poly = Vec::new();
        let mut scratch = Vec::new();
        for (index, hit) in &self.hits {
            let face = &self.geometry.0[*index];
            let map = &mut maps[face.index];
            for (y, &mask) in (hit.first_row..map.len() / face.width).zip(&hit.rows) {
                for x in row_span(mask, face.width) {
                    let i = y * face.width + x;
                    let t = &map[i];
                    // 0045f3d0 only checks receiver coverage when clipping
                    // an edge pixel. Interior pixels take full strength.
                    if t.order >= order || (mask & (1 << x) != 0 && t.area <= 0.) {
                        continue;
                    }
                    let origin = self.direction.map_or(self.origin, |dir| {
                        let distance = float(dot(self.origin, dir) - dot(t.position, dir));
                        stored(add(t.position, scale(dir, distance)))
                    });
                    let delta = stored(sub(origin, t.position));
                    let factor = self.attenuation.cone_factor(self.origin, t.position, delta);
                    if factor <= 0. {
                        continue;
                    }
                    let distance = length(delta);
                    if distance == 0. {
                        continue;
                    }
                    // 0045f3d0 uses the indexed facet normal on planar
                    // receivers and the interpolated sample normal on patches.
                    let normal = if face.patch.is_some() {
                        t.normal
                    } else {
                        face.plane.normal
                    };
                    let cosine = float(dot(stored(scale(delta, distance.recip())), normal)).min(1.);
                    let d = float(distance).max(16.);
                    let strength = if self.direction.is_some() {
                        cosine
                    } else if let Some(polygon) = self.area {
                        float(sources::form_factor(polygon, t.position, normal))
                    } else {
                        float(
                            self.attenuation
                                .volume_strength(self.power * factor, cosine, d),
                        )
                    };
                    if strength
                        <= if self.area.is_some() || self.direction.is_some() {
                            0.
                        } else {
                            1.
                        }
                    {
                        continue;
                    }
                    let amount = if mask & (1 << x) == 0 {
                        strength
                    } else {
                        let quad = if face.patch.is_some() {
                            [i, i + face.width, i + face.width + 1, i + 1].map(|k| map[k].position)
                        } else {
                            let corner = |dx, dy| {
                                atlas_point(face.base, face.steps, x as f64 + dx, y as f64 + dy)
                            };
                            [
                                corner(-0.5, -0.5),
                                corner(-0.5, 0.5),
                                corner(0.5, 0.5),
                                corner(0.5, -0.5),
                            ]
                        };
                        poly.clear();
                        poly.extend(quad);
                        let Some(area) = hit.clipped_area(&mut poly, &mut scratch) else {
                            continue;
                        };
                        float(strength * area / t.area)
                    };
                    // 00460fb2 filters accumulated color even when a
                    // surviving polygon's area rounds to zero.
                    let t = &mut map[i];
                    t.color = stored(add(t.color, scale(color, amount)));
                    if !volume.no_filter {
                        for &id in &hit.filters {
                            let crossed = &self.geometry.0[id];
                            let factor = crossed.transmission(
                                scene,
                                origin,
                                t.position,
                                volume.accurate_filter,
                            );
                            t.color = stored(from_fn(|k| t.color[k] * f64::from(factor[k])));
                        }
                    }
                }
            }
        }
    }
}

impl Hit {
    fn clipped_area(&self, poly: &mut Vec<Point>, scratch: &mut Vec<Point>) -> Option<f64> {
        for &edge in &self.edges {
            chop(poly, scratch, edge, 0.);
            if poly.len() < 3 {
                return None;
            }
        }
        Some(winding_area(poly))
    }
}
