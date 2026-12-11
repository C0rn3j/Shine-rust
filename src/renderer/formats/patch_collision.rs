//! Collision-grid subdivision recovered from RendOGL 0x20034c20/0x20032d10.
//!
//! This is only the grid preparation stage, not facet generation or tracing.
//! The caller must not treat this as a complete patch collision implementation.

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
}
