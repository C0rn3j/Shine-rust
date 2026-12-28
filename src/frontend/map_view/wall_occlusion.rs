//! Conservative main-view occlusion by axis-aligned opaque walls.
use super::{LoadedSurface, SurfaceBlend, aabb_outside_frustum};

#[derive(Clone, Copy)]
pub(crate) struct WallOccluders([Option<Rectangle>; 2]);

#[derive(Clone, Copy)]
struct Rectangle {
    eye: [f32; 3],
    axis: usize,
    distance: f32,
    min_depth: f32,
    lo: [f32; 3],
    hi: [f32; 3],
}

impl WallOccluders {
    #[allow(dead_code)]
    pub(crate) fn find(
        surfaces: &[LoadedSurface],
        eye: [f32; 3],
        forward: [f32; 3],
        near: f32,
        near_radius: f32,
        planes: &[[f32; 4]; 4],
    ) -> Option<Self> {
        Self::find_iter(surfaces.iter(), eye, forward, near, near_radius, planes)
    }

    pub(crate) fn find_in_candidates(
        surfaces: &[LoadedSurface],
        candidates: &[usize],
        eye: [f32; 3],
        forward: [f32; 3],
        near: f32,
        near_radius: f32,
        planes: &[[f32; 4]; 4],
    ) -> Option<Self> {
        Self::find_iter(
            candidates.iter().map(|&idx| &surfaces[idx]),
            eye,
            forward,
            near,
            near_radius,
            planes,
        )
    }

    fn find_iter<'a>(
        surfaces: impl Iterator<Item = &'a LoadedSurface>,
        eye: [f32; 3],
        forward: [f32; 3],
        near: f32,
        near_radius: f32,
        planes: &[[f32; 4]; 4],
    ) -> Option<Self> {
        // A wide view can look straight down a corridor at its edge even
        // when the crosshair points at the other wall. Keep both axes.
        let mut closest = [f32::INFINITY; 2];
        let mut result = [None; 2];
        for s in surfaces {
            let lo = s.bounds_min;
            let hi = s.bounds_max;
            let axis = usize::from(lo[0] != hi[0]);
            let side = 1 - axis;
            let distance = lo[axis] - eye[axis];
            // Keep the entire near rectangle on the camera side of the wall.
            if lo[axis] != hi[axis]
                || distance * forward[axis] <= 0.0
                || distance.abs() <= near_radius + 1.0
                || distance.abs() >= closest[axis]
                || ![side, 2]
                    .into_iter()
                    .all(|i| lo[i] + 1.0 < eye[i] && eye[i] < hi[i] - 1.0)
                || s.blend != SurfaceBlend::Opaque
                || s.is_portal_surface()
                || s.mover.is_some()
                || s.rotator.is_some()
                || s.breakable.is_some()
                || s.patch_source.is_some()
                || s.wave_deform.is_some()
                || !(4..=16).contains(&s.vertices.len())
                || s.indices.len() != 3 * (s.vertices.len() - 2)
                || aabb_outside_frustum(planes, lo, hi)
            {
                continue;
            }
            let wall = Rectangle::new(eye, axis, lo, hi, near);
            if wall.min_depth.is_finite()
                && wall.filled(s.indices.as_slice(), s.cull_mode, |i| {
                    s.vertices[i].position
                })
            {
                result[axis] = Some(wall);
                closest[axis] = distance.abs();
            }
        }
        result.iter().any(Option::is_some).then_some(Self(result))
    }

    pub(crate) fn hides(&self, lo: [f32; 3], hi: [f32; 3]) -> bool {
        self.0.iter().flatten().any(|wall| wall.hides(lo, hi))
    }
}

impl Rectangle {
    fn new(eye: [f32; 3], axis: usize, lo: [f32; 3], hi: [f32; 3], near: f32) -> Self {
        let distance = lo[axis] - eye[axis];
        // At long range the depth buffer can tie even for separated faces.
        // Along one ray the depth difference is at least near/z_wall *
        // (1 - wall_distance/box_distance). Budget two 16-bit depth steps
        // using the active near plane and farthest wall corner.
        let range = (0..3)
            .map(|i| (lo[i] - eye[i]).abs().max((hi[i] - eye[i]).abs()).powi(2))
            .sum::<f32>()
            .sqrt();
        let margin = 1.0 - 2.0 * range / (65535.0 * near);
        let min_depth = if margin > 0.0 {
            (distance.abs() / margin).max(distance.abs() + 1.0)
        } else {
            f32::INFINITY
        };
        Self {
            eye,
            axis,
            distance,
            min_depth,
            lo,
            hi,
        }
    }

    // BSP cuts can add vertices along an otherwise rectangular edge. Every
    // triangle must face the same way, and every edge inside the rectangle
    // must cancel with exactly one reversed edge. This leaves no interior
    // boundary where a hole or triangular trim could expose the scene.
    fn filled(self, indices: &[u32], cull: u8, position: impl Fn(usize) -> [f32; 3]) -> bool {
        let side = 1 - self.axis;
        let mut winding = None;
        let mut edges = [0u16; 16];
        let count = indices.len() / 3 + 2;
        for tri in indices.chunks_exact(3) {
            let mut p = [[0.0; 3]; 3];
            for (v, &idx) in p.iter_mut().zip(tri) {
                if idx as usize >= count {
                    return false;
                }
                *v = position(idx as usize);
                if v[self.axis] != self.lo[self.axis]
                    || [side, 2]
                        .into_iter()
                        .any(|i| !(self.lo[i]..=self.hi[i]).contains(&v[i]))
                {
                    return false;
                }
            }
            let [a, b, c] = p;
            let area = (b[side] - a[side]) * (c[2] - a[2]) - (c[side] - a[side]) * (b[2] - a[2]);
            let front = (area * self.distance < 0.0) ^ (self.axis == 1);
            if !area.is_finite()
                || area == 0.0
                || winding.is_some_and(|prev| prev != front)
                || (cull == 0 && front)
                || (cull == 1 && !front)
            {
                return false;
            }
            winding = Some(front);
            for i in 0..3 {
                let j = (i + 1) % 3;
                if [side, 2]
                    .into_iter()
                    .any(|k| p[i][k] == p[j][k] && (p[i][k] == self.lo[k] || p[i][k] == self.hi[k]))
                {
                    continue;
                }
                let (u, v) = (tri[i] as usize, tri[j] as usize);
                if edges[u] & (1 << v) != 0 {
                    return false;
                }
                edges[u] |= 1 << v;
            }
        }
        indices.chunks_exact(3).all(|tri| {
            (0..3).all(|i| {
                let (u, v) = (tri[i] as usize, tri[(i + 1) % 3] as usize);
                edges[u] & (1 << v) == 0 || edges[v] & (1 << u) != 0
            })
        })
    }

    fn hides(&self, lo: [f32; 3], hi: [f32; 3]) -> bool {
        let a = self.axis;
        let nearest = if self.distance > 0.0 { lo[a] } else { hi[a] };
        let depth = nearest - self.eye[a];
        if depth.signum() != self.distance.signum() || depth.abs() <= self.min_depth {
            return false;
        }
        // Project the nearest face onto the wall. The other face projects
        // closer to the eye's perpendicular foot, already inside the inset.
        let t = self.distance / depth;
        [1 - a, 2].into_iter().all(|i| {
            self.eye[i] + (lo[i] - self.eye[i]) * t > self.lo[i] + 1.0
                && self.eye[i] + (hi[i] - self.eye[i]) * t < self.hi[i] - 1.0
        })
    }
}

#[test]
fn oblique_view_hides_portals_behind_side_divider() {
    let eye = [3117.61, 191.99, 48.25];
    let front = Rectangle::new(eye, 1, [3080., 0., 0.], [3256., 0., 208.], 4.);
    let divider = |near| Rectangle::new(eye, 0, [5544., 128., 0.], [5544., 256., 208.], near);
    let masks = WallOccluders([Some(divider(4.)), Some(front)]);
    let lo = [6096., 208., 32.];
    let hi = [6224., 208., 160.];
    assert!(!front.hides(lo, hi));
    assert!(masks.hides(lo, hi));
    assert!(!masks.hides([6096., 64., 32.], hi));
    assert!(!divider(0.1).hides(lo, hi));
}

#[test]
fn wall_occlusion_requires_full_coverage() {
    let wall = Rectangle::new(
        [-5208.02, 239.98, 48.09],
        0,
        [-5192.0, 128.0, 0.0],
        [-5192.0, 256.0, 208.0],
        0.1,
    );
    let pos = |i: usize| {
        [
            -5192.0,
            if i < 2 { 128.0 } else { 256.0 },
            if i == 0 || i == 3 { 208.0 } else { 0.0 },
        ]
    };
    assert!(wall.filled(&[3, 0, 2, 2, 0, 1], 0, pos));
    assert!(!wall.filled(&[3, 0, 2, 2, 0, 1], 1, pos));
    assert!(!wall.filled(&[3, 0, 2, 3, 0, 1], 2, pos));
    assert!(wall.hides([0.0; 3], [256.0; 3]));
    assert!(!wall.hides([-5192.0, 200.0, 20.0], [-5100.0, 240.0, 50.0]));
    assert!(!wall.hides([-5180.0, 0.0, 0.0], [-5100.0, 250.0, 50.0]));
    assert!(!wall.hides([-5300.0, 200.0, 0.0], [-5250.0, 230.0, 50.0]));
}

#[test]
fn split_wall_keeps_aisle_and_nearby_water_visible() {
    let wall = Rectangle::new(
        [20862.94, 239.52, 48.07],
        0,
        [20696.0, 128.0, 0.0],
        [20696.0, 256.0, 208.0],
        0.1,
    );
    let pos = |i: usize| {
        let [y, z] = [
            [256., 208.],
            [256., 0.],
            [128., 0.],
            [128., 48.],
            [128., 208.],
        ][i];
        [20696., y, z]
    };
    let tris = [4, 0, 3, 3, 0, 1, 3, 1, 2];
    assert!(wall.filled(&tris, 0, pos));
    assert!(!wall.filled(&tris, 1, pos));
    assert!(!wall.filled(&tris, 0, |i| if i == 3 {
        [20696., 140., 48.]
    } else {
        pos(i)
    }));
    assert!(wall.hides([18000., 0., 0.], [18200., 256., 208.]));
    assert!(!wall.hides([20600., 0., 0.], [20680., 128., 60.]));
    assert!(!wall.hides([20696., 128., 0.], [20864., 256., 48.]));
    assert!(!wall.hides([20690., 200., 40.], [20694., 240., 50.]));
}
