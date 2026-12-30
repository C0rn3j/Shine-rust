//! Camera basis, frustum culling, clip planes, projection, and lighting math helpers.

use super::super::*;

pub(super) fn billboard_corner(origin: [f32; 3], right: [f32; 3], up: [f32; 3], u: f32, v: f32) -> [f32; 3] {
    // RendOGL 0x20046e18..0x20047028 keeps origin.x ± right.x on the
    // x87 stack, but stores Y and Z as floats before adding the up offset.
    std::array::from_fn(|i| {
        let r = right[i] * (1.0 - 2.0 * u);
        let t = up[i] * (1.0 - 2.0 * v);
        if i == 0 {
            (f64::from(origin[i]) + f64::from(r) + f64::from(t)) as f32
        } else {
            origin[i] + r + t
        }
    })
}

#[test]
fn billboard_corner_preserves_only_x_between_additions() {
    // At 2^24, adding one rounds back to the original f32 value.
    let origin = [16_777_216.0; 3];
    assert_eq!(billboard_corner(origin, [1.0; 3], [1.0; 3], 0.0, 1.0),
        [16_777_216.0, 16_777_215.0, 16_777_215.0]);
}


pub(in crate::frontend::map_view) fn bone_visible(planes: &[[f32; 4]; 4], m: &[f32; 16], [lo, hi]: &[[f32; 3]; 2]) -> bool {
    planes.iter().all(|plane| {
        (0..8).any(|k| {
            let v: [f32; 3] = std::array::from_fn(|i| if k & (1 << i) == 0 { lo[i] } else { hi[i] });
            (0..3).map(|i| {
                plane[i] * (m[12 + i] + v[0] * m[i] + v[1] * m[4 + i] + v[2] * m[8 + i])
            }).sum::<f32>() >= plane[3]
        })
    })
}

pub(super) fn overlay_uv(overlay: SurfaceOverlay, pos: [f32; 3], normal: [f32; 3], eye: [f32; 3], time: f32) -> Option<[f32; 2]> {
    let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(pos, normal, eye, overlay.scale)?;
    if overlay.turbulence {
        return crate::renderer::formats::slv_geometry::lighting_n04_turbulence(uv, pos, time);
    }
    Some(uv)
}

pub(in crate::frontend::map_view) fn frustum_planes_world(
    cam_pos: [f32; 3],
    yaw_deg: f32,
    pitch_deg: f32,
    roll_deg: f32,
    fov: crate::renderer::projection::ViewFov,
) -> [[f32; 4]; 4] {
    let (rr_sin, rr_cos) = roll_deg.to_radians().sin_cos();
    let (forward, right0, up0) = camera_axes(yaw_deg, pitch_deg);
    // Match glRotatef(roll_deg, 0, 0, 1) applied after pitch and yaw.
    let right = [
        right0[0] * rr_cos - up0[0] * rr_sin,
        right0[1] * rr_cos - up0[1] * rr_sin,
        right0[2] * rr_cos - up0[2] * rr_sin,
    ];
    let up = [
        right0[0] * rr_sin + up0[0] * rr_cos,
        right0[1] * rr_sin + up0[1] * rr_cos,
        right0[2] * rr_sin + up0[2] * rr_cos,
    ];
    let tan_h = (fov.x.clamp(0.01, 179.0) * 0.5).to_radians().tan();
    let tan_v = (fov.y.clamp(0.01, 179.0) * 0.5).to_radians().tan();
    let make_plane = |n: [f32; 3]| -> [f32; 4] {
        let len = len3(n).max(1e-6);
        let u = [n[0] / len, n[1] / len, n[2] / len];
        [u[0], u[1], u[2], dot3(u, cam_pos)]
    };
    [
        make_plane([forward[0] * tan_h + right[0], forward[1] * tan_h + right[1], forward[2] * tan_h + right[2]]),
        make_plane([forward[0] * tan_h - right[0], forward[1] * tan_h - right[1], forward[2] * tan_h - right[2]]),
        make_plane([forward[0] * tan_v + up[0], forward[1] * tan_v + up[1], forward[2] * tan_v + up[2]]),
        make_plane([forward[0] * tan_v - up[0], forward[1] * tan_v - up[1], forward[2] * tan_v - up[2]]),
    ]
}

pub(in crate::frontend::map_view) fn aabb_outside_frustum(planes: &[[f32; 4]; 4], bmin: [f32; 3], bmax: [f32; 3]) -> bool {
    for p in planes {
        let px = if p[0] >= 0.0 { bmax[0] } else { bmin[0] };
        let py = if p[1] >= 0.0 { bmax[1] } else { bmin[1] };
        let pz = if p[2] >= 0.0 { bmax[2] } else { bmin[2] };
        if p[0] * px + p[1] * py + p[2] * pz < p[3] {
            return true;
        }
    }
    false
}

// Use axial depth, not radial distance: the far corners are farther than z_far.
// Allow for cancellation in the float projection's z/w comparison. For extreme
// far/near ratios where the far clip can round to infinity, keep everything.
pub(super) fn far_clip_limit(near: f64, far: f64) -> f64 {
    let error = 8.0 * f64::from(f32::EPSILON) * far / near;
    if error < 1.0 { far / (1.0 - error) } else { f64::INFINITY }
}

pub(super) fn far_clip_plane(eye: [f32; 3], forward: [f32; 3], limit: f64) -> [f64; 4] {
    let [x, y, z] = forward.map(f64::from);
    [-x, -y, -z, limit + f64::from(dot3(eye, forward))]
}

#[test]
fn far_clip_keeps_corners_and_straddling_boxes() {
    let plane = far_clip_plane([-15016.0, 240.0, 48.0], [1.0, 0.0, 0.0], far_clip_limit(1.0, 8192.0));
    let outside = |x| aabb_behind_clip_plane(plane, [x, 6000.0, 48.0], [x + 256.0, 6100.0, 64.0]);
    assert!(!outside(-7000.0));
    assert!(!outside(-6824.0));
    assert!(outside(-6500.0));
}

/// Returns `true` when the entire AABB lies strictly on the negative side of `clip_eq` (`n·p + d < 0`).
pub(in crate::frontend::map_view) fn aabb_behind_clip_plane(clip_eq: [f64; 4], bmin: [f32; 3], bmax: [f32; 3]) -> bool {
    let nx = clip_eq[0] as f32;
    let ny = clip_eq[1] as f32;
    let nz = clip_eq[2] as f32;
    let d = clip_eq[3] as f32;
    let px = if nx >= 0.0 { bmax[0] } else { bmin[0] };
    let py = if ny >= 0.0 { bmax[1] } else { bmin[1] };
    let pz = if nz >= 0.0 { bmax[2] } else { bmin[2] };
    nx * px + ny * py + nz * pz + d < -0.5
}

/// Reflect the 4 world-space frustum planes across a mirror plane with unit normal `n` and
/// reflected camera origin `refl_cam`.
pub(in crate::frontend::map_view) fn reflect_frustum_planes(
    planes: &[[f32; 4]; 4],
    n: [f32; 3],
    refl_cam: [f32; 3],
) -> [[f32; 4]; 4] {
    planes.map(|p| {
        let dot = dot3([p[0], p[1], p[2]], n);
        let rx = p[0] - 2.0 * dot * n[0];
        let ry = p[1] - 2.0 * dot * n[1];
        let rz = p[2] - 2.0 * dot * n[2];
        let rw = dot3([rx, ry, rz], refl_cam);
        [rx, ry, rz, rw]
    })
}

/// Matches `RendOGL.dll` `ComputeSphereMapEntityAxisTexcoords` (`0x20043de0`) for a yaw-only
/// `CCObject::aRender_axis` populated by `QueueClientFrameMediaObject` (`0x1000f210`):
///   forward = ( cos(yaw), sin(yaw), 0)
///   left    = (-sin(yaw), cos(yaw), 0)   (`-right` from `AnglesToDirectionVectors` `0x20002850`)
///   up      = ( 0,        0,        1)
pub(in crate::frontend::map_view) fn sphere_map_entity_axis_uv(normal: [f32; 3], yaw_deg: f32) -> [f32; 2] {
    let rad = yaw_deg.to_radians();
    let (s, c) = rad.sin_cos();
    let u = (normal[0] * c - normal[1] * s + 1.0) * 0.5;
    let v = (normal[0] * s + normal[1] * c + 1.0) * 0.5;
    [u, v]
}

// A rigid weapon pickup is drawn in Joint1 coordinates. Baking the axis
// permutation into its vertices loses the SMD bind rotation's small residual

pub(super) fn packed_light(value: f32) -> f32 {
    (value.clamp(0.0, 1.0) * 255.0).round_ties_even() * (1.0 / 255.0)
}

/// `ComputeDirectionalVertexColor` (`0x20042c70`, `0x20042d0d..0x20042d20`):
/// `(l.z * n.z + l.y * n.y) + l.x * n.x` kept on the x87 stack.
pub(super) fn normal_light_dot(n: [f32; 3], l: [f32; 3]) -> f64 {
    (f64::from(l[2]) * f64::from(n[2]) + f64::from(l[1]) * f64::from(n[1]))
        + f64::from(l[0]) * f64::from(n[0])
}

/// `ComputeDirectionalVertexColor` (`0x20042c70`): evaluate `dot * dir + amb` in x87 `f64`
/// `0..255` space, round ties-to-even, clamp to `0..255`, then expand via `* (1.0 / 255.0)`.
pub(super) fn packed_light_255(amb: f32, dir: f32, dot: f64) -> f32 {
    let value = if dot >= 0.0 {
        dot * f64::from(dir) + f64::from(amb)
    } else {
        f64::from(amb)
    };
    value.round_ties_even().clamp(0.0, 255.0) as f32 * (1.0 / 255.0)
}

// 20047770 stores the world light projected onto each object basis (x87 f64 dot before f32 store).
pub(super) fn bone_light(m: &[f32; 16], light: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| {
        let base = axis * 4;
        ((f64::from(light[0]) * f64::from(m[base])
            + f64::from(light[1]) * f64::from(m[base + 1]))
            + f64::from(light[2]) * f64::from(m[base + 2])) as f32
    })
}

#[cfg(test)]
mod lighting_tests {
    use super::{bone_light, normal_light_dot, packed_light_255};

    #[test]
    fn packed_light_255_uses_ties_to_even_clamp_and_non_negative_dot() {
        assert_eq!(packed_light_255(83.5, 0.0, 1.0), 84.0 * (1.0 / 255.0));
        assert_eq!(packed_light_255(84.5, 0.0, 1.0), 84.0 * (1.0 / 255.0));
        assert_eq!(packed_light_255(250.0, 20.0, 1.0), 1.0);
        assert_eq!(packed_light_255(-4.0, 0.0, 1.0), 0.0);
        assert_eq!(packed_light_255(83.621124, 255.0, -0.25), 84.0 * (1.0 / 255.0));
        assert_eq!(packed_light_255(83.621124, 255.0, 0.5), 211.0 * (1.0 / 255.0));
        // Inputs are f32, so 0.6_f32 and 0.8_f32 carry f32 rounding (~4.77e-8 in the sum of squares).
        let d = normal_light_dot([0.0, 0.6, 0.8], [0.0, 0.6, 0.8]);
        let expected =
            f64::from(0.8_f32) * f64::from(0.8_f32) + f64::from(0.6_f32) * f64::from(0.6_f32);
        assert_eq!(d, expected);
        assert!((d - 1.0).abs() < 1e-6);
        // Exact dyadic f32 inputs give an exact f64 result, and f64 preserves terms f32 would drop.
        assert_eq!(normal_light_dot([0.5, 0.5, 0.5], [0.5, 0.5, 0.5]), 0.75);
        assert!(normal_light_dot([1.0, 1e-4, 0.0], [1.0, 1e-4, 0.0]) > 1.0);
    }

    #[test]
    fn bone_light_projects_world_direction_onto_basis_columns() {
        // 90-degree yaw rotation: X->Y, Y->-X, Z->Z
        let m = [
            0.0, 1.0, 0.0, 0.0,
            -1.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            10.0, 20.0, 30.0, 1.0,
        ];
        assert_eq!(bone_light(&m, [0.4, -0.3, 0.8]), [-0.3, -0.4, 0.8]);
    }
}

/// Draw in bone coordinates, rounding translations in world space before
/// switching to the reflected camera. Each rigid face belongs to one bone.

impl LoadedMap {
    pub(super) fn liquid_color_at(&self, eye: [f32; 3]) -> Option<[f32; 3]> {
        let bsp = &self.collision;
        let leaf = bsp.leaves.get(bsp.find_point_leaf(eye, self.first_node).ok()?)?;
        let first = usize::try_from(leaf.source_28).ok()?;
        let count = usize::try_from(leaf.source_2a).ok()?;
        for &idx in bsp.leaf_brushes.get(first..first.checked_add(count)?)? {
            let &[start, n, contents] = bsp.brushes.get(idx as usize)?;
            if contents as u32 & CONTENTS_LIQUID_MASK == 0 { continue; }
            let start = usize::try_from(start).ok()?;
            let sides = bsp.brush_sides.get(start..start.checked_add(n as u8 as usize)?)?;
            let mut height = 500.0;
            let mut top = None;
            for side in sides {
                let plane = bsp.planes.get(side.plane)?;
                let [x, y, z] = plane.normal;
                let gap = plane.distance - (eye[0]*x + eye[1]*y + eye[2]*z);
                if gap < 0.0 { top = None; break; }
                if z > 0.0 && gap < height * z {
                    height = gap / z;
                    top = self.liquid_colors.get(&(side.texture_info as usize)).copied();
                }
            }
            if top.is_some() { return top; }
        }
        None
    }


    pub fn calculate_third_person_camera(
        &self,
        eye_pos: [f32; 3],
        yaw_deg: f32,
        pitch_deg: f32,
        range: f32,
        angle_deg: f32,
    ) -> ([f32; 3], f32, f32) {
        let clamped_pitch = pitch_deg.min(45.0);
        let (focus_fwd, _, _) = camera_axes(yaw_deg, clamped_pitch);
        let focus = [
            eye_pos[0] + focus_fwd[0] * 512.0,
            eye_pos[1] + focus_fwd[1] * 512.0,
            eye_pos[2] + focus_fwd[2] * 512.0,
        ];
        let (half_fwd, half_right, _) = camera_axes(yaw_deg, pitch_deg * 0.5);
        let (sa, ca) = angle_deg.to_radians().sin_cos();
        let raw_cam = [
            eye_pos[0] - half_fwd[0] * (range * ca) - half_right[0] * (range * sa),
            eye_pos[1] - half_fwd[1] * (range * ca) - half_right[1] * (range * sa),
            eye_pos[2] + 8.0 - half_fwd[2] * (range * ca) - half_right[2] * (range * sa),
        ];
        let cam = match self.trace_world_box(eye_pos, raw_cam, [-4.0; 3], [4.0; 3]) {
            Ok(tr) if tr.fraction < 1.0 => {
                let hit = [
                    eye_pos[0] + (raw_cam[0] - eye_pos[0]) * tr.fraction,
                    eye_pos[1] + (raw_cam[1] - eye_pos[1]) * tr.fraction,
                    eye_pos[2] + (raw_cam[2] - eye_pos[2]) * tr.fraction,
                ];
                let lifted = [hit[0], hit[1], hit[2] + (1.0 - tr.fraction) * 32.0];
                match self.trace_world_box(eye_pos, lifted, [-4.0; 3], [4.0; 3]) {
                    Ok(tr2) => [
                        eye_pos[0] + (lifted[0] - eye_pos[0]) * tr2.fraction,
                        eye_pos[1] + (lifted[1] - eye_pos[1]) * tr2.fraction,
                        eye_pos[2] + (lifted[2] - eye_pos[2]) * tr2.fraction,
                    ],
                    Err(_) => hit,
                }
            }
            _ => raw_cam,
        };
        let horiz = (focus[0] - cam[0]).hypot(focus[1] - cam[1]).max(1.0);
        let out_pitch = -(focus[2] - cam[2]).atan2(horiz).to_degrees().clamp(-89.0, 89.0);
        (cam, yaw_deg - angle_deg, out_pitch)
    }
}
