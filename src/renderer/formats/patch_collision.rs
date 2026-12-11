//! Collision-grid subdivision recovered from RendOGL 0x20034c20/0x20032d10.
//!
//! Includes approximate triangle facets, bevel candidates and tracing. The
//! caller must not treat this as a complete patch collision implementation.

const MAX_GRID: usize = 129;
const FLATNESS: f32 = 16.0;
const COINCIDENT: f32 = 0.1;

#[derive(Debug, PartialEq, Eq)]
pub enum GridError {
    InvalidDimensions,
    InvalidPoint,
    CapacityExceeded,
}

#[derive(Debug, PartialEq)]
pub struct CollisionGrid {
    /// Outer index is the first grid dimension; inner index is the second.
    pub points: Vec<Vec<[f32; 3]>>,
    pub wraps: [bool; 2],
}

/// One plane of the facet clipping path; the inside half-space is n·p <= d.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipPlane {
    pub normal: [f32; 3],
    pub distance: f32,
}

/// One precomputed facet. Border orientation matches the renderer's
/// classification: false accepts the negative side, true the positive side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facet {
    pub surface: usize,
    pub borders: Vec<(usize, bool)>,
}

/// Approximate facets built from the recovered collision grid. The original
/// merges coplanar quads and constructs bevels from clipped windings; this
/// preview uses triangle windings and candidate bevels.
pub struct PatchCollision {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub planes: Vec<ClipPlane>,
    pub facets: Vec<Facet>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatchTrace {
    pub fraction: f32,
    pub normal: [f32; 3],
}

impl PatchCollision {
    pub fn from_grid(grid: &CollisionGrid) -> Option<Self> {
        let height = grid.points.len();
        let width = grid.points.first()?.len();
        if height < 2 || width < 2 || grid.points.iter().any(|r| r.len() != width) { return None; }
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in grid.points.iter().flatten() {
            for i in 0..3 { min[i] = min[i].min(p[i]); max[i] = max[i].max(p[i]); }
        }
        let mut result = Self { min, max, planes: Vec::new(), facets: Vec::new() };
        let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn::<_, 3, _>(|i| a[i] - b[i]);
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
        let dot = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| a[i]*b[i]).sum::<f32>();
        for y in 0..height - 1 {
            for x in 0..width - 1 {
                let a = grid.points[y][x];
                let b = grid.points[y + 1][x];
                let c = grid.points[y + 1][x + 1];
                let d = grid.points[y][x + 1];
                for triangle in [[a, b, c], [c, d, a]] {
                    let n = cross(sub(triangle[2], triangle[0]), sub(triangle[1], triangle[0]));
                    let len = dot(n, n).sqrt();
                    if len <= 1e-6 || !len.is_finite() { continue; }
                    let n = n.map(|v| v / len);
                    let surface = result.planes.len();
                    result.planes.push(ClipPlane { normal: n, distance: dot(n, triangle[0]) });
                    let mut borders = Vec::new();
                    for (i, j, opposite) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
                        let edge_normal = cross(sub(triangle[j], triangle[i]), n);
                        let edge_length = dot(edge_normal, edge_normal).sqrt();
                        // The renderer's plane constructor normalizes normals;
                        // otherwise the trace's fixed 0.125 bias changes with
                        // the length of the edge used to build the plane.
                        let edge_normal = edge_normal.map(|v| v / edge_length);
                        let distance = dot(edge_normal, triangle[i]);
                        let interior = dot(edge_normal, triangle[opposite]) > distance;
                        let index = result.planes.len();
                        result.planes.push(ClipPlane { normal: edge_normal, distance });
                        borders.push((index, interior));
                    }
                    // Add the axial and edge/axis bevel candidates described
                    // by AddPatchFacetBevelPlanes. Our winding is the input
                    // triangle, not the original clipped/merged winding.
                    let mut add_bevel = |plane: ClipPlane| {
                        let same = |other: ClipPlane| {
                            let d = dot(plane.normal, other.normal);
                            (d > 0.9999 && (plane.distance - other.distance).abs() < 0.1)
                                || (d < -0.9999 && (plane.distance + other.distance).abs() < 0.1)
                        };
                        if same(result.planes[surface]) || borders.iter().any(|&(i, _)| same(result.planes[i])) {
                            return;
                        }
                        let index = result.planes.len();
                        result.planes.push(plane);
                        borders.push((index, false));
                    };
                    for axis in 0..3 {
                        for sign in [-1.0, 1.0] {
                            let mut normal = [0.0; 3];
                            normal[axis] = sign;
                            let distance = triangle.iter().map(|&p| dot(normal, p)).fold(f32::NEG_INFINITY, f32::max);
                            add_bevel(ClipPlane { normal, distance });
                        }
                    }
                    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                        let edge = sub(triangle[i], triangle[j]);
                        let len = dot(edge, edge).sqrt();
                        if len < 0.5 { continue; }
                        let edge = edge.map(|v| v / len);
                        if edge.iter().any(|v| (v.abs() - 1.0).abs() < 0.0001) { continue; }
                        for axis in 0..3 {
                            for sign in [-1.0, 1.0] {
                                let mut axial = [0.0; 3];
                                axial[axis] = sign;
                                let normal = cross(edge, axial);
                                let length = dot(normal, normal).sqrt();
                                if length < 0.5 { continue; }
                                let normal = normal.map(|v| v / length);
                                let distance = dot(normal, triangle[i]);
                                if triangle.iter().any(|&p| dot(normal, p) - distance > 0.1) { continue; }
                                add_bevel(ClipPlane { normal, distance });
                            }
                        }
                    }
                    result.facets.push(Facet { surface, borders });
                }
            }
        }
        (!result.facets.is_empty()).then_some(result)
    }

    pub fn overlaps(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        (0..3).all(|i| max[i] >= self.min[i] && min[i] <= self.max[i])
            && box_overlaps_facets(&self.planes, &self.facets, min, max)
    }

    /// Sweep against preview facets. Their bevels and merging do not yet match
    /// the DLL, so this is not an exact DLL trace.
    pub fn trace_box(&self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3])
        -> Option<PatchTrace>
    {
        if (0..3).any(|i| !start[i].is_finite() || !end[i].is_finite()
            || !min[i].is_finite() || !max[i].is_finite() || min[i] > max[i]) {
            return None;
        }
        if (0..3).any(|i| start[i].max(end[i]) + max[i] < self.min[i] - 0.125
            || start[i].min(end[i]) + min[i] > self.max[i] + 0.125) {
            return None;
        }
        let mut best: Option<PatchTrace> = None;
        for facet in &self.facets {
            let Some(surface) = self.planes.get(facet.surface).copied() else { continue };
            let mut enter = -1.0;
            let mut exit = 1.0;
            let mut normal = surface.normal;
            let expand = |mut p: ClipPlane| {
                let offset: f32 = (0..3).map(|i|
                    p.normal[i] * if p.normal[i] < 0.0 { max[i] } else { min[i] }).sum();
                p.distance -= offset;
                p
            };
            let Some(updated) = clip_trace_plane(expand(surface), start, end, &mut enter, &mut exit)
                else { continue };
            if updated { normal = surface.normal; }
            let mut valid = true;
            for &(index, inward) in &facet.borders {
                let Some(mut plane) = self.planes.get(index).copied() else { valid = false; break };
                if inward {
                    plane.normal = plane.normal.map(|v| -v);
                    plane.distance = -plane.distance;
                }
                match clip_trace_plane(expand(plane), start, end, &mut enter, &mut exit) {
                    None => { valid = false; break; }
                    Some(true) => normal = plane.normal,
                    Some(false) => {}
                }
            }
            if valid && enter >= 0.0 && enter < exit
                && best.is_none_or(|hit| enter < hit.fraction) {
                best = Some(PatchTrace { fraction: enter, normal });
            }
        }
        best
    }
}

/// Stationary AABB overlap primitive from RendOGL 0x20035520, excluding its
/// optional best-contact-plane output. Facets with invalid indices are ignored.
pub fn box_overlaps_facets(planes: &[ClipPlane], facets: &[Facet], min: [f32; 3], max: [f32; 3]) -> bool {
    if (0..3).any(|i| !min[i].is_finite() || !max[i].is_finite() || min[i] > max[i]) {
        return false;
    }
    let center = std::array::from_fn::<_, 3, _>(|i| (min[i] + max[i]) * 0.5);
    let half = std::array::from_fn::<_, 3, _>(|i| (max[i] - min[i]) * 0.5);
    let classify = |plane: ClipPlane| {
        let distance = (0..3).map(|i| center[i] * plane.normal[i]).sum::<f32>() - plane.distance;
        let radius = (0..3).map(|i| (half[i] * plane.normal[i]).abs()).sum::<f32>();
        if distance < -radius { 0 } else if distance > radius { 1 } else { 2 }
    };
    facets.iter().any(|facet| {
        planes.get(facet.surface).is_some_and(|&p| classify(p) == 2)
            && facet.borders.iter().all(|&(i, inward)| {
                planes.get(i).is_some_and(|&p| {
                    let side = classify(p);
                    side == 2 || side == i32::from(inward)
                })
            })
    })
}

/// Clip an interval as in RendOGL 0x20027be0. `None` rejects the segment;
/// the boolean reports whether this plane updated the entering fraction.
/// The caller supplies the original initial interval (-1, 1).
pub fn clip_trace_plane(
    plane: ClipPlane, start: [f32; 3], end: [f32; 3], enter: &mut f32, exit: &mut f32,
) -> Option<bool> {
    let distance = |p: [f32; 3]| (0..3).map(|i| plane.normal[i] * p[i]).sum::<f32>() - plane.distance;
    let start_distance = distance(start);
    let end_distance = distance(end);
    if start_distance > 0.0 {
        if end_distance >= 0.125 || start_distance <= end_distance { return None; }
        let fraction = ((start_distance - 0.125) / (start_distance - end_distance)).max(0.0);
        if fraction > *enter {
            *enter = fraction;
            return Some(true);
        }
    } else if end_distance > 0.0 {
        let fraction = ((start_distance + 0.125) / (start_distance - end_distance)).min(1.0);
        if fraction < *exit { *exit = fraction; }
    }
    Some(false)
}

fn midpoint(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| (a[i] + b[i]) * 0.5)
}

fn coincident(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= COINCIDENT)
}

fn wrapped(grid: &[Vec<[f32; 3]>]) -> bool {
    grid[0].iter().zip(grid.last().unwrap()).all(|(&a, &b)| coincident(a, b))
}

fn subdivide_rows(grid: &mut Vec<Vec<[f32; 3]>>) -> Result<(), GridError> {
    let mut i = 0;
    while i + 2 < grid.len() {
        let flat = (0..grid[0].len()).all(|j| {
            let chord = midpoint(grid[i][j], grid[i + 2][j]);
            let curve = midpoint(midpoint(grid[i][j], grid[i + 1][j]),
                midpoint(grid[i + 1][j], grid[i + 2][j]));
            (0..3).map(|k| (curve[k] - chord[k]).powi(2)).sum::<f32>().sqrt() < FLATNESS
        });
        if flat {
            grid.remove(i + 1);
            i += 1;
        } else {
            if grid.len() + 2 > MAX_GRID { return Err(GridError::CapacityExceeded); }
            let left: Vec<_> = (0..grid[0].len()).map(|j| midpoint(grid[i][j], grid[i + 1][j])).collect();
            let right: Vec<_> = (0..grid[0].len()).map(|j| midpoint(grid[i + 1][j], grid[i + 2][j])).collect();
            let middle: Vec<_> = left.iter().zip(&right).map(|(&a, &b)| midpoint(a, b)).collect();
            grid.splice(i + 1..i + 2, [left, middle, right]);
        }
    }
    let mut i = 0;
    while i + 1 < grid.len() {
        if grid[i].iter().zip(&grid[i + 1]).all(|(&a, &b)| coincident(a, b)) {
            grid.remove(i + 1);
        } else {
            i += 1;
        }
    }
    Ok(())
}

fn transpose(grid: Vec<Vec<[f32; 3]>>) -> Vec<Vec<[f32; 3]>> {
    (0..grid[0].len()).map(|j| grid.iter().map(|row| row[j]).collect()).collect()
}

/// Prepare the two-dimensional control grid. Input is row-major as in SVertexes.
/// A checked capacity error replaces the original fixed-array overflow behavior.
pub fn prepare_grid(width: usize, height: usize, control: &[[f32; 3]]) -> Result<CollisionGrid, GridError> {
    if width < 3 || height < 3 || width > MAX_GRID || height > MAX_GRID
        || width % 2 == 0 || height % 2 == 0 || width.checked_mul(height) != Some(control.len()) {
        return Err(GridError::InvalidDimensions);
    }
    if control.iter().flatten().any(|v| !v.is_finite()) { return Err(GridError::InvalidPoint); }
    let mut points: Vec<Vec<_>> = (0..width)
        .map(|x| (0..height).map(|y| control[y * width + x]).collect()).collect();
    let first_wrap = wrapped(&points);
    subdivide_rows(&mut points)?;
    points = transpose(points);
    let second_wrap = wrapped(&points);
    subdivide_rows(&mut points)?;
    Ok(CollisionGrid { points, wraps: [first_wrap, second_wrap] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_facet_planes_have_unit_normals_at_different_scales() {
        for size in [0.1, 1.0, 1000.0] {
            let grid = CollisionGrid {
                points: vec![vec![[0.0, 0.0, 0.0], [size, 0.0, 0.0]],
                             vec![[0.0, size, 0.0], [size, size, 0.0]]],
                wraps: [false, false],
            };
            let patch = PatchCollision::from_grid(&grid).unwrap();
            for plane in patch.planes {
                let length = plane.normal.iter().map(|x| x * x).sum::<f32>().sqrt();
                assert!((length - 1.0).abs() < 1e-5, "size={size}, normal={:?}", plane.normal);
            }
        }
    }

    #[test]
    fn sloped_triangle_gets_axial_bevels_bounding_its_vertices() {
        let grid = CollisionGrid {
            points: vec![vec![[0., 0., 0.], [4., 0., 2.]],
                         vec![[0., 4., 3.], [4., 4., 6.]]],
            wraps: [false, false],
        };
        let patch = PatchCollision::from_grid(&grid).unwrap();
        let facet = &patch.facets[0];
        let triangle = [[0., 0., 0.], [0., 4., 3.], [4., 4., 6.]];
        for axis in 0..3 {
            for sign in [-1.0, 1.0] {
                let expected = triangle.iter().map(|p| p[axis] * sign).fold(f32::NEG_INFINITY, f32::max);
                assert!(facet.borders.iter().any(|&(i, inward)| {
                    let plane = patch.planes[i];
                    !inward && (plane.normal[axis] - sign).abs() < 1e-5
                        && (0..3).filter(|&j| j != axis).all(|j| plane.normal[j].abs() < 1e-5)
                        && (plane.distance - expected).abs() < 1e-5
                }), "axis={axis}, sign={sign}");
            }
        }
        assert!(facet.borders.iter().skip(3).any(|&(i, _)| {
            patch.planes[i].normal.iter().filter(|v| v.abs() > 0.0001).count() >= 2
        }), "expected a non-axial edge bevel");
    }

    #[test]
    fn preview_patch_trace_clips_a_box_against_front_surface() {
        let patch = PatchCollision {
            min: [-10., -10., 0.], max: [10., 10., 0.],
            planes: vec![ClipPlane { normal: [0., 0., 1.], distance: 0. }],
            facets: vec![Facet { surface: 0, borders: vec![] }],
        };
        let hit = patch.trace_box([0., 0., 10.], [0., 0., -10.], [-1., -1., 0.], [1., 1., 2.]).unwrap();
        assert!((hit.fraction - 0.49375).abs() < 0.00001);
        assert_eq!(hit.normal, [0., 0., 1.]);
        assert_eq!(patch.trace_box([0., 0., -10.], [0., 0., 10.], [-1., -1., 0.], [1., 1., 2.]), None);
    }

    #[test]
    fn flat_grid_collapses_to_corners() {
        let control: Vec<_> = (0..3).flat_map(|y| (0..3).map(move |x| [x as f32, y as f32, 0.])).collect();
        let grid = prepare_grid(3, 3, &control).unwrap();
        assert_eq!(grid.points, vec![vec![[0., 0., 0.], [2., 0., 0.]], vec![[0., 2., 0.], [2., 2., 0.]]]);
        assert_eq!(grid.wraps, [false, false]);
    }

    #[test]
    fn curved_grid_subdivides_and_invalid_inputs_fail() {
        let control: Vec<_> = (0..3).flat_map(|y| (0..3).map(move |x| [x as f32 * 64., y as f32 * 64., if x == 1 { 128. } else { 0. }])).collect();
        let grid = prepare_grid(3, 3, &control).unwrap();
        assert!(grid.points[0].len() > 2);
        assert_eq!(prepare_grid(2, 3, &control), Err(GridError::InvalidDimensions));
    }

    #[test]
    fn trace_plane_clips_with_original_epsilon_and_rejects_outside() {
        let plane = ClipPlane { normal: [1., 0., 0.], distance: 0. };
        let (mut enter, mut exit) = (-1., 1.);
        assert_eq!(clip_trace_plane(plane, [2., 0., 0.], [-2., 0., 0.], &mut enter, &mut exit), Some(true));
        assert_eq!(enter, 1.875 / 4.);
        assert_eq!(exit, 1.);
        assert_eq!(clip_trace_plane(plane, [2., 0., 0.], [1., 0., 0.], &mut enter, &mut exit), None);
        let (mut enter, mut exit) = (-1., 1.);
        assert_eq!(clip_trace_plane(plane, [-2., 0., 0.], [2., 0., 0.], &mut enter, &mut exit), Some(false));
        assert_eq!(exit, 1.875 / 4.);
        assert_eq!(enter, -1.);
    }

    #[test]
    fn box_facet_test_uses_surface_straddle_and_oriented_borders() {
        let planes = [
            ClipPlane { normal: [0., 0., 1.], distance: 0. },
            ClipPlane { normal: [1., 0., 0.], distance: 10. },
            ClipPlane { normal: [0., 1., 0.], distance: 0. },
        ];
        let facets = [Facet { surface: 0, borders: vec![(1, false), (2, true)] }];
        assert!(box_overlaps_facets(&planes, &facets, [2., 2., -1.], [3., 3., 1.]));
        assert!(!box_overlaps_facets(&planes, &facets, [11., 2., -1.], [12., 3., 1.]));
        assert!(!box_overlaps_facets(&planes, &facets, [2., -3., -1.], [3., -2., 1.]));
        assert!(!box_overlaps_facets(&planes, &facets, [2., 2., 1.], [3., 3., 2.]));
        assert!(box_overlaps_facets(&planes, &facets, [10., 2., 0.], [11., 3., 1.]));
        assert!(!box_overlaps_facets(&planes, &[Facet { surface: 99, borders: vec![] }], [0.; 3], [1.; 3]));
    }

    #[test]
    fn generated_grid_facets_collide_only_at_the_patch() {
        let control: Vec<_> = (0..3).flat_map(|y| (0..3).map(move |x| [x as f32 * 8., y as f32 * 8., 0.])).collect();
        let patch = PatchCollision::from_grid(&prepare_grid(3, 3, &control).unwrap()).unwrap();
        assert!(patch.overlaps([4., 4., -1.], [6., 6., 1.]));
        assert!(!patch.overlaps([4., 4., 2.], [6., 6., 3.]));
        assert!(!patch.overlaps([20., 4., -1.], [22., 6., 1.]));
    }
}
