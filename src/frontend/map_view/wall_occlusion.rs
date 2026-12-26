//! Conservative main-view occlusion by one nearby, axis-aligned opaque wall.
use super::{LoadedSurface, SurfaceBlend, aabb_outside_frustum};

#[derive(Clone, Copy)]
pub(crate) struct Wall {
    eye: [f32; 3],
    axis: usize,
    distance: f32,
    lo: [f32; 3],
    hi: [f32; 3],
}

impl Wall {
    pub(crate) fn find(
        surfaces: &[LoadedSurface],
        eye: [f32; 3],
        forward: [f32; 3],
        near_radius: f32,
        planes: &[[f32; 4]; 4],
    ) -> Option<Self> {
        let axis = usize::from(forward[1].abs() > forward[0].abs());
        let side = 1 - axis;
        let mut closest = 128.0;
        let mut result = None;
        for s in surfaces {
            let lo = s.bounds_min;
            let hi = s.bounds_max;
            let distance = lo[axis] - eye[axis];
            // Keep the entire near rectangle on the camera side of the wall.
            if lo[axis] != hi[axis]
                || distance * forward[axis] <= 0.0
                || distance.abs() <= near_radius + 1.0
                || distance.abs() >= closest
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
                || s.indices.len() != 6
                || s.vertices.len() != 4
                || aabb_outside_frustum(planes, lo, hi)
            {
                continue;
            }
            let wall = Self {
                eye,
                axis,
                distance,
                lo,
                hi,
            };
            if wall.filled(s.indices.as_slice(), s.cull_mode, |i| {
                s.vertices[i].position
            }) {
                result = Some(wall);
                closest = distance.abs();
            }
        }
        result
    }

    // Both triangles must survive face culling and share a diagonal, not an
    // outer edge. Bounds alone would also accept holes and triangular trims.
    fn filled(self, indices: &[u32], cull: u8, position: impl Fn(usize) -> [f32; 3]) -> bool {
        let side = 1 - self.axis;
        let mut shared = 0b1111u8;
        for tri in indices.chunks_exact(3) {
            let mut corners = 0u8;
            let mut p = [[0.0; 3]; 3];
            for (v, &idx) in p.iter_mut().zip(tri) {
                if idx >= 4 {
                    return false;
                }
                *v = position(idx as usize);
                if v[self.axis] != self.lo[self.axis]
                    || [side, 2]
                        .into_iter()
                        .any(|i| v[i] != self.lo[i] && v[i] != self.hi[i])
                {
                    return false;
                }
                let bit = u8::from(v[side] == self.hi[side]) + 2 * u8::from(v[2] == self.hi[2]);
                corners |= 1 << bit;
            }
            if corners.count_ones() != 3 {
                return false;
            }
            shared &= corners;
            let [a, b, c] = p;
            let area = (b[side] - a[side]) * (c[2] - a[2]) - (c[side] - a[side]) * (b[2] - a[2]);
            let front = (area * self.distance < 0.0) ^ (self.axis == 1);
            if (cull == 0 && front) || (cull == 1 && !front) {
                return false;
            }
        }
        matches!(shared, 0b1001 | 0b0110)
    }

    pub(crate) fn hides(self, lo: [f32; 3], hi: [f32; 3]) -> bool {
        let a = self.axis;
        let nearest = if self.distance > 0.0 { lo[a] } else { hi[a] };
        let depth = nearest - self.eye[a];
        if depth.signum() != self.distance.signum() || depth.abs() <= self.distance.abs() + 1.0 {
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
fn wall_occlusion_requires_full_coverage() {
    let wall = Wall {
        eye: [-5208.02, 239.98, 48.09],
        axis: 0,
        distance: 16.02,
        lo: [-5192.0, 128.0, 0.0],
        hi: [-5192.0, 256.0, 208.0],
    };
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
