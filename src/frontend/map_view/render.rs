use std::collections::HashMap;
use std::os::raw::c_int;

use crate::renderer::formats::lightmap::{self, SIDE as LIGHTMAP_SIDE};
use crate::renderer::formats::resource::vert_decay_alpha;

use super::gl::*;
use super::types::*;
use super::*;
use super::loader::*;
use super::render_portals::PortalRenderCtx;
use super::render_surfaces::*;

#[path = "wall_occlusion.rs"]
mod wall_occlusion;
#[path = "water_order.rs"]
mod water_order;
pub(super) use wall_occlusion::WallOccluders;

fn billboard_corner(origin: [f32; 3], right: [f32; 3], up: [f32; 3], u: f32, v: f32) -> [f32; 3] {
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

#[cfg(test)]
pub(super) fn clamp_shadow_light_dir(ldir: [f32; 3]) -> [f32; 3] {
    let mut d = if ldir.iter().all(|v| v.is_finite()) { ldir } else { [0.0, 0.0, 1.0] };
    // Keep shadow projection angled downward so silhouettes land near the actor
    // instead of blasting sideways across rooms or upward onto ceilings.
    d[2] = d[2].max(0.55);
    normalize3_or(d, [0.0, 0.0, 1.0])
}

pub(super) fn bone_visible(planes: &[[f32; 4]; 4], m: &[f32; 16], [lo, hi]: &[[f32; 3]; 2]) -> bool {
    planes.iter().all(|plane| {
        (0..8).any(|k| {
            let v: [f32; 3] = std::array::from_fn(|i| if k & (1 << i) == 0 { lo[i] } else { hi[i] });
            (0..3).map(|i| {
                plane[i] * (m[12 + i] + v[0] * m[i] + v[1] * m[4 + i] + v[2] * m[8 + i])
            }).sum::<f32>() >= plane[3]
        })
    })
}

// RendOGL submits each rigid batch's silhouette before the batch writes depth.
// Shared positions at a UV seam have distinct indices in the render buffer.
fn batch_silhouette(
    vertices: &[[f32; 3]],
    faces: impl Iterator<Item = ([u16; 3], [u16; 3])>,
    light: [f32; 3],
) -> Vec<(u16, u16)> {
    let mut edges = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (v, uv) in faces {
        let [a, b, c] = v.map(|i| vertices[i as usize]);
        let ab = std::array::from_fn(|i| b[i] - a[i]);
        let ac = std::array::from_fn(|i| c[i] - a[i]);
        if dot3(cross3(ab, ac), light) <= 0. { continue; }
        for i in 0..3 {
            let j = (i + 1) % 3;
            let edge = ((v[i], uv[i]), (v[j], uv[j]));
            seen.insert(edge);
            edges.push(edge);
        }
    }
    edges.into_iter().filter(|&(a, b)| !seen.contains(&(b, a)))
        .map(|((i, _), (j, _))| (i, j)).collect()
}

#[test]
fn stencil_batch_keeps_split_uv_edges() {
    let vertices = [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]];
    let edges = |uv, z| batch_silhouette(&vertices,
        [([0, 1, 2], [0, 1, 2]), ([0, 2, 3], uv)].into_iter(), [0., 0., z]);
    assert_eq!(edges([0, 2, 3], 1.), [(0, 1), (1, 2), (2, 3), (3, 0)]);
    assert_eq!(edges([4, 2, 3], 1.).len(), 6);
    assert!(edges([0, 2, 3], -1.).is_empty());
}

unsafe fn stencil_batch(
    vertices: &[[f32; 3]],
    faces: impl Iterator<Item = ([u16; 3], [u16; 3])>,
    light: [f32; 3],
) {
    let edges = batch_silhouette(vertices, faces, light);
    if edges.is_empty() { return; }
    unsafe {
        glColorMask(0, 0, 0, 0);
        glDepthMask(0);
        glEnable(GL_STENCIL_TEST);
        glStencilMask(0xff);
        glStencilFunc(GL_ALWAYS, 1, 0xff);
        glEnable(GL_CULL_FACE);
        for (face, op) in [(GL_BACK, GL_INCR), (GL_FRONT, GL_DECR)] {
            glCullFace(face);
            glStencilOp(GL_KEEP, GL_KEEP, op);
            glBegin(GL_TRIANGLES);
            for &(i, j) in &edges {
                let a = vertices[i as usize];
                let b = vertices[j as usize];
                let extrude = |v: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| v[k] - light[k] * 512.) };
                for [x, y, z] in [a, extrude(a), b, b, extrude(a), extrude(b)] {
                    glVertex3f(x, y, z);
                }
            }
            glEnd();
        }
        glDisable(GL_CULL_FACE);
        // RendOGL 20076636 leaves GL_DECR active for the following mesh.
        glColorMask(1, 1, 1, 1);
        glDepthMask(1);
    }
}

pub(super) type StencilShadowVolume = (
    [f32; 3],
    f32,
    [f32; 3],
    f32,
    f32,
    Vec<([f32; 3], [f32; 3])>,
    Vec<([f32; 3], [f32; 3], [f32; 3])>,
);

pub(super) unsafe fn draw_stencil_shadow_volume_geometry(volumes: &[StencilShadowVolume]) {
    unsafe {
        for (feet, yaw, ldir, extrude_len, cap_bias, edges, front_caps) in volumes {
            // Bias the closed prism slightly away from the light so lit front
            // triangles do not self-shadow while keeping the volume watertight.
            let bx = -ldir[0] * *cap_bias;
            let by = -ldir[1] * *cap_bias;
            let bz = -ldir[2] * *cap_bias;
            let ex = -ldir[0] * *extrude_len;
            let ey = -ldir[1] * *extrude_len;
            let ez = -ldir[2] * *extrude_len;
            glPushMatrix();
            glTranslatef(feet[0], feet[1], feet[2]);
            glRotatef(*yaw, 0.0, 0.0, 1.0);
            glBegin(GL_QUADS);
            for (a, b) in edges {
                // Outward CCW winding matching RendOGL DrawStencilShadowSilhouetteQuads
                // (0x200760e0): GL_TRIANGLE_STRIP(a, a+e, b, b+e) -> normal e x (b-a).
                let a0 = [a[0] + bx, a[1] + by, a[2] + bz];
                let b0 = [b[0] + bx, b[1] + by, b[2] + bz];
                glVertex3f(a0[0], a0[1], a0[2]);
                glVertex3f(a0[0] + ex, a0[1] + ey, a0[2] + ez);
                glVertex3f(b0[0] + ex, b0[1] + ey, b0[2] + ez);
                glVertex3f(b0[0], b0[1], b0[2]);
            }
            glEnd();
            glBegin(GL_TRIANGLES);
            for (a, b, c) in front_caps {
                // Front cap (outward normal toward +ldir).
                glVertex3f(a[0] + bx, a[1] + by, a[2] + bz);
                glVertex3f(b[0] + bx, b[1] + by, b[2] + bz);
                glVertex3f(c[0] + bx, c[1] + by, c[2] + bz);
                // Back cap (reversed winding, outward normal toward -ldir).
                glVertex3f(a[0] + bx + ex, a[1] + by + ey, a[2] + bz + ez);
                glVertex3f(c[0] + bx + ex, c[1] + by + ey, c[2] + bz + ez);
                glVertex3f(b[0] + bx + ex, b[1] + by + ey, b[2] + bz + ez);
            }
            glEnd();
            glPopMatrix();
        }
    }
}

pub(super) fn collect_stencil_shadow_volume_with_eps(
    vertices: &[[f32; 3]],
    faces: &[([u16; 3], [u16; 3])],
    local_ldir: [f32; 3],
    weld_eps: f32,
) -> (Vec<([f32; 3], [f32; 3])>, Vec<([f32; 3], [f32; 3], [f32; 3])>) {
    // Weld coincident vertices across SMD bone/UV seams so adjacent triangles
    // cancel algebraically, leaving a watertight boundary for every front-facing
    // triangle set (even on open or non-manifold SMD sub-shells).
    let mut welded_ids: HashMap<[i32; 3], u32> = HashMap::with_capacity(vertices.len());
    let mut vmap: Vec<u32> = Vec::with_capacity(vertices.len());
    for p in vertices {
        let key = [
            (p[0] / weld_eps).round() as i32,
            (p[1] / weld_eps).round() as i32,
            (p[2] / weld_eps).round() as i32,
        ];
        let next_id = welded_ids.len() as u32;
        vmap.push(*welded_ids.entry(key).or_insert(next_id));
    }

    // Signed edge multiplicity on canonical (min, max) welded pairs ensures
    // strict simplicial boundary closure (d^2 = 0) when paired with front/back caps.
    let mut edge_balance: HashMap<(u32, u32), i32> = HashMap::with_capacity(faces.len() * 2);
    let mut ordered_front_edges: Vec<(u32, u32, u16, u16)> = Vec::with_capacity(faces.len() * 2);
    let mut front_caps: Vec<([f32; 3], [f32; 3], [f32; 3])> = Vec::with_capacity(faces.len() / 2);
    for (verts, _) in faces {
        let wa = vmap[verts[0] as usize];
        let wb = vmap[verts[1] as usize];
        let wc = vmap[verts[2] as usize];
        if wa == wb || wb == wc || wc == wa {
            continue;
        }
        let p0 = vertices[verts[0] as usize];
        let p1 = vertices[verts[1] as usize];
        let p2 = vertices[verts[2] as usize];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let nx = e1[1] * e2[2] - e1[2] * e2[1];
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        let nz = e1[0] * e2[1] - e1[1] * e2[0];
        if nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2] > 0.0 {
            front_caps.push((p0, p1, p2));
            let tri_edges = [
                (wa, wb, verts[0], verts[1]),
                (wb, wc, verts[1], verts[2]),
                (wc, wa, verts[2], verts[0]),
            ];
            for (u, v, a, b) in tri_edges {
                let key = if u < v { (u, v) } else { (v, u) };
                *edge_balance.entry(key).or_insert(0) += if u < v { 1 } else { -1 };
                ordered_front_edges.push((u, v, a, b));
            }
        }
    }
    let mut edges = Vec::new();
    for (u, v, a, b) in ordered_front_edges {
        let key = if u < v { (u, v) } else { (v, u) };
        let Some(bal) = edge_balance.get_mut(&key) else { continue; };
        let step = if u < v { 1 } else { -1 };
        if (*bal > 0 && step > 0) || (*bal < 0 && step < 0) {
            *bal -= step;
            edges.push((vertices[a as usize], vertices[b as usize]));
        }
    }
    (edges, front_caps)
}

#[cfg(test)]
pub(super) fn collect_stencil_shadow_volume(
    vertices: &[[f32; 3]],
    faces: &[([u16; 3], [u16; 3])],
    local_ldir: [f32; 3],
) -> (Vec<([f32; 3], [f32; 3])>, Vec<([f32; 3], [f32; 3], [f32; 3])>) {
    collect_stencil_shadow_volume_with_eps(vertices, faces, local_ldir, 0.5)
}

#[cfg(test)]
pub(super) fn collect_stencil_silhouette_edges(
    vertices: &[[f32; 3]],
    faces: &[([u16; 3], [u16; 3])],
    local_ldir: [f32; 3],
) -> Vec<([f32; 3], [f32; 3])> {
    collect_stencil_shadow_volume(vertices, faces, local_ldir).0
}

fn overlay_uv(overlay: SurfaceOverlay, pos: [f32; 3], normal: [f32; 3], eye: [f32; 3], time: f32) -> Option<[f32; 2]> {
    let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(pos, normal, eye, overlay.scale)?;
    if overlay.turbulence {
        return crate::renderer::formats::slv_geometry::lighting_n04_turbulence(uv, pos, time);
    }
    Some(uv)
}

pub(super) fn frustum_planes_world(
    cam_pos: [f32; 3],
    yaw_deg: f32,
    pitch_deg: f32,
    roll_deg: f32,
    fov_deg: f32,
    aspect: f32,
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
    let tan_v = (fov_deg * 0.5).to_radians().tan();
    let tan_h = tan_v * aspect.max(0.1);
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

pub(super) fn aabb_outside_frustum(planes: &[[f32; 4]; 4], bmin: [f32; 3], bmax: [f32; 3]) -> bool {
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
fn far_clip_limit(near: f64, far: f64) -> f64 {
    let error = 8.0 * f64::from(f32::EPSILON) * far / near;
    if error < 1.0 { far / (1.0 - error) } else { f64::INFINITY }
}

fn far_clip_plane(eye: [f32; 3], forward: [f32; 3], limit: f64) -> [f64; 4] {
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
pub(super) fn aabb_behind_clip_plane(clip_eq: [f64; 4], bmin: [f32; 3], bmax: [f32; 3]) -> bool {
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
pub(super) fn reflect_frustum_planes(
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
pub(super) fn sphere_map_entity_axis_uv(normal: [f32; 3], yaw_deg: f32) -> [f32; 2] {
    let rad = yaw_deg.to_radians();
    let (s, c) = rad.sin_cos();
    let u = (normal[0] * c - normal[1] * s + 1.0) * 0.5;
    let v = (normal[0] * s + normal[1] * c + 1.0) * 0.5;
    [u, v]
}

// A rigid weapon pickup is drawn in Joint1 coordinates. Baking the axis
// permutation into its vertices loses the SMD bind rotation's small residual
// cosine and changes texture interpolation as the pickup spins.
fn pickup_weapon_pose(
    mesh: &crate::renderer::formats::smd::SmdModelData,
    origin: [f32; 3],
    spin: f32,
) -> Option<(&[[f32; 3]], [f32; 16])> {
    use crate::renderer::formats::skeleton::smd_pose::{mul, pose_matrices};
    let sk = mesh.skeleton.as_ref()?;
    let source = mesh.rigid_source_vertices.as_deref()?;
    let bones = sk.pose_bones.as_ref()?;
    if sk.vertex_ranges.first() != Some(&(0, source.len())) {
        return None;
    }
    // Joint1 can inherit a transform from a parent with no vertices.
    let bind = pose_matrices::<true>(bones, &vec![([0.; 3], [0.; 3]); bones.len()]).ok()?;
    let entity = weapon_entity_matrix(origin, [0., spin, 0.])?;
    Some((source, mul::<true>(&entity, bind.first()?)))
}

#[test]
fn pickup_shotgun_preserves_joint_rotation() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let bytes = std::fs::read(std::path::Path::new(&data).join("models/level/shotgun.smd")).unwrap();
    let mut mesh = crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&bytes).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    // Gameplay02/03 live23: original GL model-view columns, converted back to Z-up.
    let (_, m) = pickup_weapon_pose(&mesh, [0.; 3], 24.609375).unwrap();
    assert_eq!([m[4], m[5], m[8], m[9]], [-0.9091685, -0.41642842, -0.41642842, 0.9091685]);
}

pub(super) unsafe fn draw_smd_triangles(vertices: &[[f32; 3]], mesh: &crate::renderer::formats::smd::SmdModelData) { unsafe {
    glBegin(GL_TRIANGLES);
    for (verts, uvs) in &mesh.faces {
        for k in 0..3 {
            let [x, y, z] = vertices[verts[k] as usize];
            let uv = mesh.texcoords[uvs[k] as usize];
            glTexCoord2f(uv[0], uv[1]);
            glVertex3f(x, y, z);
        }
    }
    glEnd();
}}

pub(super) unsafe fn draw_smd_triangles_lit(
    vertices: &[[f32; 3]],
    normals: &[[f32; 3]],
    mesh: &crate::renderer::formats::smd::SmdModelData,
    amb: [f32; 3],
    dir_col: [f32; 3],
    local_ldir: [f32; 3],
    base_tint: [f32; 3],
    hw_lights: bool,
) { unsafe {
    draw_lit_mesh::<false>(vertices, normals, mesh, amb, dir_col, local_ldir, base_tint, hw_lights);
}}

pub(super) unsafe fn draw_lit_mesh<const PACKED: bool>(
    vertices: &[[f32; 3]], normals: &[[f32; 3]],
    mesh: &crate::renderer::formats::smd::SmdModelData,
    amb: [f32; 3], dir_col: [f32; 3], local_ldir: [f32; 3],
    base_tint: [f32; 3], hw_lights: bool,
) { unsafe {
    let use_smooth = normals.len() == vertices.len();
    glBegin(GL_TRIANGLES);
    for (verts, uvs) in &mesh.faces {
        let face_dot = if use_smooth {
            0.0
        } else {
            let p0 = vertices[verts[0] as usize];
            let p1 = vertices[verts[1] as usize];
            let p2 = vertices[verts[2] as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let nx = e1[1] * e2[2] - e1[2] * e2[1];
            let ny = e1[2] * e2[0] - e1[0] * e2[2];
            let nz = e1[0] * e2[1] - e1[1] * e2[0];
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            if len > 1e-6 {
                ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
            } else {
                0.0
            }
        };
        for k in 0..3 {
            let vi = verts[k] as usize;
            let raw_dot = if use_smooth {
                let n = normals[vi];
                (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
            } else {
                face_dot
            };
            let dot = if hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
            let lit = |i: usize| {
                let value = (amb[i] + dot * dir_col[i]) * base_tint[i];
                if PACKED { packed_light(value) } else { value.clamp(0., 1.) }
            };
            glColor4f(lit(0), lit(1), lit(2), 1.);
            let [x, y, z] = vertices[vi];
            let uv = mesh.texcoords[uvs[k] as usize];
            glTexCoord2f(uv[0], uv[1]);
            glVertex3f(x, y, z);
        }
    }
    glEnd();
}}

type PosedBotGeometry = (Vec<[f32; 3]>, Vec<[f32; 16]>);

fn pose_demo_player(ent: &DemoRenderEntity, model: &LoadedBotModel) -> Option<(PosedBotGeometry, Option<usize>)> {
    if let Some(death) = ent.death {
        let mut slot = bot_death_slot(&model.actions, death.elapsed.unwrap_or(0.0), death.variant)?;
        if death.elapsed.is_none() {
            slot.frame = slot.last as u16;
            slot.next_frame = slot.frame;
        }
        return Some((pose_bot_model(model, &[slot], &[])?, None));
    }
    Some((pose_bot_model_stateful(model, ent.animation.as_deref()?)?, model.weapon_bone))
}

pub(super) fn pose_bot_model(
    model: &LoadedBotModel,
    slots: &[crate::renderer::formats::sma::PoseSlot],
    rotations: &[(usize, [f32; 3])],
) -> Option<PosedBotGeometry> {
    let skeleton = model.model.mesh.skeleton.as_ref()?;
    let source = model.model.mesh.rigid_source_vertices.as_deref()?;
    let matrices = skeleton
        .layered_pose_matrices_with_rotations(&model.actions, slots, true, rotations)
        .ok()
        .or_else(|| {
            skeleton
                .layered_pose_matrices_with_rotations(&model.actions, &slots[..1], true, rotations)
                .ok()
        })?;
    let vertices = skeleton.skinned_vertices_from_matrices(source, &matrices).ok()?;
    Some((vertices, matrices))
}

// ComputeDirectionalVertexColor (20042c70) packs bytes before interpolation.
// GL multiplies by the rounded reciprocal; division can differ by one ULP.
fn packed_light(value: f32) -> f32 {
    (value.clamp(0.0, 1.0) * 255.0).round_ties_even() * (1.0 / 255.0)
}

// 20047770 stores the world light projected onto each object basis.
fn bone_light(m: &[f32; 16], light: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| (0..3).map(|i|
        f64::from(m[axis * 4 + i]) * f64::from(light[i])).sum::<f64>() as f32)
}

/// Draw in bone coordinates, rounding translations in world space before
/// switching to the reflected camera. Each rigid face belongs to one bone.
pub(super) unsafe fn draw_reflected_bones(
    mesh: &crate::renderer::formats::smd::SmdModelData,
    skin: &crate::renderer::formats::skeleton::Skeleton,
    matrices: &[[f32; 16]],
    entity: &[f32; 16],
    basis: [[f32; 3]; 3],
    eye: [f32; 3],
    (ambient, diffuse, direction): ([f32; 3], [f32; 3], [f32; 3]),
) -> Option<()> {
    let source = mesh.rigid_source_vertices.as_deref()?;
    let normals = mesh.rigid_source_normals.as_deref()?;
    if normals.len() != source.len() || matrices.len() != skin.vertex_ranges.len() { return None; }
    let vertices = skin.skin_vertices(source, matrices, true).ok()?;
    let mut owners = vec![usize::MAX; vertices.len()];
    for (i, &(first, count)) in skin.vertex_ranges.iter().enumerate() {
        owners.get_mut(first..first.checked_add(count)?)?.fill(i);
    }
    for (indices, _) in &mesh.faces {
        let [a, b, c] = indices.map(|i| owners[i as usize]);
        if a >= matrices.len() || a != b || a != c { return None; }
    }
    unsafe {
        glPushMatrix();
        let mut current = usize::MAX;
        let mut light = [0.; 3];
        for (indices, uvs) in &mesh.faces {
            let bone = owners[indices[0] as usize];
            if current != bone {
                if current != usize::MAX { glEnd(); }
                current = bone;
                let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(entity, &matrices[bone]);
                light = bone_light(&world, direction);
                glLoadIdentity();
                glMultMatrixf(weapon_world_to_eye(world, basis, eye).as_ptr());
                glBegin(GL_TRIANGLES);
            }
            for (&index, &uv) in indices.iter().zip(uvs) {
                let n = normals[index as usize];
                let dot = ((0..3).map(|j| f64::from(n[j]) * f64::from(light[j])).sum::<f64>() as f32).max(0.);
                let lit = |j: usize| packed_light(ambient[j] + diffuse[j] * dot);
                glColor4f(lit(0), lit(1), lit(2), 1.);
                let [u, v] = mesh.texcoords[uv as usize];
                glTexCoord2f(u, v);
                let [x, y, z] = vertices[index as usize];
                glVertex3f(x, y, z);
            }
        }
        if current != usize::MAX { glEnd(); }
        glPopMatrix();
    }
    Some(())
}

pub(super) fn pose_bot_model_stateful(
    model: &LoadedBotModel,
    anim: &PlayerAnimState,
) -> Option<PosedBotGeometry> {
    let skeleton = model.model.mesh.skeleton.as_ref()?;
    let source = model.model.mesh.rigid_source_vertices.as_deref()?;
    let rotations = anim.bone_rotations(&skeleton.bone_names);
    if let Some(slots) = anim.replay_slots.as_deref().filter(|s| !s.is_empty()) {
        return pose_bot_model(model, slots, &rotations);
    }
    let (legs_cur, legs_prev, upper_cur, upper_prev) = anim.pose_slots(&model.actions)?;
    let matrices = skeleton
        .crossfaded_pose_matrices(&model.actions, legs_cur, legs_prev, upper_cur, upper_prev, true, &rotations)
        .ok()
        .or_else(|| {
            skeleton
                .layered_pose_matrices_with_rotations(&model.actions, &[legs_cur], true, &rotations)
                .ok()
        })?;
    let vertices = skeleton.skinned_vertices_from_matrices(source, &matrices).ok()?;
    Some((vertices, matrices))
}

impl LoadedMap {
    // A trace beginning inside a brush has no entry face. Find the first
    // upward exit of the containing liquid instead, including sloped tops.
    fn liquid_color_at(&self, eye: [f32; 3]) -> Option<[f32; 3]> {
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

    #[cfg(test)]
    pub(crate) fn demo_player_pose(&self, number: u16) -> Option<(Vec<[f32; 3]>, bool)> {
        self.demo_entities.iter().find_map(|ent| {
            if ent.number != number { return None; }
            let DemoModel::Player(player) = self.demo_smd_models.get(&ent.model_name.to_ascii_lowercase())?.as_ref()? else {
                return None;
            };
            let ((vertices, matrices), bone) = pose_demo_player(ent, player)?;
            Some((vertices, bone.is_some_and(|i| i < matrices.len())))
        })
    }

    /// Build and enqueue a closed stencil shadow volume for an actor mesh when
    /// the camera is outside the extruded bounding box.
    #[allow(clippy::too_many_arguments)]
    fn push_actor_stencil_shadow_with_params(
        &self,
        out: &mut Vec<StencilShadowVolume>,
        feet: [f32; 3],
        yaw_deg: f32,
        weld_eps: f32,
        cap_bias: f32,
        vertices: &[[f32; 3]],
        faces: &[([u16; 3], [u16; 3])],
        dlights: &[([f32; 3], f32, [f32; 3])],
        cam_pos: [f32; 3],
        opts: &RenderOptions,
    ) {
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        // Match OG SampleWorldAndDynamicLightingAtPoint (0x20049420): sample at
        // entity origin (feet) with active dynamic lights, no Z clamp, and skip
        // only when the resulting direction vector is zero.
        let (_, _, raw_ldir) = if opts.model_lighting {
            self.sample_light_grid_and_dlights_scaled(
                feet,
                dlights,
                opts.ambient_light_scale,
                opts.direct_light_scale,
            )
        } else {
            ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
        };
        let len_sq = raw_ldir[0] * raw_ldir[0] + raw_ldir[1] * raw_ldir[1] + raw_ldir[2] * raw_ldir[2];
        if !len_sq.is_finite() || len_sq <= 1e-12 {
            return;
        }
        let inv_len = len_sq.sqrt().recip();
        let shadow_world_ldir = [raw_ldir[0] * inv_len, raw_ldir[1] * inv_len, raw_ldir[2] * inv_len];
        let shadow_local_ldir = [
            shadow_world_ldir[0] * cy + shadow_world_ldir[1] * sy,
            -shadow_world_ldir[0] * sy + shadow_world_ldir[1] * cy,
            shadow_world_ldir[2],
        ];
        // Match OG BuildAndRenderStencilShadowVolume (0x200762a0): fixed 512.0 extrusion
        // (`_DAT_2008f6a4` in Bin/RendOGL.dll).
        let extrude_len = 512.0f32;
        let check_len = 160.0f32;
        let ext_w = [
            -shadow_world_ldir[0] * check_len,
            -shadow_world_ldir[1] * check_len,
            -shadow_world_ldir[2] * check_len,
        ];
        let pad = 16.0;
        let vmin = [
            (feet[0] - 24.0).min(feet[0] - 24.0 + ext_w[0]) - pad,
            (feet[1] - 24.0).min(feet[1] - 24.0 + ext_w[1]) - pad,
            feet[2].min(feet[2] + ext_w[2]) - pad,
        ];
        let vmax = [
            (feet[0] + 24.0).max(feet[0] + 24.0 + ext_w[0]) + pad,
            (feet[1] + 24.0).max(feet[1] + 24.0 + ext_w[1]) + pad,
            (feet[2] + 72.0).max(feet[2] + 72.0 + ext_w[2]) + pad,
        ];
        let cam_in_volume = cam_pos[0] >= vmin[0] && cam_pos[0] <= vmax[0]
            && cam_pos[1] >= vmin[1] && cam_pos[1] <= vmax[1]
            && cam_pos[2] >= vmin[2] && cam_pos[2] <= vmax[2];
        if !cam_in_volume {
            let (edges, front_caps) =
                collect_stencil_shadow_volume_with_eps(vertices, faces, shadow_local_ldir, weld_eps);
            if !edges.is_empty() && !front_caps.is_empty() {
                out.push((feet, yaw_deg, shadow_local_ldir, extrude_len, cap_bias, edges, front_caps));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_actor_stencil_shadow(
        &self,
        out: &mut Vec<StencilShadowVolume>,
        feet: [f32; 3],
        yaw_deg: f32,
        vertices: &[[f32; 3]],
        faces: &[([u16; 3], [u16; 3])],
        dlights: &[([f32; 3], f32, [f32; 3])],
        cam_pos: [f32; 3],
        opts: &RenderOptions,
    ) {
        self.push_actor_stencil_shadow_with_params(
            out, feet, yaw_deg, 0.5, 0.5, vertices, faces, dlights, cam_pos, opts,
        );
    }

    /// Build and enqueue a closed stencil shadow volume for a held weapon
    /// attachment using a tighter weld epsilon and smaller cap bias so thin
    /// barrels and hands do not self-weld or leak.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_held_weapon_stencil_shadow(
        &self,
        out: &mut Vec<StencilShadowVolume>,
        feet: [f32; 3],
        yaw_deg: f32,
        weapon_idx: usize,
        weapon_matrix: &[f32; 16],
        dlights: &[([f32; 3], f32, [f32; 3])],
        cam_pos: [f32; 3],
        opts: &RenderOptions,
    ) {
        let Some(weapon) = self
            .hand_models
            .get(weapon_idx)
            .and_then(|w| w.as_ref())
            .or(self.hand_models[0].as_ref())
        else {
            return;
        };
        let weapon_name = WEAPONS.get(weapon_idx).map_or(WEAPONS[0].hand_smd, |w| w.hand_smd);
        let Some((mesh, hidden)) = weapon.attachment.as_ref().and_then(|mesh| {
            mesh.skeleton
                .as_ref()
                .and_then(|s| s.shipped_hand_flash_range(weapon_name.as_bytes()))
                .map(|hidden| (mesh, hidden))
        }) else {
            return;
        };
        let m = weapon_matrix;
        let transformed: Vec<[f32; 3]> = mesh
            .vertices
            .iter()
            .map(|v| [
                m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12],
                m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13],
                m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14],
            ])
            .collect();
        let solid_faces: Vec<([u16; 3], [u16; 3])> = mesh
            .faces
            .iter()
            .copied()
            .filter(|(verts, _)| !crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden))
            .collect();
        if !solid_faces.is_empty() {
            self.push_actor_stencil_shadow_with_params(
                out,
                feet,
                yaw_deg,
                0.05,
                0.1,
                &transformed,
                &solid_faces,
                dlights,
                cam_pos,
                opts,
            );
        }
    }

    /// Build and enqueue closed stencil shadow volumes for dynamic inline BSP
    /// brush models (lifts, doors, rotators, unbroken breakables), matching
    /// OG `CullAndQueueInlineBrushModel` (`0x2000c160`).
    pub(super) fn push_inline_brush_stencil_shadows(
        &self,
        out: &mut Vec<StencilShadowVolume>,
        time_sec: f32,
        dlights: &[([f32; 3], f32, [f32; 3])],
        cam_pos: [f32; 3],
        pvs_cam_pos: [f32; 3],
        opts: &RenderOptions,
    ) {
        type GroupKey = (Option<usize>, Option<usize>, Option<usize>);
        let mut groups: HashMap<GroupKey, (Vec<[f32; 3]>, Vec<([u16; 3], [u16; 3])>)> = HashMap::new();
        for surf in &self.surfaces {
            if surf.mover.is_none() && surf.rotator.is_none() && surf.breakable.is_none() {
                continue;
            }
            if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                continue;
            }
            if surf.blend != SurfaceBlend::Opaque
                || !surf.depth_write
                || surf.is_portal_surface()
                || surf.portal_camera.is_some()
                || surf.vertices.is_empty()
                || surf.indices.len() < 3
            {
                continue;
            }
            let key = (surf.mover, surf.rotator, surf.breakable);
            let entry = groups.entry(key).or_default();
            let base = entry.0.len();
            if base + surf.vertices.len() > u16::MAX as usize {
                continue;
            }
            let lift_t = surf.mover.and_then(|i| self.lifts.get(i)).map_or([0.0; 3], |l| l.translation());
            let surf_rot = surf.rotator.and_then(|i| self.rotators.get(i));
            let rot_sc = surf_rot.map(|rot| {
                let rad = rot.angle(time_sec).to_radians();
                let (s, c) = rad.sin_cos();
                let ax = normalize3_or(rot.axis, [0.0, 0.0, 1.0]);
                (rot.origin, ax, s, c)
            });
            for v in &surf.vertices {
                let mut p = v.position;
                if let Some((origin, ax, s, c)) = rot_sc {
                    let rx = p[0];
                    let ry = p[1];
                    let rz = p[2];
                    let dot = ax[0] * rx + ax[1] * ry + ax[2] * rz;
                    let cx = ax[1] * rz - ax[2] * ry;
                    let cy = ax[2] * rx - ax[0] * rz;
                    let cz = ax[0] * ry - ax[1] * rx;
                    p = [
                        origin[0] + rx * c + cx * s + ax[0] * dot * (1.0 - c),
                        origin[1] + ry * c + cy * s + ax[1] * dot * (1.0 - c),
                        origin[2] + rz * c + cz * s + ax[2] * dot * (1.0 - c),
                    ];
                }
                entry.0.push([p[0] + lift_t[0], p[1] + lift_t[1], p[2] + lift_t[2]]);
            }
            for tri in surf.indices.chunks_exact(3) {
                let a = (base + tri[0] as usize) as u16;
                let b = (base + tri[1] as usize) as u16;
                let c = (base + tri[2] as usize) as u16;
                entry.1.push(([a, b, c], [0, 0, 0]));
            }
        }
        for (_, (mut verts, faces)) in groups {
            if verts.is_empty() || faces.is_empty() {
                continue;
            }
            let mut center = [0.0f32; 3];
            for p in &verts {
                center[0] += p[0];
                center[1] += p[1];
                center[2] += p[2];
            }
            let inv_n = (verts.len() as f32).recip();
            center[0] *= inv_n;
            center[1] *= inv_n;
            center[2] *= inv_n;
            if !opts.no_vis && !self.clusters_visible_with_portals(pvs_cam_pos, center, opts.portals) {
                continue;
            }
            for p in &mut verts {
                p[0] -= center[0];
                p[1] -= center[1];
                p[2] -= center[2];
            }
            self.push_actor_stencil_shadow(out, center, 0.0, &verts, &faces, dlights, cam_pos, opts);
        }
    }

    /// Advance the local third-person / mirror player's stateful animation controller once per frame.
    pub(super) fn step_local_player_anim(&self, time_sec: f32, opts: &RenderOptions) {
        let Some((pfeet, pyaw, pvel, pweapon)) = opts.mirror_player.or(opts.third_person_player) else {
            return;
        };
        let prev_t = self.local_player_anim_time.get();
        let dt = if prev_t < 0.0 || time_sec < prev_t {
            0.016
        } else {
            (time_sec - prev_t).min(0.1)
        };
        if prev_t >= 0.0 && dt <= 0.0 {
            return;
        }
        self.local_player_anim_time.set(time_sec);
        let prev_fa = self.local_player_prev_fire_age.get();
        let fired = opts.mirror_player_fire_age.is_some_and(|age| prev_fa.is_none_or(|old| age < old));
        self.local_player_prev_fire_age.set(opts.mirror_player_fire_age);
        let model_yaw = pyaw + 90.0;
        let water_level = self.player_water_level(pfeet);
        self.local_player_anim.borrow_mut().step(
            PlayerAnimInput {
                velocity: pvel,
                yaw_deg: model_yaw,
                aim_pitch_deg: opts.local_player_aim_pitch,
                active_weapon: pweapon,
                aiming: opts.mirror_player_fire_age.is_some(),
                fired,
                switching: opts.local_player_switch_progress.is_some(),
                switch_progress: opts.local_player_switch_progress,
                on_ground: opts.local_player_on_ground,
                jumped: !opts.local_player_on_ground && pvel[2] > 140.0,
                crouching: opts.local_player_crouching,
                water_level,
            },
            dt,
        );
    }
    /// Returns the effective damage overlay level (`0`, `1`, or `2`) for a face of `bot_model`.
    #[inline]
    pub(super) fn face_damage_level(bot_model: &LoadedBotModel, verts: &[u16; 3], levels: &[u8; 8]) -> u8 {
        let grp = bot_model.vertex_group.get(verts[0] as usize).copied().flatten();
        grp.and_then(|g| levels.get(g).copied()).unwrap_or(0).min(2)
    }

    /// True if a face on a robotic model has a loaded `LightningBlue256_01|02` procedure
    /// and should be rendered by `draw_robot_damage_layers` instead of the base pass.
    #[inline]
    pub(super) fn face_uses_robot_damage_layer(&self, bot_model: &LoadedBotModel, verts: &[u16; 3], levels: &[u8; 8]) -> bool {
        if !bot_model.is_robotic {
            return false;
        }
        let lvl = Self::face_damage_level(bot_model, verts, levels);
        lvl > 0 && self.impact_anims.robot_damage_overlay[(lvl - 1) as usize] != 0
    }

    /// Exact OG `Player.ses` Layer `0` + Layer `1` compositing for damaged robotic (`lr300`) faces:
    /// - Layer `0`: `LightningBlue256_01` / `LightningBlue256_02` (opaque, fullbright, depth-writing)
    /// - Layer `1`: `player/robo*` (`Blend 'ONE_MINUS_SRC_ALPHA SRC_ALPHA'`, `GL_EQUAL`, `DynLightingDiffuse`, `AlphaGen Fixed 1`)
    pub(super) unsafe fn draw_robot_damage_layers(
        &self,
        bot_model: &LoadedBotModel,
        vertices: &[[f32; 3]],
        levels: &[u8; 8],
        lighting: Option<([f32; 3], [f32; 3], [f32; 3], bool, [f32; 3])>,
        flat_color: [f32; 3],
    ) { unsafe {
        if !bot_model.is_robotic || !levels.iter().any(|&l| l > 0) {
            return;
        }
        let mesh = &bot_model.model.mesh;
        let skin_tex = bot_model.model.texture_id;
        for target_lvl in [1u8, 2u8] {
            let proc_tex = self.impact_anims.robot_damage_overlay[(target_lvl - 1) as usize];
            if proc_tex == 0 || !levels.contains(&target_lvl) {
                continue;
            }
            let faces: Vec<_> = mesh.faces.iter()
                .filter(|(verts, _)| Self::face_damage_level(bot_model, verts, levels) == target_lvl)
                .collect();
            if faces.is_empty() {
                continue;
            }
            // Layer 0: opaque animated lightning texture (no RgbGen -> fullbright).
            glDisable(GL_BLEND);
            glDepthMask(1);
            glDepthFunc(GL_LEQUAL);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, proc_tex);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            glBegin(GL_TRIANGLES);
            for (verts, uvs) in &faces {
                for k in 0..3 {
                    let v = vertices[verts[k] as usize];
                    let uv = mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            glEnd();
            // Layer 1: robot skin masked with inverted alpha (`ONE_MINUS_SRC_ALPHA SRC_ALPHA`).
            if skin_tex != 0 {
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE_MINUS_SRC_ALPHA, GL_SRC_ALPHA);
                glDepthMask(0);
                glDepthFunc(GL_EQUAL);
                glBindTexture(GL_TEXTURE_2D, skin_tex);
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &faces {
                    if let Some((amb, dir_col, local_ldir, hw_lights, base_tint)) = lighting {
                        let p0 = vertices[verts[0] as usize];
                        let p1 = vertices[verts[1] as usize];
                        let p2 = vertices[verts[2] as usize];
                        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                        let nx = e1[1] * e2[2] - e1[2] * e2[1];
                        let ny = e1[2] * e2[0] - e1[0] * e2[2];
                        let nz = e1[0] * e2[1] - e1[1] * e2[0];
                        let len = (nx * nx + ny * ny + nz * nz).sqrt();
                        let raw_dot = if len > 1e-6 {
                            ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                        } else {
                            0.0
                        };
                        let dot = if hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                        glColor4f(
                            ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                            ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                            ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                            1.0,
                        );
                    } else {
                        glColor4f(flat_color[0], flat_color[1], flat_color[2], 1.0);
                    }
                    for k in 0..3 {
                        let v = vertices[verts[k] as usize];
                        let uv = mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
    }}

    /// Draw OG `Player.ses` Layer `1` blood damage overlays over an already-drawn
    /// organic player/bot SMD mesh: `Blood/bloodlevel1` / `Blood/bloodlevel2`
    /// (`Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'`, `GL_EQUAL`, fullbright).
    pub(super) unsafe fn draw_bot_blood_overlays(
        &self,
        bot_model: &LoadedBotModel,
        vertices: &[[f32; 3]],
        levels: &[u8; 8],
        show_blood: bool,
    ) { unsafe {
        if bot_model.is_robotic || !show_blood || !levels.iter().any(|&l| l > 0) {
            return;
        }
        let [tex1, tex2] = self.impact_anims.blood_overlay;
        if tex1 == 0 && tex2 == 0 {
            return;
        }
        let mesh = &bot_model.model.mesh;
        glEnable(GL_TEXTURE_2D);
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        glDepthMask(0);
        glDepthFunc(GL_EQUAL);
        glColor4f(1.0, 1.0, 1.0, 1.0);
        for (target_lvl, tex) in [(1u8, tex1), (2u8, tex2)] {
            if tex == 0 || !levels.contains(&target_lvl) {
                continue;
            }
            let mut started = false;
            for (verts, uvs) in &mesh.faces {
                if Self::face_damage_level(bot_model, verts, levels) != target_lvl {
                    continue;
                }
                if !started {
                    glBindTexture(GL_TEXTURE_2D, tex);
                    glBegin(GL_TRIANGLES);
                    started = true;
                }
                for k in 0..3 {
                    let v = vertices[verts[k] as usize];
                    let uv = mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            if started {
                glEnd();
            }
        }
        glDepthFunc(GL_LEQUAL);
        glDepthMask(1);
        glDisable(GL_BLEND);
    }}

    pub(super) unsafe fn draw_additive_env_layers(&self, surf: &LoadedSurface, lod_indices: &[u32], cam_pos: [f32; 3], time_sec: f32, material_time: f32) { unsafe {
        let mut eye = cam_pos;
        if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
            let t = lift.translation();
            for i in 0..3 { eye[i] -= t[i]; }
        }
        if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
            eye = rot.local_point(eye, time_sec);
        }
        glEnable(GL_TEXTURE_2D);
        glBlendFunc(GL_ONE, GL_ONE);
        for layer in &surf.additive_env_layers {
            let su = layer.scroll[0] * material_time;
            let sv = layer.scroll[1] * material_time;
            let du = su - su.ceil();
            let dv = sv - sv.ceil();
            glBindTexture(GL_TEXTURE_2D, layer.texture_id);
            glColor4f(layer.alpha, layer.alpha, layer.alpha, 1.0);
            glBegin(GL_TRIANGLES);
            for triangle in lod_indices.chunks_exact(3) {
                let vertices = [
                    &surf.vertices[triangle[0] as usize],
                    &surf.vertices[triangle[1] as usize],
                    &surf.vertices[triangle[2] as usize],
                ];
                let coords = vertices.map(|v| {
                    let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                        v.position, v.normal, eye, layer.scale)?;
                    let uv = crate::renderer::formats::slv_geometry::rotate_uv(
                        uv, layer.rotate_deg_per_sec, material_time);
                    Some([uv[0] + du, uv[1] + dv])
                });
                if let [Some(a), Some(b), Some(c)] = coords {
                    for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v.position[0], v.position[1], v.position[2]);
                    }
                }
            }
            glEnd();
        }
    }}

    /// Trace-backed third-person chase camera (`ClientCalculateThirdPersonCamera` `0x10014cf0`).
    /// `yaw_deg` / `pitch_deg` use `Sdl3Window`'s camera convention (`cam_yaw = entity_yaw - 90`).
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

    pub(super) unsafe fn draw_held_weapon(
        &self,
        weapon_idx: usize,
        weapon_matrix: &[f32; 16],
        show_flash: bool,
        lighting: Option<([f32; 3], [f32; 3], [f32; 3])>,
    ) { unsafe {
        self.draw_attachment(weapon_idx, weapon_matrix, show_flash, lighting, None, false)
    }}

    pub(super) unsafe fn draw_attachment(
        &self, weapon_idx: usize, weapon_matrix: &[f32; 16], show_flash: bool,
        lighting: Option<([f32; 3], [f32; 3], [f32; 3])>,
        camera: Option<([[f32; 3]; 3], [f32; 3])>,
        cast_shadow: bool,
    ) { unsafe {
        let Some(weapon) = self
            .hand_models
            .get(weapon_idx)
            .and_then(|w| w.as_ref())
            .or(self.hand_models[0].as_ref())
        else {
            return;
        };
        let weapon_name = WEAPONS.get(weapon_idx).map_or(WEAPONS[0].hand_smd, |w| w.hand_smd);
        let Some((mesh, hidden)) = weapon.attachment.as_ref().and_then(|mesh| {
            mesh.skeleton
                .as_ref()
                .and_then(|s| s.shipped_hand_flash_range(weapon_name.as_bytes()))
                .map(|hidden| (mesh, hidden))
        }) else {
            return;
        };
        let base_tint = if weapon.texture_id != 0 {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, weapon.texture_id);
            [1.0f32, 1.0, 1.0]
        } else {
            glDisable(GL_TEXTURE_2D);
            [0.75f32, 0.75, 0.75]
        };
        let bone_lighting = if weapon.lighting_diffuse {
            lighting.map(|(amb, dir_col, entity_local_ldir)| {
                let bone_ldir = [
                    weapon_matrix[0] * entity_local_ldir[0]
                        + weapon_matrix[1] * entity_local_ldir[1]
                        + weapon_matrix[2] * entity_local_ldir[2],
                    weapon_matrix[4] * entity_local_ldir[0]
                        + weapon_matrix[5] * entity_local_ldir[1]
                        + weapon_matrix[6] * entity_local_ldir[2],
                    weapon_matrix[8] * entity_local_ldir[0]
                        + weapon_matrix[9] * entity_local_ldir[1]
                        + weapon_matrix[10] * entity_local_ldir[2],
                ];
                (amb, dir_col, bone_ldir)
            })
        } else {
            None
        };
        glPushMatrix();
        let batches = camera.and_then(|(basis, eye)| {
            let sk = mesh.skeleton.as_ref()?;
            let vertices = mesh.rigid_source_vertices.as_deref()?;
            let normals = mesh.rigid_source_normals.as_deref()?;
            let bones = sk.pose_bones.as_ref()?;
            let matrices = crate::renderer::formats::skeleton::smd_pose::pose_matrices::<true>(
                bones, &vec![([0.; 3], [0.; 3]); bones.len()]).ok()?;
            let mut owners = vec![usize::MAX; vertices.len()];
            for (bone, &(first, count)) in sk.vertex_ranges.iter().enumerate() {
                owners.get_mut(first..first.checked_add(count)?)?.fill(bone);
            }
            if normals.len() != vertices.len() || owners.iter().any(|&i| i >= matrices.len()) { return None; }
            let transforms: Vec<_> = matrices.iter().map(|m| {
                let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(weapon_matrix, m);
                (weapon_world_to_eye(world, basis, eye), lighting.map(|(_, _, light)| bone_light(&world, light)))
            }).collect();
            Some((vertices, normals, owners, transforms))
        });
        if let Some((basis, eye)) = camera {
            glLoadIdentity();
            glMultMatrixf(weapon_world_to_eye(*weapon_matrix, basis, eye).as_ptr());
        } else { glMultMatrixf(weapon_matrix.as_ptr()); }
        let draw_subset = |want_hidden: bool, lit: Option<([f32; 3], [f32; 3], [f32; 3])>| {
            if lit.is_none() && !want_hidden {
                glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
            }
            let mut last = usize::MAX;
            glBegin(GL_TRIANGLES);
            for (verts, uvs) in &mesh.faces {
                if crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden) != want_hidden {
                    continue;
                }
                if let Some((vertices, _, owners, transforms)) = &batches {
                    let bone = owners[verts[0] as usize];
                    if last != bone {
                        glEnd();
                        glLoadIdentity();
                        glMultMatrixf(transforms[bone].0.as_ptr());
                        if cast_shadow && !want_hidden && let Some(light) = transforms[bone].1 {
                            stencil_batch(vertices, mesh.faces.iter().copied()
                                .filter(|(v,_)| owners[v[0] as usize] == bone), light);
                            apply_cull_mode(weapon.attachment_cull);
                        }
                        glBegin(GL_TRIANGLES);
                        last = bone;
                    }
                }
                for k in 0..3 {
                    let vi = verts[k] as usize;
                    if let Some((amb, dir_col, bone_ldir)) = lit {
                        let (n, bone_ldir) = if let Some((_, normals, _, transforms)) = &batches {
                            (normals[vi], transforms[last].1.unwrap_or(bone_ldir))
                        } else { (mesh.normals.get(vi).copied().unwrap_or([0.0, 0.0, 1.0]), bone_ldir) };
                        let dot = (n[0] * bone_ldir[0] + n[1] * bone_ldir[1] + n[2] * bone_ldir[2]).max(0.0);
                        glColor4f(
                            packed_light((amb[0] + dot * dir_col[0]) * base_tint[0]),
                            packed_light((amb[1] + dot * dir_col[1]) * base_tint[1]),
                            packed_light((amb[2] + dot * dir_col[2]) * base_tint[2]),
                            1.0,
                        );
                    }
                    let v = batches.as_ref().map_or(mesh.vertices[vi], |b| b.0[vi]);
                    let uv = mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            glEnd();
        };
        if camera.is_some() { apply_cull_mode(weapon.attachment_cull); }
        draw_subset(false, bone_lighting);
        if camera.is_some() { glDisable(GL_CULL_FACE); }
        if show_flash {
            if weapon.flash_texture_id != 0 {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, weapon.flash_texture_id);
                glColor4f(1.0, 1.0, 1.0, 1.0);
            } else {
                glDisable(GL_TEXTURE_2D);
                let c = WEAPONS.get(weapon_idx).map_or(WEAPONS[0].color, |w| w.color);
                glColor4f(c[0], c[1], c[2], 0.85);
            }
            glEnable(GL_BLEND);
            glBlendFunc(weapon.flash_blend.0, weapon.flash_blend.1);
            glDepthMask(0);
            draw_subset(true, None);
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
        glPopMatrix();
    }}

    pub(super) unsafe fn draw_projectiles_and_effects(
        &self,
        projectiles: &[Projectile],
        impacts: &[ImpactEffect],
        cam_pos: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        time_sec: f32,
        opts: &RenderOptions,
    ) { unsafe {
        self.draw_projectiles_and_effects_lit(
            projectiles,
            impacts,
            cam_pos,
            cam_right,
            cam_up,
            time_sec,
            opts,
            &[],
            None,
            false,
        );
    }}

    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw_projectiles_and_effects_lit(
        &self,
        projectiles: &[Projectile],
        impacts: &[ImpactEffect],
        cam_pos: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        time_sec: f32,
        opts: &RenderOptions,
        dlights: &[([f32; 3], f32, [f32; 3])],
        hand_view: Option<&ViewWeaponModel>,
        waves_drawn: bool,
    ) { unsafe {
        // Both timed hit sprites and fragment trails use flags 0x612. Rotate once
        // around the view axis and keep that orientation throughout the fade.
        let draw_blood = |state: AirBloodSpriteState, texture: u32| {
            let (s, c) = axis_sin_cos(-state.angle_deg);
            let right = std::array::from_fn(|i| (cam_right[i] * c + cam_up[i] * s) * state.radius);
            let up = std::array::from_fn(|i| (cam_up[i] * c - cam_right[i] * s) * state.radius);
            glEnable(GL_TEXTURE_2D);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glBindTexture(GL_TEXTURE_2D, texture);
            let [r, g, b, a] = state.color;
            glColor4f(r, g, b, a);
            glBegin(GL_QUADS);
            for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                let [x, y, z] = billboard_corner(state.origin, right, up, u, v);
                glTexCoord2f(u, v);
                glVertex3f(x, y, z);
            }
            glEnd();
        };
        for proj in projectiles {
            let model_opt = match proj.weapon_idx {
                3 => self.grenade_model.as_ref(),
                5 => self.rocket_model.as_ref(),
                _ => None,
            };
            if let Some(model) = model_opt {
                apply_cull_mode(model.cull_mode);
                if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                } else {
                    glDisable(GL_TEXTURE_2D);
                }
                let (yaw_deg, pitch_deg, roll_deg) = if proj.weapon_idx == 3 {
                    // InitializeGrenadeProjectile (0x1005e9e0) fixes pitch/yaw to rounded launch
                    // velocity angles and spins roll at 300 deg/s from spawn time (UpdateAndQueueSmdModel 0x2001ac40).
                    let (pitch, yaw) = if let Some([p, y]) = proj.launch_angles {
                        (p, y)
                    } else {
                        let horiz = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1]).sqrt();
                        ((-proj.vel[2]).atan2(horiz.max(1e-4)).to_degrees(), proj.vel[1].atan2(proj.vel[0]).to_degrees())
                    };
                    (yaw, pitch, (time_sec - proj.spawn_time).max(0.0) * 300.0)
                } else {
                    let horiz = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1]).sqrt();
                    (
                        proj.vel[1].atan2(proj.vel[0]).to_degrees(),
                        (-proj.vel[2]).atan2(horiz.max(1e-4)).to_degrees(),
                        0.0,
                    )
                };
                let (sy, cy) = axis_sin_cos(yaw_deg);
                let (sp, cp) = axis_sin_cos(pitch_deg);
                let (sr, cr) = axis_sin_cos(roll_deg);
                // Basis columns matching glRotatef(yaw, Z) * glRotatef(pitch, Y) * glRotatef(roll, X).
                let bx = [cy * cp, sy * cp, -sp];
                let by = [cy * sp * sr - sy * cr, sy * sp * sr + cy * cr, cp * sr];
                let bz = [cy * sp * cr + sy * sr, sy * sp * cr - cy * sr, cp * cr];
                glPushMatrix();
                glTranslatef(proj.pos[0], proj.pos[1], proj.pos[2]);
                let rotation = [
                    bx[0], bx[1], bx[2], 0.,
                    by[0], by[1], by[2], 0.,
                    bz[0], bz[1], bz[2], 0.,
                    0., 0., 0., 1.,
                ];
                glMultMatrixf(rotation.as_ptr());
                if opts.model_lighting && model.lighting_diffuse {
                    let (amb, dir, ldir) = self.sample_light_grid_and_dlights_scaled(
                        proj.pos,
                        dlights,
                        opts.ambient_light_scale,
                        opts.direct_light_scale,
                    );
                    let local_ldir = [
                        ldir[0] * bx[0] + ldir[1] * bx[1] + ldir[2] * bx[2],
                        ldir[0] * by[0] + ldir[1] * by[1] + ldir[2] * by[2],
                        ldir[0] * bz[0] + ldir[1] * bz[1] + ldir[2] * bz[2],
                    ];
                    draw_smd_triangles_lit(
                        &model.mesh.vertices,
                        &model.mesh.normals,
                        &model.mesh,
                        amb,
                        dir,
                        local_ldir,
                        [1.0, 1.0, 1.0],
                        opts.hw_lights,
                    );
                } else {
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                    draw_smd_triangles(&model.mesh.vertices, &model.mesh);
                }
                glPopMatrix();
                glDisable(GL_CULL_FACE);
                if proj.weapon_idx == 5
                    && let Some((spec, frames)) = self.impact_anims.rocket_glow.as_ref()
                {
                    let off = self.impact_anims.rocket_glow_offset;
                    let glow_pos = [
                        proj.pos[0] + bx[0] * off[0] + by[0] * off[1] + bz[0] * off[2],
                        proj.pos[1] + bx[1] * off[0] + by[1] * off[1] + bz[1] * off[2],
                        proj.pos[2] + bx[2] * off[0] + by[2] * off[1] + bz[2] * off[2],
                    ];
                    let inst = PolyBlendInstance::simple(glow_pos, spec.clone(), frames.clone(), 0.0);
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            } else if let Some((spec, frames)) = match proj.weapon_idx {
                6 => self.impact_anims.proj_blaster.as_ref(),
                8 => self.impact_anims.proj_sonic.as_ref(),
                _ => None,
            } {
                glEnable(GL_BLEND);
                glDepthMask(0);
                if proj.weapon_idx == 6 {
                    // HBFly precedes the additive trail. The sprite grows from
                    // radius 3 to 4 before its first draw (10017130, 0x1010).
                    if let Some(&tex) = frames.first() && tex != 0 {
                        // Zero angle uses the view's lateral (left) axis.
                        let bx = cam_right.map(|v| -v * 4.);
                        let by = cam_up.map(|v| v * 4.);
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, tex);
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        glColor4f(251.0 / 255.0, 251.0 / 255.0, 251.0 / 255.0, 1.0);
                        glBegin(GL_QUADS);
                        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                            let [x, y, z] = billboard_corner(proj.pos, bx, by, u, v);
                            glTexCoord2f(u, v);
                            glVertex3f(x, y, z);
                        }
                        glEnd();
                    }
                    if let Some((_, trail_frames, trail_mods)) = &self.impact_anims.hb_fly_trail
                        && let Some(&trail_tex) = trail_frames.first()
                        && trail_tex != 0
                    {
                        // ClientDrawProjectileRadialEffect (0x10018940): 16-vertex triangle fan cone
                        use super::sim_effects::RING;
                        let vlen = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2]).sqrt();
                        let fwd = if vlen > 1e-4 {
                            [proj.vel[0] / vlen, proj.vel[1] / vlen, proj.vel[2] / vlen]
                        } else {
                            [1.0, 0.0, 0.0]
                        };
                        // AnglesToForwardRightUpVectors basis for proj.vel (for (1,0,0): right=(0,-1,0), up=(0,0,1)).
                        let horiz = (fwd[0] * fwd[0] + fwd[1] * fwd[1]).sqrt();
                        let (p_right, p_up) = if horiz > 1e-4 {
                            let inv_h = 1.0 / horiz;
                            let sy = fwd[1] * inv_h;
                            let cy = fwd[0] * inv_h;
                            let sp = -fwd[2];
                            let cp = horiz;
                            ([sy, -cy, 0.0], [sp * cy, sp * sy, cp])
                        } else {
                            ([0.0, -1.0, 0.0], [if fwd[2] > 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0])
                        };
                        let scale = ((time_sec - proj.spawn_time) * 40.0 - 2.0).clamp(0.1, 15.0);
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, trail_tex);
                        glBegin(GL_TRIANGLES);
                        // AppendQueued3DFanToRenderBatch (20028f60) skips writing normals to
                        // g_pBatch_vertex_buffer_base, so ComputeEnvironmentMapTexcoords reads
                        // stale normals from the preceding weapon batch.
                        let normals = hand_view.map(ViewWeaponModel::fan_normals).unwrap_or_default();
                        let material_time = opts.material_time.unwrap_or(time_sec);
                        let env = |index: usize, pos, fallback| normals.get(index).and_then(|&normal|
                            crate::renderer::formats::slv_geometry::environment_texture_uv(
                                pos, normal, cam_pos, [1.; 2])).unwrap_or(fallback);
                        let center_uv = crate::renderer::formats::resource::apply_texcoord_mods(
                            env(0, proj.pos, [0.0, 0.0]),
                            proj.pos,
                            material_time,
                            trail_mods,
                        );
                        for i in 0..14 {
                            let [cx0, cy0] = RING[i];
                            let [cx1, cy1] = RING[(i + 1) % 14];
                            glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 1.0);
                            glTexCoord2f(center_uv[0], center_uv[1]);
                            glVertex3f(proj.pos[0], proj.pos[1], proj.pos[2]);
                            glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 0.0);
                            for (j, [cx, cy]) in [[cx0, cy0], [cx1, cy1]].into_iter().enumerate() {
                                let vx = (p_right[0] * cx + p_up[0] * cy - fwd[0] * 15.0) * scale + proj.pos[0];
                                let vy = (p_right[1] * cx + p_up[1] * cy - fwd[1] * 15.0) * scale + proj.pos[1];
                                let vz = (p_right[2] * cx + p_up[2] * cy - fwd[2] * 15.0) * scale + proj.pos[2];
                                let pos = [vx, vy, vz];
                                let uv = crate::renderer::formats::resource::apply_texcoord_mods(
                                    env(i + j + 1, pos, [cx, cy]),
                                    pos,
                                    material_time,
                                    trail_mods,
                                );
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(vx, vy, vz);
                            }
                        }
                        glEnd();
                    }
                } else {
                    let inst = PolyBlendInstance::simple(proj.pos, spec.clone(), frames.clone(), 0.0);
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                }
                glDepthMask(1);
                glDisable(GL_BLEND);
            } else {
                glDisable(GL_TEXTURE_2D);
                draw_glow_box(proj.pos, 3.0, proj.color[0], proj.color[1], proj.color[2], 1.0);
            }
        }
        glDisable(GL_TEXTURE_2D);
        glEnable(GL_BLEND);
        if opts.particles {
            glBlendFunc(GL_SRC_ALPHA, GL_ONE);
            glDepthMask(0);
            for imp in impacts {
                let seed = (imp.pos[0].to_bits() ^ imp.pos[1].to_bits()) as usize;
                if let Some(start) = imp.beam_start
                    && imp.weapon_idx != Some(7)
                {
                    let beam_anim = if imp.color[0] > 0.8 && imp.color[2] > 0.8 {
                        &self.impact_anims.beam_sonic
                    } else if imp.color[2] > imp.color[0] {
                        &self.impact_anims.beam_blaster
                    } else {
                        &self.impact_anims.beam_mgun
                    };
                    if let Some((spec, frames)) = beam_anim {
                        let mut inst = PolyBlendInstance::simple(start, spec.clone(), frames.clone(), time_sec);
                        inst.end_origin = Some(imp.pos);
                        draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                }
                if imp.oil || imp.blood {
                    let variants = if imp.oil { &self.impact_anims.oil } else { &self.impact_anims.blood };
                    if opts.show_blood
                        && let Some(state) = imp.sprite.evaluate(time_sec, imp.pos, imp.ttl, 1.0, variants.len(), seed as u32)
                    {
                        draw_blood(state, variants[state.variant_idx]);
                    }
                    continue;
                }
                if imp.weapon_idx == Some(8) {
                    // Event 0x52 already started the scripted SonicCloud spray.
                    continue;
                }
                if imp.weapon_idx == Some(7) {
                    // Elektra (0x10017ef0) renders only the PulserRibbon curved sprite and
                    // bullet-hole decal (no plasma burst on impact).
                    continue;
                }
                let (variants, max_ttl) = match imp.weapon_idx {
                    // Bullet hitscan weapons (Pistol, MachineGun, Shotgun, Rifle) all emit
                    // SNAP_EVENT_BULLET_MARK (0x18 -> 5 in 0x1011b060); do not let Rifle's
                    // cyan color [0.35, 0.85, 1.0] fall through into the plasma branch.
                    Some(0 | 1 | 2 | 4) => (&self.impact_anims.smoke, 0.35f32),
                    Some(6) if !self.impact_anims.hb_exp.is_empty() => (&self.impact_anims.hb_exp, 0.55f32),
                    Some(5) if !self.impact_anims.rocket_exp.is_empty() => (&self.impact_anims.rocket_exp, 0.65f32),
                    Some(3) if !self.impact_anims.grenade_exp.is_empty() => (&self.impact_anims.grenade_exp, 0.45f32),
                    _ if imp.size >= 8.0 => (&self.impact_anims.explode, 0.45f32),
                    _ if imp.color[2] > imp.color[0] => (&self.impact_anims.plasma, 0.45f32),
                    _ => (&self.impact_anims.smoke, 0.35f32),
                };
                if !variants.is_empty() {
                    let (spec, frames) = &variants[seed % variants.len()];
                    let age = (max_ttl - imp.ttl).max(0.0);
                    let inst = PolyBlendInstance::simple(imp.pos, spec.clone(), frames.clone(), time_sec - age);
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                }
            }
            glDisable(GL_TEXTURE_2D);
        }
        glDepthMask(1);
        glDisable(GL_BLEND);
        if opts.particles {
            let effects = self.world_effects.borrow();
            if !effects.is_empty() {
                glEnable(GL_BLEND);
                glDepthMask(0);
                let mut fan_start = 0;
                let alpha = self.spray_alpha.borrow();
                for e in effects.iter() {
                    match e {
                        MovingWorldEffect::ShockWave(wave) => {
                            if waves_drawn { continue; }
                            if let Some(material) = &self.impact_anims.shock_wave {
                                let normals = hand_view.map(ViewWeaponModel::fan_normals).unwrap_or_default();
                                wave.draw(material, cam_pos, opts.material_time.unwrap_or(time_sec),
                                    normals.get(fan_start..).unwrap_or_default(),
                                    alpha.get(fan_start / 4..).unwrap_or_default());
                                fan_start += 16;
                            }
                        }
                        MovingWorldEffect::BloodTrail(trail) => {
                            if opts.show_blood
                                && let Some(state) = trail.state(time_sec)
                                && let Some(texture) = self.impact_anims.blood_trail[usize::from(trail.oil)]
                            {
                                draw_blood(state, texture);
                            }
                        }
                    }
                }
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
    }}

    fn is_procedural_texture(&self, tex_id: u32) -> bool {
        if tex_id == 0 {
            return false;
        }
        if self.lava.as_ref().is_some_and(|c| c.borrow().0 == tex_id)
            || self.purple_fire.as_ref().is_some_and(|c| c.borrow().0 == tex_id)
            || self.blue_fire.as_ref().is_some_and(|c| c.borrow().0 == tex_id)
            || self.red_fire.as_ref().is_some_and(|c| c.borrow().0 == tex_id)
        {
            return true;
        }
        self.spark_procedures.borrow().iter().any(|(id, _)| *id == tex_id)
            || self.water_procedures.borrow().iter().any(|(id, _)| *id == tex_id)
    }

    fn advance_surface_procedural_texture(
        &self,
        surf: &LoadedSurface,
        texture_id: u32,
        pvs_src: Option<(i32, i32)>,
        time_sec: f32,
        opts: &RenderOptions,
    ) {
        if !opts.tex_procedures || opts.no_bind_textures || !self.is_procedural_texture(texture_id) {
            return;
        }
        let lift_t = surf.mover.and_then(|i| self.lifts.get(i)).map_or([0.0; 3], |l| l.translation());
        let surf_rot = surf.rotator.and_then(|i| self.rotators.get(i));
        let normal = surf.vertices.first().map_or([0.0, 0.0, 1.0], |v| v.normal);
        let visible = opts.no_vis
            || self.surface_pvs_visible_from_leaf(pvs_src, surf, normal, surf_rot, lift_t, time_sec, opts.portals)
            || (surf.cull_mode >= 2
                && self.surface_pvs_visible_from_leaf(
                    pvs_src,
                    surf,
                    [-normal[0], -normal[1], -normal[2]],
                    surf_rot,
                    lift_t,
                    time_sec,
                    opts.portals,
                ));
        if visible {
            self.advance_procedural_texture_by_id(texture_id, time_sec);
        }
    }

    /// Advances a single procedural texture procedure if `tex_id` owns one, matching
    /// `RendOGL` `BindTextureLayerAndApplyTexgen` (`0x20080f50`) -> `UpdateAndApplyTextureProcedure`
    /// (`0x200032f0`) so off-screen procedures do not step when culled.
    fn advance_procedural_texture_by_id(&self, tex_id: u32, time_sec: f32) {
        if tex_id == 0 {
            return;
        }
        unsafe {
            if let Some(lava) = &self.lava {
                let mut lava = lava.borrow_mut();
                if lava.0 == tex_id {
                    if let Some(pixels) = lava.1.advance(time_sec) {
                        glBindTexture(GL_TEXTURE_2D, tex_id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    }
                    return;
                }
            }
            if let Some(fire) = &self.purple_fire {
                let mut fire = fire.borrow_mut();
                if fire.0 == tex_id {
                    if let Some(pixels) = fire.1.advance(time_sec) {
                        glBindTexture(GL_TEXTURE_2D, tex_id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    }
                    return;
                }
            }
            if let Some((_, procedure)) = self.spark_procedures.borrow_mut().iter_mut().find(|(id, _)| *id == tex_id) {
                let w = procedure.width() as c_int;
                let h = procedure.height() as c_int;
                let pixels = match self.live_spark_rng.borrow_mut().as_mut() {
                    Some(rng) => procedure.advance_live(time_sec, rng),
                    None => procedure.advance(time_sec),
                };
                if let Some(pixels) = pixels {
                    glBindTexture(GL_TEXTURE_2D, tex_id);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                        GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                }
                return;
            }
            if let Some((_, procedure)) = self.water_procedures.borrow_mut().iter_mut().find(|(id, _)| *id == tex_id) {
                if self.live_spark_rng.borrow().is_some() { return; }
                let w = procedure.width() as c_int;
                let h = procedure.height() as c_int;
                if let Some(pixels) = procedure.advance(time_sec) {
                    glBindTexture(GL_TEXTURE_2D, tex_id);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                        GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                }
                return;
            }
            for fire_cell in [&self.blue_fire, &self.red_fire].into_iter().flatten() {
                let mut fire = fire_cell.borrow_mut();
                if fire.0 == tex_id {
                    if time_sec.is_finite() && time_sec >= 0.0 {
                        let frame = (time_sec as f64 * 25.0).floor() as u32;
                        if frame > fire.2 {
                            let pixels = fire.1.step_ctf();
                            glBindTexture(GL_TEXTURE_2D, tex_id);
                            glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                                GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                            fire.2 = frame;
                        }
                    }
                    return;
                }
            }
        }
    }

    unsafe fn draw_mark_polygons(&self, polygons: &[SurfaceMarkPoly], time_sec: f32) { unsafe {
        for poly in polygons {
            if poly.verts.len() < 3 { continue; }
            let has_xform = poly.mover.is_some() || poly.rotator.is_some();
            if has_xform {
                glPushMatrix();
                if let Some(lift) = poly.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = poly.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    glTranslatef(-rot.origin[0], -rot.origin[1], -rot.origin[2]);
                }
            }
            glBegin(GL_TRIANGLES);
            for tri in poly.verts[1..].windows(2) {
                for (p, uv) in [poly.verts[0], tri[0], tri[1]] {
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(p[0], p[1], p[2]);
                }
            }
            glEnd();
            if has_xform { glPopMatrix(); }
        }
    }}

    pub(crate) fn begin_live_procedures(&self) {
        *self.live_spark_rng.borrow_mut() = Some(crate::renderer::fire::ProcedureRandom::live());
        self.live_spark_start.set(true);
    }

    /// Advances all procedural fire/spark/water/lava textures to `time_sec` and uploads
    /// updated texels to their bound OpenGL textures.
    pub fn advance_procedural_textures(&self, time_sec: f32) {
        unsafe {
            if let Some(lava) = &self.lava {
                let mut lava = lava.borrow_mut();
                let (id, procedure) = &mut *lava;
                if let Some(pixels) = procedure.advance(time_sec) {
                    glBindTexture(GL_TEXTURE_2D, *id);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                        GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                }
            }
            if let Some(fire) = &self.purple_fire {
                let mut fire = fire.borrow_mut();
                let (id, procedure) = &mut *fire;
                if let Some(pixels) = procedure.advance(time_sec) {
                    glBindTexture(GL_TEXTURE_2D, *id);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                        GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                }
            }
            for (id, procedure) in &mut *self.spark_procedures.borrow_mut() {
                if self.live_spark_rng.borrow().is_some() { break; }
                let w = procedure.width() as c_int;
                let h = procedure.height() as c_int;
                if let Some(pixels) = procedure.advance(time_sec) {
                    glBindTexture(GL_TEXTURE_2D, *id);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                        GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                }
            }
            for (id, procedure) in &mut *self.water_procedures.borrow_mut() {
                if self.live_spark_rng.borrow().is_some() { break; }
                let w = procedure.width() as c_int;
                let h = procedure.height() as c_int;
                if let Some(pixels) = procedure.advance(time_sec) {
                    glBindTexture(GL_TEXTURE_2D, *id);
                    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                        GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                }
            }
            for fire_cell in [&self.blue_fire, &self.red_fire].into_iter().flatten() {
                let mut fire = fire_cell.borrow_mut();
                let (id, procedure, last_frame) = &mut *fire;
                if time_sec.is_finite() && time_sec >= 0.0 {
                    let frame = (time_sec as f64 * 25.0).floor() as u32;
                    if frame > *last_frame {
                        // Like other Sparks procedures, issue at most one update per
                        // presented frame. A late first draw must not prewarm the fire.
                        let pixels = procedure.step_ctf();
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                        *last_frame = frame;
                    }
                }
            }
        }
    }

    pub fn render(
        &self,
        camera: RenderCamera,
        time_sec: f32,
        weapon: ViewWeaponFrame,
        projectiles: &[Projectile],
        impacts: &[ImpactEffect],
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        opts: RenderOptions,
    ) {
        // Portal and main views must draw the same trajectories.
        self.advance_world_effects(time_sec);
        let RenderCamera {
            pos: cam_pos, yaw_deg, pitch_deg, width: win_w, height: win_h, fov,
        } = camera;
        let ViewWeaponFrame {
            view_axes,
            active_weapon,
            recoil_kick,
            fire_elapsed: weapon_fire_elapsed,
            release_elapsed: weapon_release_elapsed,
            switch: weapon_switch,
            hand: weapon_hand,
            gun_offset: v_gun_offset,
            shotgun_reload,
            horizontal_speed,
            signed_stride,
            muzzle_flash,
        } = weapon;
        self.last_time.set(time_sec);
        let pvs_cam_pos = if opts.lock_pvs {
            if let Some(pos) = self.locked_pvs_pos.get() {
                pos
            } else {
                self.locked_pvs_pos.set(Some(cam_pos));
                cam_pos
            }
        } else {
            self.locked_pvs_pos.set(None);
            cam_pos
        };
        let pvs_src = if opts.no_vis { None } else { self.pvs_source_leaf(pvs_cam_pos) };
        // RendOGL 2054287c drives material layers independently of scene motion.
        let material_time = opts.material_time.unwrap_or(time_sec);
        let lightmaps = opts.lightmaps && !opts.full_bright;
        // ClientUpdateAnimatedColorTable (0x1000a890) advances lightstyles at 10.0 Hz.
        let lightstyle_tick = (time_sec * 10.0).trunc() as i64;
        let style_enabled = [opts.light_styles, opts.flare_light_styles];
        if style_enabled != self.last_light_styles_opt.replace(style_enabled) {
            self.lightmaps_dirty.set(true);
        }
        if style_enabled.contains(&true) && lightstyle_tick != self.last_lightstyle_tick.get() {
            self.last_lightstyle_tick.set(lightstyle_tick);
            if self.style_atlases.is_some() {
                let has_fading_flare = opts.flare_light_styles && self.surfaces.iter().any(|surf| {
                    surf.flare.as_ref().is_some_and(|flare| {
                        flare.breakable_light_style.is_some()
                            && flare.fade_start_time > 0.0
                            && time_sec + 0.01 >= flare.fade_start_time
                            && time_sec <= flare.fade_end_time + 0.15
                    })
                });
                if has_fading_flare {
                    self.lightmaps_dirty.set(true);
                }
            }
        }
        let aspect = opts.projection_aspect.map(f64::from)
            .unwrap_or_else(|| (win_w.max(1) as f64) / (win_h.max(1) as f64));
        let fov = fov.clamp(0.01, 179.0);
        let (bob_tilt, bob_up) = if opts.third_person_player.is_none() {
            (
                (
                    opts.view_bob_pitch_roll_up[0] + opts.view_run_pitch_roll[0],
                    opts.view_bob_pitch_roll_up[1] + opts.view_run_pitch_roll[1],
                ),
                opts.view_bob_pitch_roll_up[2],
            )
        } else {
            ((0.0, 0.0), 0.0)
        };
        let eff_cam_pos = [cam_pos[0], cam_pos[1], cam_pos[2] + bob_up];
        let eff_pitch_deg = pitch_deg + bob_tilt.0;
        let eff_roll_deg = bob_tilt.1 + opts.damage_roll_deg;
        let frustum_planes = frustum_planes_world(
            eff_cam_pos, yaw_deg, eff_pitch_deg, eff_roll_deg, fov, aspect as f32,
        );
        // Environment coordinates can sample other faces' rectangles in the
        // same atlas. Keep an unseen animated rectangle at its base pixels
        // and retain its last submitted style when it leaves the view.
        for &(face, placement) in &self.animated_style_faces {
            let surf = &self.surfaces[face];
            if !opts.no_cull && surf.mover.is_none() && surf.rotator.is_none()
                && surf.wave_deform.is_none()
                && aabb_outside_frustum(&frustum_planes, surf.bounds_min, surf.bounds_max) {
                continue;
            }
            if self.placement_ticks[placement].replace(Some(lightstyle_tick)) != Some(lightstyle_tick) {
                self.lightmaps_dirty.set(true);
            }
        }
        if self.lightmaps_dirty.get() {
            if let Some(ref atlases) = self.style_atlases {
                let mut composited = vec![0u8; lightmap::RGBA_BYTES];
                let mut break_scale: HashMap<i32, f32> = HashMap::new();
                for surf in &self.surfaces {
                    if let Some(flare) = &surf.flare {
                        if let Some(style) = flare.breakable_light_style {
                            let f = flare_fade_factor(flare.fade_start_time, flare.fade_end_time, time_sec);
                            let e = break_scale.entry(style).or_insert(1.0);
                            *e *= f;
                        }
                    }
                }
                for (lm_idx, refs) in self.lightmap_style_refs.iter().enumerate() {
                    if refs.is_empty() { continue; }
                    let Some(&tex_id) = self.lightmap_ids.get(lm_idx) else { continue };
                    let Some(base) = self.base_lightmaps.get(lm_idx) else { continue };
                    if tex_id == 0 { continue; }
                    lightmap::composite_lightmap_placements(
                        base,
                        &mut composited,
                        &atlases.placements,
                        refs,
                        &atlases.images,
                        |placement, style_idx| {
                            let Some(tick) = self.placement_ticks[placement].get() else { return [0.0; 3] };
                            light_style_rgb(
                                &self.light_styles,
                                &self.animated_light_styles,
                                &break_scale,
                                style_idx,
                                tick,
                                style_enabled,
                            )
                        },
                    );
                    unsafe {
                        glBindTexture(GL_TEXTURE_2D, tex_id);
                        glTexSubImage2D(
                            GL_TEXTURE_2D,
                            0,
                            0,
                            0,
                            LIGHTMAP_SIDE as c_int,
                            LIGHTMAP_SIDE as c_int,
                            GL_RGBA,
                            GL_UNSIGNED_BYTE,
                            composited.as_ptr().cast(),
                        );
                    }
                }
            }
            self.lightmaps_dirty.set(false);
        }
        let near = f64::from(opts.z_near.max(0.1));
        let far = f64::from(opts.z_far.max(opts.z_near + 1.0));
        // A horizontal zoom of 22 degrees projects to about 12.5 vertical at 16:9.
        let top = near * (f64::from(fov) * 0.5).to_radians().tan();
        let right = top * aspect;
        let forward = camera_axes(yaw_deg, eff_pitch_deg).0;
        let far_limit = far_clip_limit(near, far);
        let far_plane = far_clip_plane(eff_cam_pos, forward, far_limit);
        let walls = if opts.no_cull { None } else {
            WallOccluders::find(&self.surfaces, eff_cam_pos, forward, near as f32,
                (near * near + right * right + top * top).sqrt() as f32, &frustum_planes)
        };
        let hidden = |surf: &LoadedSurface| !opts.no_cull
            && surf.mover.is_none() && surf.rotator.is_none() && surf.wave_deform.is_none()
            && (aabb_behind_clip_plane(far_plane, surf.bounds_min, surf.bounds_max)
                || walls.as_ref().is_some_and(|w| w.hides(surf.bounds_min, surf.bounds_max)));
        let hidden_layer = |surf: &LoadedSurface| hidden(surf)
            || (!opts.no_cull && surf.mover.is_none() && surf.rotator.is_none()
                && surf.wave_deform.is_none()
                && aabb_outside_frustum(&frustum_planes, surf.bounds_min, surf.bounds_max));
        if !opts.draw_world || opts.no_draw {
            unsafe {
                glClearColor(0.0, 0.0, 0.0, 1.0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            }
            return;
        }

        // A visible leaf may submit a spark face outside the view. Its RNG
        // draws still affect the next face. Approximate renderer registration
        // order by reverse declaration order within the shared script.
        if self.live_spark_rng.borrow().is_some() && opts.tex_procedures && !opts.no_bind_textures {
            let mut ids = Vec::new();
            for (i, textures) in &self.procedure_leaves {
                let leaf = &self.collision.leaves[*i];
                if let (Some((cluster, area)), Some(vis)) = (pvs_src, self.visibility.as_ref())
                    && (!vis.is_visible(cluster, leaf.cluster)
                        || opts.portals && !self.area_portals.areas_connected(area, leaf.area)) {
                    continue;
                }
                if !opts.no_cull && aabb_outside_frustum(&frustum_planes,
                    leaf.bounds_min.map(|x| x as f32), leaf.bounds_max.map(|x| x as f32)) { continue; }
                ids.extend_from_slice(textures);
            }
            ids.sort_unstable();
            ids.dedup();
            let bind_water = |clock, rng: &mut crate::renderer::fire::ProcedureRandom, opaque: bool| {
                let mut waters = self.water_procedures.borrow_mut();
                for group in waters.chunk_by_mut(|a, b| a.1.name == b.1.name) {
                    // The Pattern01 display layer precedes MonitorNoise;
                    // sorted liquid layers follow the opaque pass.
                    if group[0].1.name.ends_with("pattern01") != opaque { continue; }
                    if !group.iter().any(|(id, _)| ids.contains(id)) { continue; }
                    let ((id, primary), rest) = group.split_first_mut().unwrap();
                    let (w,h) = (primary.width() as c_int, primary.height() as c_int);
                    let upload = |tex, pixels: &[[u8;4]]| unsafe {
                        glBindTexture(GL_TEXTURE_2D, tex);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    };
                    if ids.contains(id) {
                        primary.bind_live(clock, rng);
                        upload(*id, primary.warp_live(None));
                    }
                    for (id, source) in rest {
                        if ids.contains(id) {
                            primary.bind_live(clock, rng);
                            upload(*id, primary.warp_live(Some(source)));
                        }
                    }
                }
            };
            if !ids.is_empty() {
                let mut fires = self.spark_procedures.borrow_mut();
                let mut visible: Vec<_> = fires.iter_mut().filter(|(id, _)| ids.contains(id)).collect();
                // Approximate the bind order observed in target/proc2. The
                // first source owns the heat, subsequent sources recolor it
                // without consuming RNG (RendOGL 200032f0).
                let mut uses = std::collections::HashMap::new();
                for (_, p) in &visible { *uses.entry(p.script_order).or_insert(0) += 1; }
                visible.sort_by(|(_, a), (_, b)| {
                    let key = |p: &crate::renderer::fire::GenericSparkFire| {
                        if p.alternate_palette { (2, p.script_order) }
                        else if uses[&p.script_order] > 1 { (1, p.script_order) }
                        else { (0, usize::MAX - p.script_order) }
                    };
                    key(a).cmp(&key(b)).then_with(|| b.source_name.cmp(&a.source_name))
                });
                let mut rng = self.live_spark_rng.borrow_mut();
                let rng = rng.as_mut().unwrap();
                let startup = self.live_spark_start.replace(false);
                // Two level-start renders each saturate the schedule. Keep
                // water and spark RNG draws interleaved across those renders.
                for (t, clock) in [(time_sec - 0.1, material_time - 0.8),
                    (time_sec - 0.05, material_time - 0.4), (time_sec, material_time)]
                    .into_iter().skip(if startup { 0 } else { 2 }) {
                    bind_water(clock, rng, true);
                    for group in visible.chunk_by_mut(|a, b| a.1.script_order == b.1.script_order) {
                        let (first, rest) = group.split_first_mut().unwrap();
                        let (id, fire) = &mut **first;
                        let (w, h) = (fire.width() as c_int, fire.height() as c_int);
                        let upload = |tex, pixels: &[u8]| unsafe {
                            glBindTexture(GL_TEXTURE_2D, tex);
                            glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                                GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                        };
                        if let Some(pixels) = fire.advance_live(t, rng) {
                            upload(*id, pixels);
                            for (tex, other) in rest {
                                if let Some(pixels) = other.apply_shared_indices(fire) {
                                    upload(*tex, pixels);
                                }
                            }
                        }
                    }
                    bind_water(clock, rng, false);
                }
            }
        }
        unsafe {
            glClearColor(opts.sky_color[0], opts.sky_color[1], opts.sky_color[2], 1.0);
            let curve_lod_bias = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_lod_bias(self.world_detail);
            let (cam_forward, cam_right, cam_up) = camera_axes(yaw_deg, pitch_deg);
            let model_basis = view_axes.map(|[forward,up]|
                [cross3(forward,up),up,forward.map(|v| -v)])
                .unwrap_or([cam_right,cam_up,cam_forward.map(|v| -v)]);
            if opts.enhanced_shadows {
                glClearStencil(0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            } else {
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
            }
            let mut stencil_shadow_volumes: Vec<StencilShadowVolume> = Vec::new();
            let mut batch_shadows = false;
            self.step_local_player_anim(time_sec, &opts);

            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            // Round once after computing the matrix. Legacy glFrustum can
            // round the input bounds to floats before dividing.
            let projection = crate::frontend::gl_backend::math::frustum(-right, right, -top, top, near, far);
            glMultMatrixf(projection.as_ptr());
            // BeginViewDepthAndClear (200563b0) reserves the upper half
            // for portal views. This affects nearly coplanar water edges.
            let split_depth = opts.portals && self.surfaces.iter().any(|s| {
                s.is_portal_surface() && s.mover.is_none() && s.rotator.is_none()
                    && !s.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                    && (opts.no_cull || !aabb_outside_frustum(&frustum_planes, s.bounds_min, s.bounds_max))
                    && s.vertices.first().is_some_and(|v| opts.no_vis ||
                        self.surface_pvs_visible_from_leaf(pvs_src, s, v.normal, None, [0.; 3], time_sec, opts.portals))
            });
            if split_depth { crate::frontend::gl_backend::glDepthRange(0.0, 0.5); }

            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();
            // Exact SLV Z-up to GL Y-up basis. A trig rotation leaves
            // a residual cosine that perturbs interpolated texcoords.
            const Z_UP_TO_Y_UP: [f32; 16] = [
                1.0, 0.0,  0.0, 0.0,
                0.0, 0.0, -1.0, 0.0,
                0.0, 1.0,  0.0, 0.0,
                0.0, 0.0,  0.0, 1.0,
            ];
            let captured_view = view_axes.map(|_| stored_view_matrix(model_basis, eff_cam_pos));
            if let Some(view) = captured_view {
                glMultMatrixf(view.as_ptr());
            } else {
                glRotatef(eff_roll_deg, 0.0, 0.0, 1.0);
                glRotatef(eff_pitch_deg, 1.0, 0.0, 0.0);
                glRotatef(-yaw_deg, 0.0, 1.0, 0.0);
                glMultMatrixf(Z_UP_TO_Y_UP.as_ptr());
                glTranslatef(-eff_cam_pos[0], -eff_cam_pos[1], -eff_cam_pos[2]);
            }

            glEnable(GL_DEPTH_TEST);
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            if opts.sky_texture && let Some(sky) = self.sky.as_ref().filter(|_|
                opts.sky_always || self.surfaces.iter().any(|s| s.blend == SurfaceBlend::Sky)) {
                glDisable(GL_DEPTH_TEST);
                glDepthMask(0);
                draw_sky_preview(sky, time_sec, opts.sky_rend_type, cam_pos,
                    (!opts.no_cull).then_some(&frustum_planes));
                if !self.sky_planets.is_empty() {
                    glEnable(GL_BLEND);
                    for planet in &self.sky_planets {
                        draw_poly_blend_instance(planet, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                    glDisable(GL_BLEND);
                }
                glEnable(GL_DEPTH_TEST);
                glDepthMask(1);
                // Sky is a far background. A sky face inside the BSP must
                // still allow opaque geometry behind the face to draw.
            }

            // Pass 1+1a+1b+2: Opaque/cutout surfaces rendered atomically per surface
            // (base, additive/extra wall layers, fog, decal, static lightmap).
            // Keeping the lightmap multiply inside the same per-surface loop ensures
            // coplanar overlapping BSP faces (e.g. dem.slv surfaces 3447 & 3482 on
            // y=-1344) overwrite each other as base*lm rather than double-multiplying
            // the framebuffer lightmap into black moire artifacts.
            let modern_single_pass_lm = supports_single_pass_lightmaps();
            let mut batched_opaque: Vec<(u8, u32, u32, usize)> = if modern_single_pass_lm {
                Vec::with_capacity(self.surfaces.len())
            } else {
                Vec::new()
            };
            // (cull_mode, env_tex_id, lightmap_id, surf_idx, layer_idx)
            let mut batched_env: Vec<(u8, u32, u32, usize, usize)> = if modern_single_pass_lm {
                Vec::with_capacity(self.surfaces.len())
            } else {
                Vec::new()
            };
            // (cull_mode, blend_kind, wall_tex_id, lightmap_id, surf_idx, layer_idx)
            let mut batched_add_wall: Vec<(u8, u8, u32, u32, usize, usize)> = if modern_single_pass_lm {
                Vec::with_capacity(256)
            } else {
                Vec::new()
            };
            for (surf_idx, surf) in self.surfaces.iter().enumerate() {
                if surf.is_portal_surface()
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                {
                    continue;
                }
                if !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) {
                    continue;
                }
                if !opts.no_cull
                    && surf.mover.is_none()
                    && surf.rotator.is_none()
                    && aabb_outside_frustum(&frustum_planes, surf.bounds_min, surf.bounds_max)
                {
                    continue;
                }
                let texture_id = surf.texture_at(material_time);
                self.advance_surface_procedural_texture(surf, texture_id, pvs_src, time_sec, &opts);
                if hidden(surf) {
                    continue;
                }
                let has_extra = !surf.additive_env_layers.is_empty() || !surf.extra_wall_layers.is_empty();
                let has_decal = surf.decal_texture_id != 0;
                let has_lightmap = lightmaps && surf.lightmap_id != 0;
                // A leading $lightmap modulates the diffuse base. Subsequent
                // alpha overlays blend into that result with their own colors.
                let late_alpha = has_lightmap && !surf.extra_wall_layers.is_empty()
                    && surf.extra_wall_layers.iter().all(|l| l.after_lightmap && matches!(
                        l.blend, crate::renderer::formats::resource::WallEffectBlend::Alpha(_)));
                let extra_batchable = !has_extra || !(opts.show_fog && surf.fog.is_some());
                // Alpha-tested grates need the separate depth-equal lightmap
                // pass. Inline modulation changes RGB rounding in shaded texels.
                let use_inline_lm = modern_single_pass_lm
                    && surf.blend == SurfaceBlend::Opaque
                    && has_lightmap
                    && !has_decal
                    && texture_id != 0
                    && !opts.no_bind_textures;
                if use_inline_lm
                    && extra_batchable
                    && surf.mover.is_none()
                    && surf.rotator.is_none()
                {
                    let lm_id = surf.lightmap_id;
                    batched_opaque.push((surf.cull_mode, texture_id, lm_id, surf_idx));
                    for (li, layer) in surf.additive_env_layers.iter().enumerate() {
                        if layer.texture_id != 0 {
                            batched_env.push((surf.cull_mode, layer.texture_id, lm_id, surf_idx, li));
                        }
                    }
                    for (li, layer) in surf.extra_wall_layers.iter().enumerate() {
                        let tex_id = layer.texture_at(material_time);
                        if tex_id != 0 {
                            use crate::renderer::formats::resource::WallEffectBlend;
                            let bk = match layer.blend {
                                WallEffectBlend::Additive => 0,
                                WallEffectBlend::AdditiveAlpha => 1,
                                WallEffectBlend::Alpha(_) | WallEffectBlend::VertDecay(_) => 2,
                                WallEffectBlend::Opaque => 3,
                                WallEffectBlend::DstColorSrcAlpha => 4,
                            };
                            let layer_lm = if late_alpha { 0 } else { lm_id };
                            batched_add_wall.push((surf.cull_mode, bk, tex_id, layer_lm, surf_idx, li));
                        }
                    }
                    continue;
                }
                let use_inline_lm = use_inline_lm && !has_extra;
                apply_cull_mode(surf.cull_mode);
                let is_cutout = matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0;
                if is_cutout {
                    glEnable(GL_ALPHA_TEST);
                    // GE128 splits byte values 127 and 128. Comparing at the
                    // midpoint keeps interpolated alpha 128 from rounding out.
                    glAlphaFunc(GL_GEQUAL, 0.5);
                } else {
                    glDisable(GL_ALPHA_TEST);
                }
                if texture_id != 0 && !opts.no_bind_textures {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, texture_id);
                    glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
                } else {
                    glDisable(GL_TEXTURE_2D);
                    glColor4f(0.45, 0.45, 0.50, 1.0);
                }
                if modern_single_pass_lm {
                    set_lightmap_texture(if use_inline_lm { surf.lightmap_id } else { 0 });
                }
                glPushMatrix();
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                let surf_rot = surf.rotator.and_then(|i| self.rotators.get(i));
                if let Some(rot) = surf_rot {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                draw_surface_animated_base(surf, &lod_indices, cam_pos, surf_rot, time_sec, &opts, None);

                if !use_inline_lm && (has_extra || has_decal || has_lightmap) {
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    glDepthFunc(GL_EQUAL);
                    if !surf.additive_env_layers.is_empty() {
                        self.draw_additive_env_layers(surf, &lod_indices, cam_pos, time_sec, material_time);
                    }
                    let draw_layers_and_fog = || {
                        if !surf.extra_wall_layers.is_empty() {
                            draw_extra_wall_layers(
                                surf,
                                &lod_indices,
                                cam_pos,
                                surf_rot,
                                time_sec,
                                &opts,
                            );
                        }
                        if opts.show_fog
                            && let Some(fog) = surf.fog
                            && surf.mover.is_none()
                            && surf.rotator.is_none()
                        {
                            glDisable(GL_TEXTURE_2D);
                            draw_surface_fog_pass(
                                surf,
                                fog,
                                &lod_indices,
                                cam_pos,
                                cam_forward,
                                self.fog_texture,
                                opts.two_part_fog,
                                opts.fog_quality_high,
                                material_time,
                            );
                            glEnable(GL_TEXTURE_2D);
                        }
                    };
                    if has_extra && !late_alpha { draw_layers_and_fog(); }
                    if has_decal {
                        // Alpha-blended regular-UV decal overlay drawn over opaque base
                        // + additive environment layers before lightmap modulation.
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        glEnable(GL_TEXTURE_2D);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBindTexture(GL_TEXTURE_2D, surf.decal_texture_id);
                        draw_surface_animated_base(surf, &lod_indices, cam_pos, surf_rot, time_sec, &opts, None);
                    }
                    if has_lightmap {
                        // Static lightmap modulated over this surface's base pass only.
                        glBlendFunc(GL_DST_COLOR, GL_ZERO);
                        glEnable(GL_TEXTURE_2D);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
                        glBegin(GL_TRIANGLES);
                        for &idx in lod_indices.as_ref() {
                            let v = &surf.vertices[idx as usize];
                            let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, &opts);
                            glTexCoord2f(v.lightmap_uv[0], v.lightmap_uv[1]);
                            glVertex3f(pos[0], pos[1], pos[2]);
                        }
                        glEnd();
                    }
                    if late_alpha { draw_layers_and_fog(); }
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
                glPopMatrix();
            }
            if !batched_opaque.is_empty() {
                // Sort static single-pass opaque surfaces by (cull_mode, texture, lightmap) so
                // the modern backend merges them into tens of draw calls instead of thousands.
                batched_opaque.sort_by_key(|&(cull, tex, lm, _)| (cull, tex, lm));
                glDisable(GL_ALPHA_TEST);
                glEnable(GL_TEXTURE_2D);
                for &(cull, texture_id, lightmap_id, surf_idx) in &batched_opaque {
                    let surf = &self.surfaces[surf_idx];
                    apply_cull_mode(cull);
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    draw_surface_animated_base(surf, &lod_indices, cam_pos, None, time_sec, &opts, Some((texture_id, lightmap_id)));
                }
            }
            if !batched_env.is_empty() {
                // Distributive additive env layers: (D + E) * L = D * L + E * L.
                batched_env.sort_by_key(|&(cull, tex, lm, _, _)| (cull, tex, lm));
                glDisable(GL_ALPHA_TEST);
                glEnable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE, GL_ONE);
                glDepthMask(0);
                glDepthFunc(GL_EQUAL);
                for &(cull, env_tex, lm_id, surf_idx, li) in &batched_env {
                    let surf = &self.surfaces[surf_idx];
                    let layer = &surf.additive_env_layers[li];
                    apply_cull_mode(cull);
                    glBindTexture(GL_TEXTURE_2D, env_tex);
                    set_lightmap_texture(lm_id);
                    let su = layer.scroll[0] * material_time;
                    let sv = layer.scroll[1] * material_time;
                    let du = su - su.ceil();
                    let dv = sv - sv.ceil();
                    glColor4f(layer.alpha, layer.alpha, layer.alpha, 1.0);
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    glBegin(GL_TRIANGLES);
                    for triangle in lod_indices.chunks_exact(3) {
                        let vertices = [
                            &surf.vertices[triangle[0] as usize],
                            &surf.vertices[triangle[1] as usize],
                            &surf.vertices[triangle[2] as usize],
                        ];
                        let coords = vertices.map(|v| {
                            let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                                v.position, v.normal, cam_pos, layer.scale)?;
                            let uv = crate::renderer::formats::slv_geometry::rotate_uv(
                                uv, layer.rotate_deg_per_sec, material_time);
                            Some([uv[0] + du, uv[1] + dv])
                        });
                        if let [Some(a), Some(b), Some(c)] = coords {
                            for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                                glTexCoord2f(uv[0], uv[1]);
                                glTexCoord2fLightmap(v.lightmap_uv[0], v.lightmap_uv[1]);
                                glVertex3f(v.position[0], v.position[1], v.position[2]);
                            }
                        }
                    }
                    glEnd();
                }
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
            if !batched_add_wall.is_empty() {
                use crate::renderer::formats::resource::{ShaderColorMode, TexGenMode, WallEffectBlend};
                batched_add_wall.sort_by_key(|&(cull, bk, tex, lm, _, li)| (li, cull, bk, tex, lm));
                glDisable(GL_ALPHA_TEST);
                glEnable(GL_TEXTURE_2D);
                glDepthMask(0);
                glDepthFunc(GL_EQUAL);
                let mut mv = [0.0f32; 16];
                glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
                for &(cull, bk, tex_id, lm_id, surf_idx, li) in &batched_add_wall {
                    let surf = &self.surfaces[surf_idx];
                    let layer = &surf.extra_wall_layers[li];
                    apply_cull_mode(cull);
                    match bk {
                        4 => {
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_DST_COLOR, GL_SRC_ALPHA);
                        }
                        0 => {
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_ONE, GL_ONE);
                        }
                        1 => {
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                        }
                        2 => {
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        }
                        _ => {
                            glDisable(GL_BLEND);
                        }
                    }
                    glBindTexture(GL_TEXTURE_2D, tex_id);
                    set_lightmap_texture(lm_id);
                    let base_rgb = match layer.rgb_mode {
                        ShaderColorMode::Wave(w) => {
                            let c = w.eval(material_time).clamp(0.0, 1.0);
                            [c, c, c]
                        }
                        ShaderColorMode::Fixed | ShaderColorMode::Entity => {
                            [layer.tint[0], layer.tint[1], layer.tint[2]]
                        }
                        ShaderColorMode::OneMinusEntity => {
                            [1.0 - layer.tint[0], 1.0 - layer.tint[1], 1.0 - layer.tint[2]]
                        }
                        _ => [1.0, 1.0, 1.0],
                    };
                    let base_alpha = match layer.alpha_mode {
                        ShaderColorMode::Wave(w) => w.eval(material_time).clamp(0.0, 1.0),
                        ShaderColorMode::Fixed | ShaderColorMode::Entity => layer.tint[3],
                        ShaderColorMode::OneMinusEntity => 1.0 - layer.tint[3],
                        _ => layer.tint[3],
                    };
                    let vert_decay = match layer.blend {
                        WallEffectBlend::VertDecay(decay) => Some(decay),
                        _ => None,
                    };
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    let decay_max_z = if vert_decay.is_some() {
                        lod_indices
                            .iter()
                            .map(|&idx| surf.vertices[idx as usize].position[2])
                            .fold(-99999.0f32, f32::max)
                    } else {
                        0.0
                    };
                    glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
                    let tc = LayerUv::prepare(&layer.tc_mods, material_time);
                    glBegin(GL_TRIANGLES);
                    for &idx in lod_indices.iter() {
                        let v = &surf.vertices[idx as usize];
                        let mut uv = match layer.tex_gen {
                            TexGenMode::Base => v.texture_uv,
                            TexGenMode::Environment => {
                                crate::renderer::formats::slv_geometry::environment_texture_uv(
                                    v.position,
                                    v.normal,
                                    cam_pos,
                                    [1.0, 1.0],
                                )
                                .unwrap_or(v.texture_uv)
                            }
                            TexGenMode::SphereMap => [
                                (v.normal[0] * mv[0] + v.normal[1] * mv[4] + v.normal[2] * mv[8] + 1.0) * 0.5,
                                (1.0 - (v.normal[0] * mv[1] + v.normal[1] * mv[5] + v.normal[2] * mv[9])) * 0.5,
                            ],
                            TexGenMode::SphereMapEnvironment => {
                                [(v.normal[0] + 1.0) * 0.5, (v.normal[1] + 1.0) * 0.5]
                            }
                        };
                        if !layer.tc_mods.is_empty() {
                            uv = tc.apply(uv, v.position);
                        }
                        let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, &opts);
                        if let Some(decay) = vert_decay {
                            let a = crate::renderer::formats::resource::vert_decay_alpha(decay, decay_max_z, pos[2])
                                .map_or(base_alpha, |u| f32::from(u) / 255.0);
                            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], a);
                        }
                        glTexCoord2f(uv[0], uv[1]);
                        glTexCoord2fLightmap(v.lightmap_uv[0], v.lightmap_uv[1]);
                        glVertex3f(pos[0], pos[1], pos[2]);
                    }
                    glEnd();
                }
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
            if modern_single_pass_lm {
                set_lightmap_texture(0);
            }
            glDisable(GL_CULL_FACE);
            glDisable(GL_ALPHA_TEST);
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // Debug render overlays: r_ShowLines (DrawMeshUntexturedWhite 0x200723b0) and
            // r_ShowNormals (DrawMeshNormalLines 0x20072510).
            if opts.show_lines || opts.show_normals {
                glDisable(GL_BLEND);
                glDisable(GL_TEXTURE_2D);
                glDepthMask(0);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                for surf in &self.surfaces {
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                    {
                        continue;
                    }
                    glPushMatrix();
                    if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                        let t = lift.translation();
                        glTranslatef(t[0], t[1], t[2]);
                    }
                    if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                        glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                        glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    }
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    if opts.show_lines {
                        glBegin(GL_LINES);
                        for tri in lod_indices.as_ref().chunks_exact(3) {
                            let p0 = surf.vertices[tri[0] as usize].position;
                            let p1 = surf.vertices[tri[1] as usize].position;
                            let p2 = surf.vertices[tri[2] as usize].position;
                            glVertex3f(p0[0], p0[1], p0[2]); glVertex3f(p1[0], p1[1], p1[2]);
                            glVertex3f(p1[0], p1[1], p1[2]); glVertex3f(p2[0], p2[1], p2[2]);
                            glVertex3f(p2[0], p2[1], p2[2]); glVertex3f(p0[0], p0[1], p0[2]);
                        }
                        glEnd();
                    }
                    if opts.show_normals {
                        glBegin(GL_LINES);
                        for v in &surf.vertices {
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                            glVertex3f(
                                v.position[0] + v.normal[0],
                                v.position[1] + v.normal[1],
                                v.position[2] + v.normal[2],
                            );
                        }
                        glEnd();
                    }
                    glPopMatrix();
                }
                glEnable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
            }

            // Camera-dependent environment layers are drawn after the base
            // lightmap. Equal depth keeps them on their opaque base surfaces.
            glEnable(GL_TEXTURE_2D);
            glEnable(GL_BLEND);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            for &index in &self.overlay_surfaces {
                let surf = &self.surfaces[index];
                if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                    continue;
                }
                let Some(overlay) = surf.overlay else { continue };
                if hidden_layer(surf) { continue; }
                let lift = surf.mover.and_then(|i| self.lifts.get(i));
                let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                let mut eye = cam_pos;
                if let Some(lift) = lift {
                    for i in 0..3 {
                        eye[i] -= lift.displacement()[i];
                    }
                }
                if let Some(rot) = rot {
                    eye = rot.local_point(eye, time_sec);
                }
                glBlendFunc(if overlay.additive { GL_ONE } else { GL_SRC_ALPHA },
                    if overlay.additive { GL_ONE } else { GL_ONE_MINUS_SRC_ALPHA });
                glBindTexture(GL_TEXTURE_2D, overlay.texture_id);
                glColor4f(1.0, 1.0, 1.0, overlay.alpha);
                glPushMatrix();
                if let Some(lift) = lift {
                    let [x, y, z] = lift.displacement();
                    glTranslatef(x, y, z);
                }
                if let Some(rot) = rot {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                glBegin(GL_TRIANGLES);
                for triangle in surf.indices.chunks_exact(3) {
                    let vertices = [ &surf.vertices[triangle[0] as usize],
                        &surf.vertices[triangle[1] as usize], &surf.vertices[triangle[2] as usize] ];
                    let positions = vertices.map(|v|
                        wave_deformed_position_scaled(v, surf.wave_deform, time_sec, &opts));
                    let coords = [0, 1, 2].map(|i|
                        overlay_uv(overlay, positions[i], vertices[i].normal, eye, time_sec));
                    if let [Some(a), Some(b), Some(c)] = coords {
                        for (pos, uv) in positions.into_iter().zip([a, b, c]) {
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(pos[0], pos[1], pos[2]);
                        }
                    }
                }
                glEnd();
                glPopMatrix();
            }
            glDisable(GL_CULL_FACE);
            glDepthFunc(GL_LEQUAL);

            // Debug render overlays: r_ShowLines (DrawMeshUntexturedWhite 0x200723b0) and
            // r_ShowNormals (DrawMeshNormalLines 0x20072510).
            if opts.show_lines || opts.show_normals {
                glDisable(GL_BLEND);
                glDisable(GL_TEXTURE_2D);
                glDepthMask(0);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                for surf in &self.surfaces {
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                    {
                        continue;
                    }
                    glPushMatrix();
                    if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                        let t = lift.translation();
                        glTranslatef(t[0], t[1], t[2]);
                    }
                    if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                        glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                        glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    }
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    if opts.show_lines {
                        glBegin(GL_LINES);
                        for tri in lod_indices.as_ref().chunks_exact(3) {
                            let p0 = surf.vertices[tri[0] as usize].position;
                            let p1 = surf.vertices[tri[1] as usize].position;
                            let p2 = surf.vertices[tri[2] as usize].position;
                            glVertex3f(p0[0], p0[1], p0[2]); glVertex3f(p1[0], p1[1], p1[2]);
                            glVertex3f(p1[0], p1[1], p1[2]); glVertex3f(p2[0], p2[1], p2[2]);
                            glVertex3f(p2[0], p2[1], p2[2]); glVertex3f(p0[0], p0[1], p0[2]);
                        }
                        glEnd();
                    }
                    if opts.show_normals {
                        glBegin(GL_LINES);
                        for v in &surf.vertices {
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                            glVertex3f(
                                v.position[0] + v.normal[0],
                                v.position[1] + v.normal[1],
                                v.position[2] + v.normal[2],
                            );
                        }
                        glEnd();
                    }
                    glPopMatrix();
                }
                glEnable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
            }

            // Live mirror/portal reflection pass after Pass 1+2 so walls occlude mirror pixels.
            if opts.portals {
                let portal_ctx = PortalRenderCtx {
                    far_limit,
                    walls,
                    far_plane,
                    opts: &opts,
                    cam_pos,
                    cam_forward,
                    pvs_cam_pos,
                    time_sec,
                    lightmaps,
                    curve_lod_bias,
                    projectiles,
                    impacts,
                };
                self.render_portal_surfaces_recursive(
                    &portal_ctx,
                    0,
                    None,
                    Some(&frustum_planes),
                );
            }
            glDepthMask(1);
            glDisable(GL_BLEND);
            glEnable(GL_TEXTURE_2D);

            // FogN52's static world geometry receives a white fog overlay.
            // Detail microtextures matching RendOGL RenderDynamicLightPassesForCurrentMesh (0x20073628)
            // + SetTextureEnvironmentModeCached(5, 0) (0x20080c80, GL_COMBINE4_NV 0x8503):
            // Primary color 0x007f7f7f, detail UV on unit 0 and Lens/dot_r on unit 1.
            // Each layer scales radius by 0.25x and UV scale by 4.0x.
            if opts.detail_textures && opts.detail_nums > 0 && opts.detail_distance > 0.0
                && self.detail_mask != 0 && set_detail_mask(self.detail_mask)
            {
                glEnable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glBlendFunc(GL_DST_COLOR, GL_SRC_COLOR);
                glDepthFunc(GL_EQUAL);
                glDepthMask(0);
                glColor4f(127.0 / 255.0, 127.0 / 255.0, 127.0 / 255.0, 0.0);
                // 20073ce0/20074260 run detail after the last stage. 20073200
                // reads UV set 0 in place, including the chrome layer's TexGen.
                let detail_uv = |surf: &LoadedSurface, v: &crate::renderer::formats::slv_geometry::Vertex, pos, eye| {
                    surf.overlay.and_then(|o| overlay_uv(o, pos, v.normal, eye, time_sec))
                        .unwrap_or(v.texture_uv)
                };
                let mut layer_dist = opts.detail_distance;
                let mut layer_scale = opts.detail_scale;
                let mut detail_batch: Vec<(u32, usize)> = Vec::new();
                for _layer in 0..opts.detail_nums.min(8) {
                    let inv_dist = 1.0 / layer_dist;
                    detail_batch.clear();
                    for &surf_idx in &self.detail_surfaces {
                        let surf = &self.surfaces[surf_idx];
                        if hidden(surf)
                            || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        {
                            continue;
                        }
                        let lift = surf.mover.and_then(|i| self.lifts.get(i));
                        let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                        if lift.is_none() && rot.is_none() {
                            if !opts.no_cull
                                && aabb_outside_frustum(&frustum_planes, surf.bounds_min, surf.bounds_max)
                            {
                                continue;
                            }
                            if surf.bounds_max[0] < cam_pos[0] - layer_dist * 0.5
                                || surf.bounds_min[0] > cam_pos[0] + layer_dist * 0.5
                                || surf.bounds_max[1] < cam_pos[1] - layer_dist * 0.5
                                || surf.bounds_min[1] > cam_pos[1] + layer_dist * 0.5
                            {
                                continue;
                            }
                            detail_batch.push((surf.detail_texture_id, surf_idx));
                            continue;
                        }
                        let mut local_cam = cam_pos;
                        if let Some(lift) = lift {
                            for i in 0..3 { local_cam[i] -= lift.displacement()[i]; }
                        }
                        if let Some(rot) = rot {
                            local_cam = rot.local_point(local_cam, time_sec);
                        }
                        let outcode = |p: [f32; 3]| -> u8 {
                            let s = (local_cam[0] - p[0]) * inv_dist + 0.5;
                            let t = (local_cam[1] - p[1]) * inv_dist + 0.5;
                            let mut code = 0u8;
                            if s < 0.0 { code |= 1; } else if s > 1.0 { code |= 2; }
                            if t < 0.0 { code |= 4; } else if t > 1.0 { code |= 8; }
                            code
                        };
                        let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                        let any_visible = lod_indices.chunks_exact(3).any(|tri| {
                            let c0 = outcode(surf.vertices[tri[0] as usize].position);
                            let c1 = outcode(surf.vertices[tri[1] as usize].position);
                            let c2 = outcode(surf.vertices[tri[2] as usize].position);
                            (c0 & c1 & c2) == 0
                        });
                        if !any_visible {
                            continue;
                        }
                        glBindTexture(GL_TEXTURE_2D, surf.detail_texture_id);
                        glPushMatrix();
                        if let Some(lift) = lift {
                            let [x, y, z] = lift.displacement();
                            glTranslatef(x, y, z);
                        }
                        if let Some(rot) = rot {
                            glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                            glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                        }
                        glBegin(GL_TRIANGLES);
                        for tri in lod_indices.chunks_exact(3) {
                            let verts = [
                                &surf.vertices[tri[0] as usize],
                                &surf.vertices[tri[1] as usize],
                                &surf.vertices[tri[2] as usize],
                            ];
                            let c0 = outcode(verts[0].position);
                            let c1 = outcode(verts[1].position);
                            let c2 = outcode(verts[2].position);
                            if (c0 & c1 & c2) != 0 {
                                continue;
                            }
                            for v in verts {
                                let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, &opts);
                                let dx = local_cam[0] - pos[0];
                                let dy = local_cam[1] - pos[1];
                                detail_mask_uv(dx * inv_dist + 0.5, dy * inv_dist + 0.5);
                                let uv = detail_uv(surf, v, pos, local_cam);
                                glTexCoord2f(uv[0] * layer_scale, uv[1] * layer_scale);
                                glVertex3f(pos[0], pos[1], pos[2]);
                            }
                        }
                        glEnd();
                        glPopMatrix();
                    }
                    if !detail_batch.is_empty() {
                        detail_batch.sort_by_key(|&(tex, _)| tex);
                        let outcode = |p: [f32; 3]| -> u8 {
                            let s = (cam_pos[0] - p[0]) * inv_dist + 0.5;
                            let t = (cam_pos[1] - p[1]) * inv_dist + 0.5;
                            let mut code = 0u8;
                            if s < 0.0 { code |= 1; } else if s > 1.0 { code |= 2; }
                            if t < 0.0 { code |= 4; } else if t > 1.0 { code |= 8; }
                            code
                        };
                        for &(detail_tex, surf_idx) in &detail_batch {
                            let surf = &self.surfaces[surf_idx];
                            let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                            let any_visible = lod_indices.chunks_exact(3).any(|tri| {
                                let c0 = outcode(surf.vertices[tri[0] as usize].position);
                                let c1 = outcode(surf.vertices[tri[1] as usize].position);
                                let c2 = outcode(surf.vertices[tri[2] as usize].position);
                                (c0 & c1 & c2) == 0
                            });
                            if !any_visible {
                                continue;
                            }
                            glBindTexture(GL_TEXTURE_2D, detail_tex);
                            glBegin(GL_TRIANGLES);
                            for tri in lod_indices.chunks_exact(3) {
                                let verts = [
                                    &surf.vertices[tri[0] as usize],
                                    &surf.vertices[tri[1] as usize],
                                    &surf.vertices[tri[2] as usize],
                                ];
                                let c0 = outcode(verts[0].position);
                                let c1 = outcode(verts[1].position);
                                let c2 = outcode(verts[2].position);
                                if (c0 & c1 & c2) != 0 {
                                    continue;
                                }
                                for v in verts {
                                    let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, &opts);
                                    let dx = cam_pos[0] - pos[0];
                                    let dy = cam_pos[1] - pos[1];
                                    detail_mask_uv(dx * inv_dist + 0.5, dy * inv_dist + 0.5);
                                    let uv = detail_uv(surf, v, pos, cam_pos);
                                    glTexCoord2f(uv[0] * layer_scale, uv[1] * layer_scale);
                                    glVertex3f(pos[0], pos[1], pos[2]);
                                }
                            }
                            glEnd();
                        }
                    }
                    layer_dist *= 0.25;
                    layer_scale *= 4.0;
                }
                set_detail_mask(0);
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
                glColor4f(1.0, 1.0, 1.0, 1.0);
            }

            // Moving models remain separate.
            // BSP SFog volume overlay pass (FogN52, FogN02, FogLavaGreen01, etc.).
            if opts.show_fog {
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                glDepthFunc(GL_EQUAL);
                glDepthMask(0);
                for &index in &self.fog_equal {
                    let surf = &self.surfaces[index];
                    if hidden_layer(surf) { continue; }
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                        continue;
                    }
                    let Some(fog) = surf.fog else { continue };
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    draw_surface_fog_pass(
                        surf,
                        fog,
                        &lod_indices,
                        cam_pos,
                        cam_forward,
                        self.fog_texture,
                        opts.two_part_fog,
                        opts.fog_quality_high,
                        material_time,
                    );
                }
                // Standalone FogOnly brush faces (e.g. FogOrange in halls.slv pit):
                // in RendOGL LoadBspSurfaces (0x20010d30) + BeginEffectorRenderBuffersWithLightmap
                // (0x2006fbc0) these have 0 base layers and render only the appended fog pass.
                glDepthFunc(GL_LEQUAL);
                for &index in &self.fog_only {
                    let surf = &self.surfaces[index];
                    if hidden_layer(surf) { continue; }
                    let Some(fog) = surf.fog else { continue };
                    apply_cull_mode(surf.cull_mode);
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    draw_surface_fog_pass(
                        surf,
                        fog,
                        &lod_indices,
                        cam_pos,
                        cam_forward,
                        self.fog_texture,
                        opts.two_part_fog,
                        opts.fog_quality_high,
                        material_time,
                    );
                }
                glEnable(GL_TEXTURE_2D);
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }

            let ctf_visuals = ctf.map(|c| self.ctf_flag_visuals(c, time_sec));
            let dlights: Vec<([f32; 3], f32, [f32; 3])> = if opts.dynamic_lights {
                let mut list: Vec<([f32; 3], f32, [f32; 3])> = {
                    let sprays = self.particle_sprays.borrow();
                    sprays.iter().filter_map(|s| {
                        let start = s.dlight_start_time?;
                        if s.finished() { return None; }
                        let radius = (1.0 - (time_sec - start).max(0.0) * 0.25) * 200.0;
                        (radius > 0.0).then_some((s.emitter_origin, radius, [1.0, 1.0, 1.0]))
                    }).collect()
                };
                if let Some(visuals) = &ctf_visuals {
                    for visual in visuals {
                        if let Some(dl) = visual.dlight {
                            list.push(dl);
                        }
                    }
                }
                if opts.domination_active {
                    for pt in &self.dom_points {
                        if pt.owner_team == 1 {
                            list.push((pt.origin, 300.0, [16.0 / 255.0, 16.0 / 255.0, 1.0]));
                        } else if pt.owner_team == 2 {
                            list.push((pt.origin, 300.0, [1.0, 16.0 / 255.0, 16.0 / 255.0]));
                        }
                    }
                }
                for proj in projectiles {
                    // ClientInitializeWeaponMediaEntry (0x10016c80): HyperBlaster (6) has
                    // flProjectile_light_radius = 0.0.
                    let dl = match proj.weapon_idx {
                        3 => Some((proj.pos, 300.0, [1.0, 0.498_039, 0.0])),
                        5 => Some((proj.pos, 200.0, [1.0, 0.75, 0.0])),
                        8 => Some((proj.pos, 500.0, [0.0, 0.4, 1.0])),
                        _ => None,
                    };
                    if let Some(dl) = dl {
                        list.push(dl);
                    }
                }
                let muzzle_flash_color = |weapon: usize| match weapon {
                    0 | 1 | 2 | 4 => [0.988_235, 0.988_235, 0.988_235],
                    3 => [1.0, 0.498_039, 0.0],
                    5..=8 => [1.0, 0.75, 0.0],
                    _ => [1.0, 0.9, 0.7],
                };
                if opts.show_weapon && (muzzle_flash || weapon_fire_elapsed.is_some_and(|e| e <= 0.02)) {
                    let muzzle_col = muzzle_flash_color(active_weapon);
                    let (fwd, right, up) = (cam_forward, cam_right, cam_up);
                    let hand_sign = match weapon_hand { 1 => -1.0, 2 => 0.0, _ => 1.0 };
                    let mpos = [
                        cam_pos[0] + fwd[0] * 16.0 + right[0] * (6.0 * hand_sign) + up[0] * -4.0,
                        cam_pos[1] + fwd[1] * 16.0 + right[1] * (6.0 * hand_sign) + up[1] * -4.0,
                        cam_pos[2] + fwd[2] * 16.0 + right[2] * (6.0 * hand_sign) + up[2] * -4.0,
                    ];
                    let pulse = ((time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
                    list.push((mpos, pulse, muzzle_col));
                }
                let local_carrying_flag = (opts.player_powerup_bits & (0x4 | 0x8)) != 0
                    || ctf_visuals.as_ref().is_some_and(|v| {
                        v.iter().any(|f| f.dlight.is_some() && !f.visible_in_first_person)
                    });
                if !local_carrying_flag && (opts.player_powerup_bits & (0x40 | 0x80 | 0x100)) != 0 {
                    // `ClientEmitPlayerFlagTrailEffects` (0x1000efe0): flags (0x8/0x4) take priority over
                    // powerups (0x40 Fatality > 0x80 Boomer > 0x100 Protector) and return early.
                    let col = if (opts.player_powerup_bits & 0x40) != 0 {
                        [0.4, 0.93, 0.91]
                    } else if (opts.player_powerup_bits & 0x80) != 0 {
                        [0.95, 0.82, 0.35]
                    } else {
                        [0.3, 0.92, 0.45]
                    };
                    let radius = 200.0 + ((time_sec * 1000.0) as u32 & 0x1f) as f32;
                    let origin = [cam_pos[0], cam_pos[1], cam_pos[2] - PLAYER_EYE_HEIGHT + 25.0];
                    list.push((origin, radius, col));
                }
                // ClientQueueWeaponModelAndEffect (100149b0) adds a light for
                // the predicted player's view weapon. Remote players instead
                // toggle the flash faces on their attached weapon (10011650).
                // CClientGame::ClientAddDynamicLight (0x100078a0) caps active dlights at 32.
                list.truncate(32);
                list
            } else {
                Vec::new()
            };
            let draw_loaded_flag = |model: &LoadedFlagModel, origin: [f32; 3], yaw: f32| {
                // `EQU.ses` CTF_blueflag / CTF_redflag / DOM_*mark:
                //   Layer 0: Map = $whiteimage, RGBGen 'Fixed' (r g b), AlphaGen 'Fixed' = 1
                //   Layer 1: Map = env/chrome, TexGen = SphereMapEnvironment,
                //            Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA', AlphaGen 'Fixed' (0.2)
                // `GenerateShaderStageVertexColors` (0x2004a2d0) case 0xb outputs `fixed_rgba`
                // directly with no light-grid or dynamic-light shading.
                glPushMatrix();
                glTranslatef(origin[0], origin[1], origin[2]);
                glRotatef(yaw, 0.0, 0.0, 1.0);
                // Layer 0 (`EQU.ses`): Map = $whiteimage, RGBGen 'Fixed', AlphaGen 'Fixed' = 1
                glDisable(GL_TEXTURE_2D);
                glColor4f(model.color[0], model.color[1], model.color[2], model.color[3]);
                glBegin(GL_TRIANGLES);
                for (verts, _) in &model.mesh.faces {
                    for k in 0..3 {
                        let v = model.mesh.vertices[verts[k] as usize];
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                // Layer 1 (`EQU.ses`): Map = env/chrome, TexGen = SphereMapEnvironment,
                // Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA', AlphaGen 'Fixed' (0.2).
                // `GenerateAndModifyLayerTexcoords` (0x2004a040) case 5 dispatches to
                // `ComputeSphereMapEntityAxisTexcoords` (0x20043de0), not GL_SPHERE_MAP.
                if model.chrome_texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.chrome_texture_id);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(0);
                    glColor4f(1.0, 1.0, 1.0, model.chrome_alpha);
                    glBegin(GL_TRIANGLES);
                    for (verts, _) in &model.mesh.faces {
                        for k in 0..3 {
                            let vi = verts[k] as usize;
                            let normal = model.mesh.normals.get(vi).copied().unwrap_or([0.0, 0.0, 1.0]);
                            let uv = sphere_map_entity_axis_uv(normal, yaw);
                            glTexCoord2f(uv[0], uv[1]);
                            let v = model.mesh.vertices[vi];
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    glDepthMask(1);
                    glDepthFunc(GL_LEQUAL);
                    glDisable(GL_BLEND);
                }
                glPopMatrix();
            };
            // CTF flags (`CSFlagObject::InitializeFlagOnSpawn` 0x10064df0,
            // `ClientEmitPlayerFlagTrailEffects` 0x1000efe0,
            // `CCObject::QueueClientFrameMediaObject` 0x1000f210).
            if let Some(visuals) = &ctf_visuals {
                for (team_idx, visual) in visuals.iter().enumerate() {
                    if !visual.visible_in_first_person {
                        continue;
                    }
                    if let Some(model) = self.ctf_flag_models[team_idx].as_ref() {
                        draw_loaded_flag(model, visual.origin, visual.yaw);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        let c = if team_idx == 0 { [0.2, 0.4, 1.0] } else { [1.0, 0.2, 0.2] };
                        let p = visual.origin;
                        glColor4f(c[0], c[1], c[2], 1.0);
                        glBegin(GL_TRIANGLES);
                        glVertex3f(p[0], p[1], p[2]);
                        glVertex3f(p[0], p[1], p[2] + 70.0);
                        glVertex3f(p[0] + 28.0, p[1], p[2] + 55.0);
                        glEnd();
                    }
                }
            }
            // Domination 3D control-point markers (`TeamControlPointSpawn` 0x1006bb30,
            // `TeamControlPointHandleTouch` 0x1006bc80).
            if opts.domination_active {
                let mark_yaw = (time_sec * 180.0).rem_euclid(360.0);
                for pt in &self.dom_points {
                    let model_idx = match pt.owner_team {
                        1 => 1,
                        2 => 2,
                        _ => 0,
                    };
                    if let Some(model) = self.dom_mark_models[model_idx].as_ref() {
                        draw_loaded_flag(model, pt.origin, mark_yaw);
                    }
                }
            }
            if let Some(ref model) = self.torch_model {
                for &(origin, pitch, yaw) in &self.torches {
                    let (amb, dir_col, ldir) = if opts.model_lighting {
                        self.sample_light_grid_and_dlights_scaled(origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale)
                    } else {
                        ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                    };
                    let (sy, cy) = yaw.to_radians().sin_cos();
                    let (sp, cp) = pitch.to_radians().sin_cos();
                    let lx0 = ldir[0] * cy + ldir[1] * sy;
                    let ly0 = -ldir[0] * sy + ldir[1] * cy;
                    let local_ldir = [lx0 * cp - ldir[2] * sp, ly0, lx0 * sp + ldir[2] * cp];
                    let base_tint = if model.texture_id != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        [1.0f32, 1.0, 1.0]
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        [0.85, 0.7, 0.4]
                    };
                    glPushMatrix();
                    glTranslatef(origin[0], origin[1], origin[2]);
                    glRotatef(yaw, 0.0, 0.0, 1.0);
                    if pitch != 0.0 {
                        glRotatef(pitch, 0.0, 1.0, 0.0);
                    }
                    glBegin(GL_TRIANGLES);
                    for (verts, uvs) in &model.mesh.faces {
                        let p0 = model.mesh.vertices[verts[0] as usize];
                        let p1 = model.mesh.vertices[verts[1] as usize];
                        let p2 = model.mesh.vertices[verts[2] as usize];
                        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                        let nx = e1[1] * e2[2] - e1[2] * e2[1];
                        let ny = e1[2] * e2[0] - e1[0] * e2[2];
                        let nz = e1[0] * e2[1] - e1[1] * e2[0];
                        let len = (nx * nx + ny * ny + nz * nz).sqrt();
                        let dot = if len > 1e-6 {
                            ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                        } else {
                            0.0
                        };
                        glColor4f(
                            ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                            ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                            ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                            1.0,
                        );
                        for k in 0..3 {
                            let v = model.mesh.vertices[verts[k] as usize];
                            let uv = model.mesh.texcoords[uvs[k] as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    glPopMatrix();
                }
            }
            if opts.trees {
            for tree in &self.trees {
                glPushMatrix();
                if let Some(lift) = tree.attached_lift.and_then(|i| self.lifts.get(i)) {
                    let [x, y, z] = lift.displacement();
                    glTranslatef(x, y, z);
                }
                if let Some(rot) = tree.attached_rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    glTranslatef(-rot.origin[0], -rot.origin[1], -rot.origin[2]);
                }
                let (ambient, direct, light_dir) = self.sample_light_grid_and_dlights_scaled(tree.origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                let shade_tri = |p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], tint: [f32; 3]| -> [f32; 3] {
                    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                    let nx = e1[1] * e2[2] - e1[2] * e2[1];
                    let ny = e1[2] * e2[0] - e1[0] * e2[2];
                    let nz = e1[0] * e2[1] - e1[1] * e2[0];
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    let dot = if len > 1e-6 {
                        ((nx * light_dir[0] + ny * light_dir[1] + nz * light_dir[2]) / len).max(0.0)
                    } else {
                        0.0
                    };
                    [
                        ((ambient[0] + dot * direct[0]) * tint[0]).clamp(0.0, 1.0),
                        ((ambient[1] + dot * direct[1]) * tint[1]).clamp(0.0, 1.0),
                        ((ambient[2] + dot * direct[2]) * tint[2]).clamp(0.0, 1.0),
                    ]
                };
                if !tree.bark_tris.is_empty() {
                    let tint = if tree.bark_tex != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, tree.bark_tex);
                        [1.0, 1.0, 1.0]
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        [0.45, 0.30, 0.18]
                    };
                    glBegin(GL_TRIANGLES);
                    for tri in tree.bark_tris.chunks_exact(3) {
                        let rgb = shade_tri(tri[0].0, tri[1].0, tri[2].0, tint);
                        glColor4f(rgb[0], rgb[1], rgb[2], 1.0);
                        for &(pos, uv) in tri {
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(pos[0], pos[1], pos[2]);
                        }
                    }
                    glEnd();
                }
                if !tree.leaf_tris.is_empty() {
                    let tint = if tree.leaf_tex != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, tree.leaf_tex);
                        glEnable(GL_ALPHA_TEST);
                        glAlphaFunc(GL_GEQUAL, 0.5);
                        [1.0, 1.0, 1.0]
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        [0.22, 0.55, 0.20]
                    };
                    glBegin(GL_TRIANGLES);
                    for tri in tree.leaf_tris.chunks_exact(3) {
                        let rgb = shade_tri(tri[0].0, tri[1].0, tri[2].0, tint);
                        glColor4f(rgb[0], rgb[1], rgb[2], 1.0);
                        for &(pos, uv) in tri {
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(pos[0], pos[1], pos[2]);
                        }
                    }
                    glEnd();
                    if tree.leaf_tex != 0 {
                        glDisable(GL_ALPHA_TEST);
                    }
                }
                glPopMatrix();
            }
            }
            let draw_deferred_volumes = |stencil_shadow_volumes: &[StencilShadowVolume]| {
                glColorMask(0, 0, 0, 0);
                glDepthMask(0);
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_STENCIL_TEST);
                glStencilMask(0xff);
                glStencilFunc(GL_ALWAYS, 1, 0xff);
                glEnable(GL_CULL_FACE);
                for (face, op) in [(GL_BACK, GL_INCR), (GL_FRONT, GL_DECR)] {
                    glCullFace(face);
                    glStencilOp(GL_KEEP, GL_KEEP, op);
                    draw_stencil_shadow_volume_geometry(stencil_shadow_volumes);
                }
                glDisable(GL_CULL_FACE);
                glColorMask(1, 1, 1, 1);
                glDepthMask(1);
                glDisable(GL_STENCIL_TEST);
            };
            let finish_shadows = || {
                glEnable(GL_STENCIL_TEST);
                glDisable(GL_TEXTURE_2D);
                glDepthMask(0);
                glStencilFunc(GL_NOTEQUAL, 0, 0xff);
                glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
                glDisable(GL_DEPTH_TEST);
                glEnable(GL_BLEND);
                glBlendFunc(GL_DST_COLOR, GL_ZERO);
                glMatrixMode(GL_PROJECTION);
                glPushMatrix();
                glLoadIdentity();
                glOrtho(0.0, 1.0, 1.0, 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glPushMatrix();
                glLoadIdentity();
                glColor4f(0.6, 0.6, 0.6, 1.0);
                glBegin(GL_QUADS);
                glVertex3f(0.0, 0.0, 0.0);
                glVertex3f(1.0, 0.0, 0.0);
                glVertex3f(1.0, 1.0, 0.0);
                glVertex3f(0.0, 1.0, 0.0);
                glEnd();
                glPopMatrix();
                glMatrixMode(GL_PROJECTION);
                glPopMatrix();
                glMatrixMode(GL_MODELVIEW);
                glDisable(GL_BLEND);
                glDisable(GL_STENCIL_TEST);
                glEnable(GL_DEPTH_TEST);
                glDepthMask(1);
                glColor4f(1.0, 1.0, 1.0, 1.0);
            };
            // Pass 3: Active pickup SMD models write depth before translucent walls.
            for p in &self.pickups {
                if p.respawn_timer > 0.0 || opts.no_mesh_model {
                    continue;
                }
                let Some(model) = self.pickup_models.get(p.model_index) else {
                    continue;
                };
                if opts.simple_items {
                    continue;
                }
                let base_tint = if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    [1.0f32, 1.0, 1.0]
                } else {
                    glDisable(GL_TEXTURE_2D);
                    [0.85, 0.85, 0.35]
                };
                let spin = pickup_visual_yaw(p.kind, p.yaw, time_sec);
                let (amb, dir_col, ldir) = if opts.model_lighting && model.lighting_diffuse {
                    self.sample_light_grid_and_dlights_scaled(p.origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale)
                } else {
                    ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                };
                let rotation = pickup_yaw_matrix(spin);
                if opts.enhanced_shadows
                    && (opts.no_vis || self.clusters_visible_with_portals(pvs_cam_pos, p.origin, opts.portals))
                {
                    let light = if opts.model_lighting && !model.lighting_diffuse {
                        self.sample_light_grid_and_dlights_scaled(p.origin, &dlights,
                            opts.ambient_light_scale, opts.direct_light_scale).2
                    } else { ldir };
                    glPushMatrix();
                    if let Some((source, world)) = pickup_weapon_pose(&model.mesh, p.origin, spin) {
                        glMultMatrixf(world.as_ptr());
                        let bounds = model.mesh.skeleton.as_ref().and_then(|s| s.bone_bounds.first());
                        if opts.no_cull || bounds.is_none_or(|b| bone_visible(&frustum_planes, &world, b)) {
                            stencil_batch(source, model.mesh.faces.iter().copied(), bone_light(&world, light));
                        }
                    } else {
                        glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                        glMultMatrixf(rotation.as_ptr());
                        stencil_batch(&model.mesh.vertices, model.mesh.faces.iter().copied(), bone_light(&rotation, light));
                    }
                    glPopMatrix();
                    batch_shadows = true;
                }
                let (cy, sy) = (rotation[0], rotation[1]);
                let local_ldir = [
                    ldir[0] * cy + ldir[1] * sy,
                    -ldir[0] * sy + ldir[1] * cy,
                    ldir[2],
                ];
                glPushMatrix();
                apply_cull_mode(model.cull_mode);
                let vertices = if matches!(p.kind, PickupKind::Weapon { .. })
                    && !model.lighting_diffuse
                    && let Some((source, world)) = pickup_weapon_pose(&model.mesh, p.origin, spin)
                {
                    glMultMatrixf(world.as_ptr());
                    source
                } else {
                    glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                    glMultMatrixf(rotation.as_ptr());
                    &model.mesh.vertices
                };
                if opts.model_lighting && model.lighting_diffuse {
                    draw_smd_triangles_lit(
                        &model.mesh.vertices,
                        &model.mesh.normals,
                        &model.mesh,
                        amb,
                        dir_col,
                        local_ldir,
                        base_tint,
                        false,
                    );
                } else {
                    glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
                    draw_smd_triangles(vertices, &model.mesh);
                }
                glPopMatrix();
                glDisable(GL_CULL_FACE);
            }
            if let Some((pfeet, pyaw, _pvel, pweapon)) = opts.third_person_player
                && !opts.third_person_player_death.is_some_and(|(_, _, gibbed)| gibbed)
                && let Some(bot_model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next())
            {
                let model = bot_model;
                let pose = if let Some((death_age, death_variant, _)) = opts.third_person_player_death {
                    bot_death_slot(&model.actions, death_age, death_variant)
                        .and_then(|s| pose_bot_model(model, &[s], &[]))
                } else {
                    pose_bot_model_stateful(model, &self.local_player_anim.borrow())
                };
                let weapon_matrix = pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
                let posed_normals = pose.as_ref().and_then(|(_, matrices)| {
                    model.model.mesh.skeleton.as_ref()
                        .zip(model.model.mesh.rigid_source_normals.as_deref())
                        .and_then(|(s, src)| s.rigid_normals_from_matrices(src, matrices).ok())
                });
                let model = &model.model;
                let vertices = pose.as_ref().map(|(v, _)| v.as_slice()).unwrap_or(&model.mesh.vertices);
                let normals = posed_normals.as_deref().unwrap_or(&model.mesh.normals);
                let use_smooth = normals.len() == vertices.len();
                let (amb, dir_col, dir_vec) = if opts.model_lighting {
                    self.sample_light_grid_and_dlights_scaled(
                        [pfeet[0], pfeet[1], pfeet[2] + PLAYER_EYE_HEIGHT * 0.5],
                        &dlights,
                        opts.ambient_light_scale,
                        opts.direct_light_scale,
                    )
                } else {
                    ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                };
                let (sy, cy) = (pyaw + 90.0).to_radians().sin_cos();
                let local_ldir = [
                    dir_vec[0] * cy + dir_vec[1] * sy,
                    -dir_vec[0] * sy + dir_vec[1] * cy,
                    dir_vec[2],
                ];
                let light = [
                    (amb[0] + dir_col[0] * 0.5).clamp(0.0, 1.0),
                    (amb[1] + dir_col[1] * 0.5).clamp(0.0, 1.0),
                    (amb[2] + dir_col[2] * 0.5).clamp(0.0, 1.0),
                ];
                let base_tint = if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    [1.0f32, 1.0, 1.0]
                } else {
                    glDisable(GL_TEXTURE_2D);
                    [0.55, 0.58, 0.62]
                };
                glPushMatrix();
                glTranslatef(pfeet[0], pfeet[1], pfeet[2]);
                glRotatef(pyaw + 90.0, 0.0, 0.0, 1.0);
                let tp_levels = &opts.third_person_player_damage_levels;
                let skip_robot_damage = bot_model.is_robotic && tp_levels.iter().any(|&l| l > 0) && !opts.no_bind_textures;
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &model.mesh.faces {
                    if skip_robot_damage && self.face_uses_robot_damage_layer(bot_model, verts, tp_levels) {
                        continue;
                    }
                    let face_dot = if use_smooth {
                        0.0
                    } else {
                        let p0 = vertices[verts[0] as usize];
                        let p1 = vertices[verts[1] as usize];
                        let p2 = vertices[verts[2] as usize];
                        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                        let nx = e1[1] * e2[2] - e1[2] * e2[1];
                        let ny = e1[2] * e2[0] - e1[0] * e2[2];
                        let nz = e1[0] * e2[1] - e1[1] * e2[0];
                        let len = (nx * nx + ny * ny + nz * nz).sqrt();
                        if len > 1e-6 {
                            ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                        } else {
                            0.0
                        }
                    };
                    for k in 0..3 {
                        let vi = verts[k] as usize;
                        let dot = if use_smooth {
                            let n = normals[vi];
                            (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
                        } else {
                            face_dot
                        };
                        glColor4f(
                            ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                            ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                            ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                            1.0,
                        );
                        let v = vertices[vi];
                        let uv = model.mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                if skip_robot_damage {
                    if opts.tex_procedures {
                        for &lvl in tp_levels {
                            if lvl > 0 {
                                let proc_tex = self.impact_anims.robot_damage_overlay[(lvl - 1) as usize];
                                self.advance_procedural_texture_by_id(proc_tex, time_sec);
                            }
                        }
                    }
                    self.draw_robot_damage_layers(bot_model, vertices, tp_levels, None, light);
                } else if !opts.no_bind_textures {
                    self.draw_bot_blood_overlays(bot_model, vertices, tp_levels, opts.show_blood);
                }
                if opts.enhanced_shadows && opts.third_person_player_death.is_none() {
                    self.push_actor_stencil_shadow(
                        &mut stencil_shadow_volumes,
                        pfeet,
                        pyaw + 90.0,
                        vertices,
                        &model.mesh.faces,
                        &dlights,
                        cam_pos,
                        &opts,
                    );
                }
                if let Some(matrix) = weapon_matrix {
                    if opts.enhanced_shadows && opts.third_person_player_death.is_none() {
                        self.push_held_weapon_stencil_shadow(
                            &mut stencil_shadow_volumes,
                            pfeet,
                            pyaw + 90.0,
                            pweapon,
                            matrix,
                            &dlights,
                            cam_pos,
                            &opts,
                        );
                    }
                    let show_flash = opts.mirror_player_fire_age.is_some_and(|age| age < 0.132);
                    self.draw_held_weapon(
                        pweapon,
                        matrix,
                        show_flash,
                        opts.model_lighting.then_some((amb, dir_col, local_ldir)),
                    );
                }
                glPopMatrix();
            }
            // Draw player and bot corpses stored in the 4-slot bodyque ring buffer.
            let fallback_corpse_model = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next());
            for corpse in &self.player_corpses {
                if time_sec >= corpse.despawn_time {
                    continue;
                }
                let Some(bot_model) = corpse
                    .bot_model_index
                    .and_then(|i| self.bot_models.get(i))
                    .and_then(Option::as_ref)
                    .or(fallback_corpse_model)
                else {
                    continue;
                };
                let age = (time_sec - corpse.death_time).max(0.0);
                let Some(slot) = bot_death_slot(&bot_model.actions, age, corpse.death_variant.into()) else {
                    continue;
                };
                let Some((vertices, corpse_matrices)) = pose_bot_model(bot_model, &[slot], &[]) else {
                    continue;
                };
                let m = &bot_model.model;
                let posed_normals = m.mesh.skeleton.as_ref()
                    .zip(m.mesh.rigid_source_normals.as_deref())
                    .and_then(|(s, src)| s.rigid_normals_from_matrices(src, &corpse_matrices).ok());
                let normals = posed_normals.as_deref().unwrap_or(&m.mesh.normals);
                let use_smooth = normals.len() == vertices.len();
                let (amb, dir_col, ldir) = if opts.model_lighting {
                    self.sample_light_grid_and_dlights_scaled(
                        [corpse.feet[0], corpse.feet[1], corpse.feet[2] + PLAYER_EYE_HEIGHT * 0.5],
                        &dlights, opts.ambient_light_scale, opts.direct_light_scale,
                    )
                } else {
                    ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                };
                let (sy, cy) = corpse.yaw.to_radians().sin_cos();
                let local_ldir = [
                    ldir[0] * cy + ldir[1] * sy,
                    -ldir[0] * sy + ldir[1] * cy,
                    ldir[2],
                ];
                    let base_tint = if m.texture_id != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, m.texture_id);
                        [1.0f32, 1.0, 1.0]
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        [0.75, 0.75, 0.75]
                    };
                    glPushMatrix();
                    glTranslatef(corpse.feet[0], corpse.feet[1], corpse.feet[2]);
                    glRotatef(corpse.yaw, 0.0, 0.0, 1.0);
                    glBegin(GL_TRIANGLES);
                    for (verts, uvs) in &m.mesh.faces {
                        if !opts.no_bind_textures && self.face_uses_robot_damage_layer(bot_model, verts, &corpse.body_group_levels) {
                            continue;
                        }
                        let face_dot = if use_smooth {
                            0.0
                        } else {
                            let p0 = vertices[verts[0] as usize];
                            let p1 = vertices[verts[1] as usize];
                            let p2 = vertices[verts[2] as usize];
                            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                            let nx = e1[1] * e2[2] - e1[2] * e2[1];
                            let ny = e1[2] * e2[0] - e1[0] * e2[2];
                            let nz = e1[0] * e2[1] - e1[1] * e2[0];
                            let len = (nx * nx + ny * ny + nz * nz).sqrt();
                            if len > 1e-6 {
                                ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                            } else {
                                0.0
                            }
                        };
                        for k in 0..3 {
                            let vi = verts[k] as usize;
                            let raw_dot = if use_smooth {
                                let n = normals[vi];
                                (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
                            } else {
                                face_dot
                            };
                            let dot = if opts.hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                            glColor4f(
                                ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                                ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                                ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                                1.0,
                            );
                            let uv = m.mesh.texcoords[uvs[k] as usize];
                            let v = vertices[vi];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    if !opts.no_bind_textures {
                        if bot_model.is_robotic {
                            if opts.tex_procedures {
                                for &lvl in &corpse.body_group_levels {
                                    if lvl > 0 {
                                        let proc_tex = self.impact_anims.robot_damage_overlay[(lvl - 1) as usize];
                                        self.advance_procedural_texture_by_id(proc_tex, time_sec);
                                    }
                                }
                            }
                            self.draw_robot_damage_layers(
                                bot_model,
                                &vertices,
                                &corpse.body_group_levels,
                                Some((amb, dir_col, local_ldir, opts.hw_lights, base_tint)),
                                [1.0, 1.0, 1.0],
                            );
                        } else {
                            self.draw_bot_blood_overlays(bot_model, &vertices, &corpse.body_group_levels, opts.show_blood);
                        }
                    }
                    glPopMatrix();
                    if opts.enhanced_shadows
                        && (opts.no_vis || self.clusters_visible_with_portals(pvs_cam_pos, corpse.feet, opts.portals))
                    {
                        self.push_actor_stencil_shadow(
                            &mut stencil_shadow_volumes,
                            corpse.feet,
                            corpse.yaw,
                            &vertices,
                            &m.mesh.faces,
                            &dlights,
                            cam_pos,
                            &opts,
                        );
                    }
            }
            // Stateful OG-style animation transitions with crossfaded lower/upper layers.
            for (bot, model) in self.bots.iter().zip(&self.bot_models) {
                let Some(bot_model) = model else { continue };
                let model = bot_model;
                if bot.health <= 0 && bot.gibbed { continue; }
                let pose = if bot.health <= 0 {
                    let Some(slot) = bot_death_slot(&model.actions, (BOT_RESPAWN_DELAY - bot.respawn_timer).max(0.0), bot.death_variant) else {
                        continue;
                    };
                    pose_bot_model(model, &[slot], &[])
                } else {
                    pose_bot_model_stateful(model, &bot.anim)
                };
                if bot.health <= 0 && pose.is_none() { continue; }
                let weapon_matrix = if bot.health > 0 {
                    pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)))
                } else { None };
                let posed_normals = pose.as_ref().and_then(|(_, matrices)| {
                    model.model.mesh.skeleton.as_ref()
                        .zip(model.model.mesh.rigid_source_normals.as_deref())
                        .and_then(|(s, src)| s.rigid_normals_from_matrices(src, matrices).ok())
                });
                let model = &model.model;
                let vertices = pose.as_ref().map(|(vertices, _)| vertices.as_slice()).unwrap_or(&model.mesh.vertices);
                let normals = posed_normals.as_deref().unwrap_or(&model.mesh.normals);
                let use_smooth = normals.len() == vertices.len();
                let (amb, dir_col, ldir) = if opts.model_lighting {
                    self.sample_light_grid_and_dlights_scaled(
                        bot.feet,
                        &dlights,
                        opts.ambient_light_scale,
                        opts.direct_light_scale,
                    )
                } else {
                    ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                };
                let yaw_rad = bot.yaw.to_radians();
                let (sy, cy) = yaw_rad.sin_cos();
                let local_ldir = [
                    ldir[0] * cy + ldir[1] * sy,
                    -ldir[0] * sy + ldir[1] * cy,
                    ldir[2],
                ];
                let base_tint = if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    [1.0f32, 1.0, 1.0]
                } else {
                    glDisable(GL_TEXTURE_2D);
                    [0.75, 0.75, 0.75]
                };
                glPushMatrix();
                glTranslatef(bot.feet[0], bot.feet[1], bot.feet[2]);
                glRotatef(bot.yaw, 0.0, 0.0, 1.0);
                // Keep model-space vertices for shadows and damage layers.
                // RendOGL draws each rigid batch with a world-space bone
                // matrix; rounding the translation after camera subtraction
                // loses precision far from the map origin.
                let local_pose = pose.as_ref().and_then(|(_, matrices)| {
                    let sk = model.mesh.skeleton.as_ref()?;
                    let entity = weapon_entity_matrix(bot.feet, [0., bot.yaw, 0.])?;
                    let local = sk.skin_vertices(model.mesh.rigid_source_vertices.as_deref()?, matrices, true).ok()?;
                    let mut owners = vec![usize::MAX; local.len()];
                    for (i, &(start, count)) in sk.vertex_ranges.iter().enumerate() {
                        owners.get_mut(start..start.checked_add(count)?)?.fill(i);
                    }
                    for (face, _) in &model.mesh.faces {
                        let [a, b, c] = face.map(|i| owners[i as usize]);
                        if a >= matrices.len() || a != b || a != c { return None; }
                    }
                    let basis = [cam_right, cam_up, cam_forward.map(|x| -x)];
                    let transforms: Vec<_> = matrices.iter().map(|m| {
                        let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(&entity, m);
                        (weapon_world_to_eye(world, basis, eff_cam_pos), bone_light(&world, ldir))
                    }).collect();
                    Some((local, owners, transforms))
                });
                glPushMatrix();
                let mut last_bone = usize::MAX;
                apply_cull_mode(model.cull_mode);
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &model.mesh.faces {
                    if !opts.no_bind_textures && self.face_uses_robot_damage_layer(bot_model, verts, &bot.body_group_levels) {
                        continue;
                    }
                    if let Some((local, owners, transforms)) = &local_pose {
                        let bone = owners[verts[0] as usize];
                        if bone != last_bone {
                            glEnd();
                            glLoadIdentity();
                            glMultMatrixf(transforms[bone].0.as_ptr());
                            if opts.enhanced_shadows && bot.health > 0 {
                                stencil_batch(local, model.mesh.faces.iter().copied()
                                    .filter(|(v,_)| owners[v[0] as usize] == bone), transforms[bone].1);
                                batch_shadows = true;
                                apply_cull_mode(model.cull_mode);
                            }
                            glBegin(GL_TRIANGLES);
                            last_bone = bone;
                        }
                    }
                    let face_dot = if use_smooth {
                        0.0
                    } else {
                        let p0 = vertices[verts[0] as usize];
                        let p1 = vertices[verts[1] as usize];
                        let p2 = vertices[verts[2] as usize];
                        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                        let nx = e1[1] * e2[2] - e1[2] * e2[1];
                        let ny = e1[2] * e2[0] - e1[0] * e2[2];
                        let nz = e1[0] * e2[1] - e1[1] * e2[0];
                        let len = (nx * nx + ny * ny + nz * nz).sqrt();
                        if len > 1e-6 {
                            ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                        } else {
                            0.0
                        }
                    };
                    for k in 0..3 {
                        let vi = verts[k] as usize;
                        let raw_dot = if let Some(((_, _, transforms), src)) = local_pose.as_ref()
                            .zip(model.mesh.rigid_source_normals.as_ref()) {
                            let light = transforms[last_bone].1;
                            ((0..3).map(|i| f64::from(src[vi][i]) * f64::from(light[i])).sum::<f64>() as f32).max(0.)
                        } else if use_smooth {
                            let n = normals[vi];
                            (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
                        } else {
                            face_dot
                        };
                        let dot = if opts.hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                        let lit = |i: usize| packed_light((amb[i] + dot * dir_col[i]) * base_tint[i]);
                        glColor4f(lit(0), lit(1), lit(2), 1.0);
                        let v = local_pose.as_ref().map_or(vertices[vi], |p| p.0[vi]);
                        let uv = model.mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                glDisable(GL_CULL_FACE);
                glPopMatrix();
                if !opts.no_bind_textures {
                    if bot_model.is_robotic {
                        if opts.tex_procedures {
                            for &lvl in &bot.body_group_levels {
                                if lvl > 0 {
                                    let proc_tex = self.impact_anims.robot_damage_overlay[(lvl - 1) as usize];
                                    self.advance_procedural_texture_by_id(proc_tex, time_sec);
                                }
                            }
                        }
                        self.draw_robot_damage_layers(
                            bot_model,
                            vertices,
                            &bot.body_group_levels,
                            Some((amb, dir_col, local_ldir, opts.hw_lights, base_tint)),
                            [1.0, 1.0, 1.0],
                        );
                    } else {
                        self.draw_bot_blood_overlays(bot_model, vertices, &bot.body_group_levels, opts.show_blood);
                    }
                }
                if opts.enhanced_shadows
                    && local_pose.is_none()
                    && bot.health > 0
                    && (opts.no_vis || self.clusters_visible_with_portals(pvs_cam_pos, bot.feet, opts.portals))
                {
                    self.push_actor_stencil_shadow(
                        &mut stencil_shadow_volumes,
                        bot.feet,
                        bot.yaw,
                        vertices,
                        &model.mesh.faces,
                        &dlights,
                        cam_pos,
                        &opts,
                    );
                }
                if let Some(matrix) = weapon_matrix {
                    if opts.enhanced_shadows
                        && local_pose.is_none()
                        && bot.health > 0
                        && (opts.no_vis || self.clusters_visible_with_portals(pvs_cam_pos, bot.feet, opts.portals))
                    {
                        self.push_held_weapon_stencil_shadow(
                            &mut stencil_shadow_volumes,
                            bot.feet,
                            bot.yaw,
                            bot.active_weapon,
                            matrix,
                            &dlights,
                            cam_pos,
                            &opts,
                        );
                    }
                    let held_world = weapon_entity_matrix(bot.feet, [0., bot.yaw, 0.]).map(|entity|
                        crate::renderer::formats::skeleton::smd_pose::mul::<true>(&entity, matrix));
                    self.draw_attachment(
                        bot.active_weapon,
                        held_world.as_ref().unwrap_or(matrix),
                        bot.fire_animation_remaining > 0.0,
                        opts.model_lighting.then_some((amb, dir_col, if held_world.is_some() { ldir } else { local_ldir })),
                        held_world.map(|_| ([cam_right, cam_up, cam_forward.map(|x| -x)], eff_cam_pos)),
                        opts.enhanced_shadows && local_pose.is_some() && bot.health > 0,
                    );
                }
                glPopMatrix();
                if bot.health > 0
                    && (opts.team_game || ctf.is_some())
                    && bot.roster.option(b"t") == Some(b"1")
                    && let Some((spec, frames)) = &self.impact_anims.friend_sprite
                {
                    // ClientEmitEntitySpriteEffect (0x1000f440): origin.z + 70.0 (render_origin is feet), radius 10.0.
                    let inst = PolyBlendInstance::simple(
                        [bot.feet[0], bot.feet[1], bot.feet[2] + 70.0],
                        spec.clone(),
                        frames.clone(),
                        0.0,
                    );
                    glEnable(GL_BLEND);
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    glDisable(GL_BLEND);
                }
            }

            if opts.enhanced_shadows {
                self.push_inline_brush_stencil_shadows(
                    &mut stencil_shadow_volumes, time_sec, &dlights, cam_pos, pvs_cam_pos, &opts,
                );
                glDisable(GL_STENCIL_TEST);
            }
            // Dynamic lights attached to active effect objects (`dwEffects & 0x100` in ShineEng 0x1000ec40)
            // and carried CTF flags (`ClientEmitPlayerFlagTrailEffects` 0x1000efe0), matching
            // RenderDynamicLightPassesForCurrentMesh (0x20073200) 0x100023: GL_DST_COLOR, GL_ONE + dlight spot texture.
            if opts.dynamic_lights && !dlights.is_empty() && self.dlight_spot_texture != 0 {
                {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, self.dlight_spot_texture);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_DST_COLOR, GL_ONE);
                    glDepthMask(0);
                    glDepthFunc(GL_EQUAL);
                    for &(lpos, lrad, lcol) in &dlights {
                        if lrad <= 0.0 {
                            continue;
                        }
                        let inv_rad = 1.0 / lrad;
                        for surf in &self.surfaces {
                            if !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                                || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                            {
                                continue;
                            }
                            if lpos[0] + lrad < surf.bounds_min[0] || lpos[0] - lrad > surf.bounds_max[0]
                                || lpos[1] + lrad < surf.bounds_min[1] || lpos[1] - lrad > surf.bounds_max[1]
                                || lpos[2] + lrad < surf.bounds_min[2] || lpos[2] - lrad > surf.bounds_max[2]
                                || !self.clusters_visible_with_portals(lpos, surf.center, opts.portals)
                            {
                                continue;
                            }
                            let lift = surf.mover.and_then(|i| self.lifts.get(i));
                            let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                            let mut local_lpos = lpos;
                            if let Some(lift) = lift {
                                for i in 0..3 { local_lpos[i] -= lift.displacement()[i]; }
                            }
                            if let Some(rot) = rot {
                                local_lpos = rot.local_point(local_lpos, time_sec);
                            }
                            glPushMatrix();
                            if let Some(lift) = lift {
                                let [x, y, z] = lift.displacement();
                                glTranslatef(x, y, z);
                            }
                            if let Some(rot) = rot {
                                glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                                glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                            }
                            let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                            glBegin(GL_TRIANGLES);
                            for tri in lod_indices.chunks_exact(3) {
                                let vs = [
                                    &surf.vertices[tri[0] as usize],
                                    &surf.vertices[tri[1] as usize],
                                    &surf.vertices[tri[2] as usize],
                                ];
                                let mut out_mask = 0x0fu8;
                                let mut uvs = [[0.0f32; 2]; 3];
                                let mut z_attens = [0.0f32; 3];
                                for (i, v) in vs.iter().enumerate() {
                                    let u = (local_lpos[0] - v.position[0]) * inv_rad + 0.5;
                                    let vt = (local_lpos[1] - v.position[1]) * inv_rad + 0.5;
                                    uvs[i] = [u, vt];
                                    let mut mask = 0u8;
                                    if u < 0.0 { mask |= 1; } else if u > 1.0 { mask |= 2; }
                                    if vt < 0.0 { mask |= 4; } else if vt > 1.0 { mask |= 8; }
                                    out_mask &= mask;
                                    let dz = (local_lpos[2] - v.position[2]).abs();
                                    z_attens[i] = if dz >= lrad {
                                        0.0
                                    } else if dz >= lrad * 0.5 {
                                        ((lrad - dz) * inv_rad) * 2.0
                                    } else {
                                        1.0
                                    };
                                }
                                if out_mask != 0 || (z_attens[0] <= 0.0 && z_attens[1] <= 0.0 && z_attens[2] <= 0.0) {
                                    continue;
                                }
                                for ((v, uv), a) in vs.into_iter().zip(uvs).zip(z_attens) {
                                    // RenderDynamicLightPassesForCurrentMesh (0x20073200): IEEE round-to-nearest-even (+ 4.5036e15).
                                    let r = (lcol[0] * 255.0 * a).round_ties_even().clamp(0.0, 255.0) / 255.0;
                                    let g = (lcol[1] * 255.0 * a).round_ties_even().clamp(0.0, 255.0) / 255.0;
                                    let b = (lcol[2] * 255.0 * a).round_ties_even().clamp(0.0, 255.0) / 255.0;
                                    glColor4f(r, g, b, 1.0);
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v.position[0], v.position[1], v.position[2]);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                    }
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            if opts.smooth_dlights && opts.dynamic_lights && !dlights.is_empty() {
                // DrawDynamicLightDebugMarker (0x20056280) / RenderViewAndCollectVisibleScene (0x20057135):
                // 16-segment additive GL_TRIANGLE_FAN glow facing camera.
                let (fwd, right, up) = (cam_forward, cam_right, cam_up);
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE, GL_ONE);
                glDepthMask(0);
                for &(lpos, lrad, lcol) in &dlights {
                    if lrad <= 0.0 {
                        continue;
                    }
                    let center = [
                        lpos[0] - fwd[0] * (lrad * 0.35),
                        lpos[1] - fwd[1] * (lrad * 0.35),
                        lpos[2] - fwd[2] * (lrad * 0.35),
                    ];
                    glBegin(0x0006); // GL_TRIANGLE_FAN
                    glColor4f(lcol[0] * 0.2, lcol[1] * 0.2, lcol[2] * 0.2, 1.0);
                    glVertex3f(center[0], center[1], center[2]);
                    glColor4f(0.0, 0.0, 0.0, 1.0);
                    for i in (0..=16).rev() {
                        let angle = (i as f32) * (std::f32::consts::TAU / 16.0);
                        let (s, c) = angle.sin_cos();
                        glVertex3f(
                            lpos[0] + (up[0] * s - right[0] * c) * lrad,
                            lpos[1] + (up[1] * s - right[1] * c) * lrad,
                            lpos[2] + (up[2] * s - right[2] * c) * lrad,
                        );
                    }
                    glEnd();
                }
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glDepthMask(1);
                glDisable(GL_BLEND);
                glEnable(GL_TEXTURE_2D);
            }

            // Pass 4: Sort translucent and additive surfaces by their
            // transformed center in eye space. Intersections remain approximate.
            let mut view = [0.0f32; 16];
            glGetFloatv(GL_MODELVIEW_MATRIX, view.as_mut_ptr());
            let mut translucent = Vec::new();
            for surf in &self.surfaces {
                if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                    continue;
                }
                if matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout | SurfaceBlend::Sky | SurfaceBlend::FogOnly) {
                    continue;
                }
                // Keep procedural updates in depth order. Legacy liquid layers
                // depend on fixed-function state from the preceding draws.
                let skip_draw = hidden_layer(surf);
                let texture_id = surf.texture_at(material_time);
                if skip_draw && !self.is_procedural_texture(texture_id) {
                    continue;
                }
                let depth = surface_eye_depth(surf.center,
                    surf.rotator.and_then(|i| self.rotators.get(i)),
                    surf.mover.and_then(|i| self.lifts.get(i)), time_sec, &view);
                translucent.push((depth, (surf, texture_id, skip_draw && modern_single_pass_lm)));
            }
            // Equal water keys are permuted by the whole view's sort.
            {
                let water = self.water_procedures.borrow();
                if !water.is_empty() {
                    let mut groups = std::collections::HashMap::new();
                    for (depth, (_, id, _)) in &mut translucent {
                        if water.iter().any(|(tex, _)| tex == id) {
                            *depth = *groups.entry(*id).or_insert(*depth);
                        }
                    }
                }
            }
            sort_back_to_front(&mut translucent);
            let mut wave_order = Vec::new();
            let waves = self.world_effects.borrow().iter().any(|e| matches!(e, MovingWorldEffect::ShockWave(_)));
            let mut wave_normals = Vec::new();
            if waves || self.live_spark_rng.borrow().is_some() && self.water_procedures.borrow().iter()
                .any(|(id,_)| translucent.iter().any(|(_, (s,t,_))| t == id && !hidden_layer(s))) {
                // 20048dd0 truncates (180 - field of view) before integer
                // division by two when rotating the four culling planes.
                let rounded = |angle:f32| 180.0 - 2.0 * ((180.0-angle)*0.5).trunc();
                let vfov = rounded(fov);
                let hfov = rounded(2.0*((fov*0.5).to_radians().tan()*aspect as f32).atan().to_degrees());
                let ratio = (hfov*0.5).to_radians().tan() / (vfov*0.5).to_radians().tan();
                let planes = frustum_planes_world(eff_cam_pos,yaw_deg,eff_pitch_deg,eff_roll_deg,vfov,ratio);
                let ranks = self.water_order(&planes, pvs_src, RenderCamera {
                    pos: eff_cam_pos, pitch_deg: eff_pitch_deg, ..camera
                }, weapon, time_sec, &opts, &mut wave_order, &mut wave_normals);
                // Water materials can overlap in projection. Respect the
                // complete key order while leaving non-water slots untouched.
                let rank = |s: &LoadedSurface| ranks.get(&std::ptr::from_ref(s)).copied();
                let mut ordered: Vec<_> = translucent.iter().filter_map(|&item|
                    rank(item.1.0).map(|key| (key, item))).collect();
                ordered.sort_unstable_by_key(|&(key, _)| key);
                let slots = translucent.iter_mut().filter(|item| rank(item.1.0).is_some());
                for (slot, (_, item)) in slots.zip(ordered) {
                    *slot = item;
                }
            }
            glEnable(GL_BLEND);
            glDepthMask(0);
            for (_, (surf, texture_id, skip_draw)) in translucent {
                if skip_draw {
                    self.advance_surface_procedural_texture(surf, texture_id, pvs_src, time_sec, &opts);
                    continue;
                }
                let alpha = match surf.blend {
                    SurfaceBlend::Opaque | SurfaceBlend::Cutout | SurfaceBlend::Sky | SurfaceBlend::FogOnly => continue,
                    SurfaceBlend::Alpha(a) => {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        a
                    }
                    SurfaceBlend::VertDecay(_) => {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        1.0
                    }
                    SurfaceBlend::Additive | SurfaceBlend::AdditiveAlpha => {
                        let (src, dst) = additive_blend_factors(surf.blend).unwrap();
                        glBlendFunc(src, dst);
                        1.0
                    }
                };
                apply_cull_mode(surf.cull_mode);
                if matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0 {
                    glEnable(GL_ALPHA_TEST);
                    glAlphaFunc(GL_GEQUAL, 0.5);
                } else {
                    glDisable(GL_ALPHA_TEST);
                }
                if texture_id != 0 && !opts.no_bind_textures {
                    self.advance_surface_procedural_texture(surf, texture_id, pvs_src, time_sec, &opts);
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, texture_id);
                } else {
                    glDisable(GL_TEXTURE_2D);
                }
                glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], alpha);
                glPushMatrix();
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                if surf.depth_write && surf.tesla_layers.is_none() {
                    glDepthMask(1);
                }
                if let Some(layers) = surf.tesla_layers {
                    glEnable(GL_TEXTURE_2D);
                    if let Some(base_tex) = layers.base_opaque {
                        // tesla4/tesla5 draw an opaque base layer (depth write on,
                        // no blend) before the additive electric and grid1 layers.
                        glDisable(GL_BLEND);
                        glDepthMask(1);
                        glBindTexture(GL_TEXTURE_2D, base_tex);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBegin(GL_TRIANGLES);
                        for &idx in &surf.indices {
                            let v = &surf.vertices[idx as usize];
                            glTexCoord2f(v.texture_uv[0], v.texture_uv[1]);
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                        }
                        glEnd();
                        glEnable(GL_BLEND);
                        glDepthMask(0);
                    } else if layers.use_lightmap_env && lightmaps && surf.lightmap_id != 0 {
                        // tesla0's first layer modulates the scene behind this
                        // additive plane using an environment-mapped lightmap.
                        let mut eye = cam_pos;
                        if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                            for i in 0..3 { eye[i] -= lift.displacement()[i]; }
                        }
                        if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                            eye = rot.local_point(eye, time_sec);
                        }
                        glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
                        glBlendFunc(GL_DST_COLOR, GL_ZERO);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBegin(GL_TRIANGLES);
                        for triangle in surf.indices.chunks_exact(3) {
                            let vertices = [ &surf.vertices[triangle[0] as usize],
                                &surf.vertices[triangle[1] as usize], &surf.vertices[triangle[2] as usize] ];
                            let coords = vertices.map(|v|
                                crate::renderer::formats::slv_geometry::environment_texture_uv(
                                    v.position, v.normal, eye, [1.0, 1.0]));
                            if let [Some(a), Some(b), Some(c)] = coords {
                                for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v.position[0], v.position[1], v.position[2]);
                                }
                            }
                        }
                        glEnd();
                    }
                    glBlendFunc(GL_ONE, GL_ONE);
                    for (layer, texture) in layers.electric.into_iter().enumerate() {
                        if texture == 0 { continue; }
                        glBindTexture(GL_TEXTURE_2D, texture);
                        let brightness = tesla_brightness(layer, material_time);
                        glColor4f(brightness, brightness, brightness, 1.0);
                        glBegin(GL_TRIANGLES);
                        for &idx in &surf.indices {
                            let v = &surf.vertices[idx as usize];
                            let uv = tesla_uv(v.texture_uv, v.position, layer, material_time);
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                        }
                        glEnd();
                    }
                    if let Some(grid_tex) = layers.grid {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        glBindTexture(GL_TEXTURE_2D, grid_tex);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBegin(GL_TRIANGLES);
                        for &idx in &surf.indices {
                            let v = &surf.vertices[idx as usize];
                            glTexCoord2f(v.texture_uv[0], v.texture_uv[1]);
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                        }
                        glEnd();
                    }
                } else if let SurfaceBlend::VertDecay(decay) = surf.blend {
                    let tc = LayerUv::prepare(&surf.tc_mods, material_time);
                    glBegin(GL_TRIANGLES);
                    for &idx in &surf.indices {
                        let v = &surf.vertices[idx as usize];
                        let alpha = vert_decay_alpha(decay, surf.decay_max_z, v.position[2]).unwrap_or(0);
                        let uv = tc.apply(v.texture_uv, v.position);
                        glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], f32::from(alpha) / 255.0);
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v.position[0], v.position[1], v.position[2]);
                    }
                    glEnd();
                } else if !surf.additive_env_layers.is_empty() {
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    self.draw_additive_env_layers(surf, &lod_indices, cam_pos, time_sec, material_time);
                } else {
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, &opts, None);
                }
                if surf.depth_write && surf.tesla_layers.is_none() {
                    glDepthMask(0);
                }
                if !surf.extra_wall_layers.is_empty() {
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    draw_extra_wall_layers(
                        surf,
                        &lod_indices,
                        cam_pos,
                        surf.rotator.and_then(|i| self.rotators.get(i)),
                        time_sec,
                        &opts,
                    );
                }
                if opts.show_fog
                    && let Some(fog) = surf.fog
                    && surf.mover.is_none()
                    && surf.rotator.is_none()
                {
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    glDisable(GL_TEXTURE_2D);
                    draw_surface_fog_pass(
                        surf,
                        fog,
                        &lod_indices,
                        cam_pos,
                        cam_forward,
                        self.fog_texture,
                        opts.two_part_fog,
                        opts.fog_quality_high,
                        material_time,
                    );
                    glEnable(GL_TEXTURE_2D);
                }
                glPopMatrix();
            }

            // Simple Items (`cg_IconItems` / `ClientQueueWeaponMediaObject` 0x1000a0c0,
            // `simpleitems.ses`: additive `ONE ONE`, `Cull = Twosided`, `Scale = 16`, `ORIENTS.ses` Z offset).
            if opts.simple_items && !opts.no_mesh_model {
                let cam_right = [view[0], view[4], view[8]];
                let cam_up = [view[1], view[5], view[9]];
                glDisable(GL_CULL_FACE);
                glBlendFunc(GL_ONE, GL_ONE);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glEnable(GL_TEXTURE_2D);
                for p in &self.pickups {
                    if p.respawn_timer > 0.0 {
                        continue;
                    }
                    let Some(&tex_id) = self.pickup_simple_icons.get(p.kind.simple_icon_name()) else {
                        continue;
                    };
                    if tex_id == 0 {
                        continue;
                    }
                    let z_off = p.kind.simple_icon_z_offset();
                    let c = [p.origin[0], p.origin[1], p.origin[2] + z_off];
                    let half = 16.0f32;
                    glBindTexture(GL_TEXTURE_2D, tex_id);
                    glBegin(GL_QUADS);
                    for (u, v) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                        let lx = (u * 2.0 - 1.0) * half;
                        let ly = (1.0 - v * 2.0) * half;
                        glTexCoord2f(u, v);
                        glVertex3f(
                            c[0] + cam_right[0] * lx + cam_up[0] * ly,
                            c[1] + cam_right[1] * lx + cam_up[1] * ly,
                            c[2] + cam_right[2] * lx + cam_up[2] * ly,
                        );
                    }
                    glEnd();
                }
            }

            // Depth-occluded coronas matching RendOGL ComputeDepthOccludedSpriteColor:
            // project center, sample GL_DEPTH_COMPONENT at (sx, sy), linearize,
            // fade out when occluded by >= 24 units in front of sprite, and fade smoothly.
            glDisable(GL_CULL_FACE);
            let mut proj = [0.0f32; 16];
            let mut viewport = [0 as c_int; 4];
            glGetFloatv(GL_PROJECTION_MATRIX, proj.as_mut_ptr());
            glGetIntegerv(GL_VIEWPORT, viewport.as_mut_ptr());
            let prev_flare_time = self.last_flare_time.get();
            let flare_dt = if time_sec > prev_flare_time {
                (time_sec - prev_flare_time).clamp(0.0, 0.1)
            } else {
                0.016
            };
            self.last_flare_time.set(time_sec);
            let frame = self.corona_frame.get().wrapping_add(1);
            self.corona_frame.set(frame);
            let fade_step = (flare_dt * opts.corona_fade.max(0.0)).clamp(0.02, 1.0);
            let right = [view[0], view[4], view[8]];
            let up = [view[1], view[5], view[9]];
            glEnable(GL_BLEND);
            glBlendFunc(GL_ONE, GL_ONE);
            glDepthMask(0);
            glDisable(GL_DEPTH_TEST);
            glEnable(GL_TEXTURE_2D);
            if opts.coronas {
            let surf_flares = self.surfaces.iter()
                .filter(|surf| !surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)))
                .filter_map(|surf| surf.flare.as_ref().map(|flare| (flare, surf.mover, surf.rotator)));
            let entity_flares = self.map_effect_flares.iter().map(|flare| {
                (flare, flare.attached_lift, flare.attached_rotator)
            });
            for (flare, mover, rotator) in surf_flares.chain(entity_flares) {
                if !flare.enabled { continue; }
                let style_rgb = if opts.light_styles {
                    flare.light_style.map_or([1.0, 1.0, 1.0], |style_idx| {
                        if let Some(frames) = self.animated_light_styles.get(&style_idx)
                            && !frames.is_empty()
                        {
                            frames[(lightstyle_tick.rem_euclid(frames.len() as i64)) as usize]
                        } else {
                            let s = self
                                .light_styles
                                .iter()
                                .find(|s| s.style_index == style_idx)
                                .map_or(1.0, |s| if s.on { 1.0 } else { 0.0 });
                            [s, s, s]
                        }
                    })
                } else {
                    [1.0, 1.0, 1.0]
                };
                let lift = mover.and_then(|i| self.lifts.get(i));
                let mut center = flare.center;
                let mut normal = flare.normal;
                if let Some(rot) = rotator.and_then(|i| self.rotators.get(i)) {
                    center = rot.transform_point(center, time_sec);
                    let origin_xf = rot.transform_point([0.0; 3], time_sec);
                    let tip_xf = rot.transform_point(normal, time_sec);
                    normal = [tip_xf[0] - origin_xf[0], tip_xf[1] - origin_xf[1], tip_xf[2] - origin_xf[2]];
                }
                if let Some(lift) = lift {
                    for i in 0..3 { center[i] += lift.displacement()[i]; }
                }
                for i in 0..3 { center[i] += normal[i] * flare.offset; }
                let to_camera = std::array::from_fn::<_, 3, _>(|i| cam_pos[i] - center[i]);
                let distance = to_camera.iter().map(|v| v * v).sum::<f32>().sqrt();
                if distance <= 1.0 || !distance.is_finite() { continue; }

                let break_fade = flare_fade_factor(flare.fade_start_time, flare.fade_end_time, time_sec);
                let Some(visible) = point_depth_visibility(center, cam_pos, &view, &proj, &viewport, self)
                    else { continue };
                let mut state = flare.occlusion.get();
                let next_alpha = state.alpha(frame, time_sec, visible, opts.corona_fade);
                flare.occlusion.set(state);
                if next_alpha <= 0.001 { continue; }

                let normal_scale = if flare.emit_point { 1.0 } else {
                    (to_camera[0] * normal[0] + to_camera[1] * normal[1] + to_camera[2] * normal[2]) / distance
                };
                let rgb: [f32; 3] = std::array::from_fn(|i|
                    (flare.color[i] * style_rgb[i] * break_fade * normal_scale).clamp(0.0, 1.0) * next_alpha);
                glBindTexture(GL_TEXTURE_2D, flare.texture_id);
                glColor4f(rgb[0], rgb[1], rgb[2], 1.0);
                // EmitSpriteQuadVertices (0x2002f950): negative Scale scales linearly with distance.
                let half_size = if flare.scale < 0.0 {
                    distance * (-flare.scale) * 0.1
                } else if flare.scale > 0.0 {
                    flare.scale
                } else {
                    10.0
                };
                glBegin(GL_QUADS);
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let x = (u * 2.0 - 1.0) * half_size;
                    // The top of a corona samples v=0, as on spray billboards.
                    let y = (1.0 - v * 2.0) * half_size;
                    glTexCoord2f(u, v);
                    glVertex3f(center[0] + right[0] * x + up[0] * y,
                        center[1] + right[1] * x + up[1] * y,
                        center[2] + right[2] * x + up[2] * y);
                }
                glEnd();
            }
            }
            glEnable(GL_DEPTH_TEST);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // Persistent teleporter client_effect ("Teleporter" / Lens/a03 whirl spray)
            if opts.particles {
                let mut sprays = self.teleporter_sprays.borrow_mut();
                if !sprays.is_empty() {
                    for spray in sprays.iter_mut() {
                        spray.step(flare_dt, time_sec);
                    }
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE);
                    glDepthMask(0);
                    if self.teleporter_effect_texture != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, self.teleporter_effect_texture);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                    }
                    for spray in sprays.iter() {
                        for p in &spray.particles {
                            let pos = [
                                spray.emitter_origin[0] + p.position[0],
                                spray.emitter_origin[1] + p.position[1],
                                spray.emitter_origin[2] + p.position[2],
                            ];
                            glColor4f(
                                p.color[0].clamp(0.0, 1.0),
                                p.color[1].clamp(0.0, 1.0),
                                p.color[2].clamp(0.0, 1.0),
                                p.color[3].clamp(0.0, 1.0),
                            );
                            glBegin(GL_QUADS);
                            let half_size = p.size * 0.5;
                            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                                let x = (u * 2.0 - 1.0) * half_size;
                                let y = (v * 2.0 - 1.0) * half_size;
                                glTexCoord2f(u, v);
                                glVertex3f(
                                    pos[0] + right[0] * x + up[0] * y,
                                    pos[1] + right[1] * x + up[1] * y,
                                    pos[2] + right[2] * x + up[2] * y,
                                );
                            }
                            glEnd();
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // PolyBlend & AnimPolyBlend client_effect / map_effect sprites
            if !self.poly_blends.is_empty() {
                glEnable(GL_BLEND);
                glDepthMask(0);
                for pb in &self.poly_blends {
                    if !pb.enabled {
                        continue;
                    }
                    let attached = pb.attached_lift.is_some() || pb.attached_rotator.is_some();
                    let live_origin = if attached {
                        let mut origin = pb.origin;
                        if let Some(lift) = pb.attached_lift.and_then(|i| self.lifts.get(i)) {
                            for k in 0..3 {
                                origin[k] += lift.displacement()[k];
                            }
                        }
                        if let Some(rot) = pb.attached_rotator.and_then(|i| self.rotators.get(i)) {
                            origin = rot.transform_point(origin, time_sec);
                        }
                        origin
                    } else {
                        pb.origin
                    };
                    if pb.spec.no_depth_test && !pb.is_sky {
                        let visible = point_depth_visibility(live_origin, cam_pos, &view, &proj, &viewport, self).unwrap_or(false);
                        if step_fade_alpha(&pb.fade_alpha, visible, fade_step) <= 0.001 {
                            continue;
                        }
                    }
                    if attached {
                        let mut live = pb.clone();
                        live.origin = live_origin;
                        draw_poly_blend_instance(&live, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    } else {
                        draw_poly_blend_instance(pb, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                }
                glDepthMask(1);
                glDisable(GL_BLEND);
            }

            // Global SunFlares lens-flare chain (RendOGL.dll RenderGlobalSunFlareElements 0x20071d40)
            let mut sun_flare_dot = 0.0f32;
            if opts.lens_flares && !self.sun_flare.is_empty() {
                let forward = cam_forward;
                let dot = self.sun_dir[0] * forward[0]
                    + self.sun_dir[1] * forward[1]
                    + self.sun_dir[2] * forward[2];
                if dot > 0.2 {
                    let sun_end = [
                        cam_pos[0] + self.sun_dir[0] * 2000.0,
                        cam_pos[1] + self.sun_dir[1] * 2000.0,
                        cam_pos[2] + self.sun_dir[2] * 2000.0,
                    ];
                    let visible = match self.collision.trace_world_brush_texture_info(
                        cam_pos,
                        sun_end,
                        [0.0; 3],
                        [0.0; 3],
                        self.first_node,
                        CONTENTS_SOLID_MASK,
                    ) {
                        Ok((tr, texinfo)) => {
                            tr.fraction >= 0.99
                                || texinfo
                                    .and_then(|ti| usize::try_from(ti).ok())
                                    .is_some_and(|ti| {
                                        self.sky_texture_infos.get(ti).copied().unwrap_or(false)
                                    })
                        }
                        Err(_) => true,
                    };
                    if visible {
                        sun_flare_dot = dot;
                        let inv_dot = 1.0 / dot;
                        let sun_pt = [
                            cam_pos[0] + self.sun_dir[0] * inv_dot * 5.0,
                            cam_pos[1] + self.sun_dir[1] * inv_dot * 5.0,
                            cam_pos[2] + self.sun_dir[2] * inv_dot * 5.0,
                        ];
                        let center_pt = [
                            cam_pos[0] + forward[0] * 5.0,
                            cam_pos[1] + forward[1] * 5.0,
                            cam_pos[2] + forward[2] * 5.0,
                        ];
                        let axis = [
                            sun_pt[0] - center_pt[0],
                            sun_pt[1] - center_pt[1],
                            sun_pt[2] - center_pt[2],
                        ];
                        glDisable(GL_DEPTH_TEST);
                        glDepthMask(0);
                        glEnable(GL_BLEND);
                        glBlendFunc(GL_ONE, GL_ONE);
                        glEnable(GL_TEXTURE_2D);
                        for entry in &self.sun_flare {
                            let pos = [
                                center_pt[0] + axis[0] * entry.location,
                                center_pt[1] + axis[1] * entry.location,
                                center_pt[2] + axis[2] * entry.location,
                            ];
                            let half = entry.scale * 5.0;
                            let rx = [cam_right[0] * half, cam_right[1] * half, cam_right[2] * half];
                            let uy = [cam_up[0] * half, cam_up[1] * half, cam_up[2] * half];
                            glColor4f(entry.color[0], entry.color[1], entry.color[2], entry.color[3]);
                            glBindTexture(GL_TEXTURE_2D, entry.texture);
                            glBegin(GL_QUADS);
                            glTexCoord2f(0.0, 0.0);
                            glVertex3f(pos[0] - rx[0] - uy[0], pos[1] - rx[1] - uy[1], pos[2] - rx[2] - uy[2]);
                            glTexCoord2f(1.0, 0.0);
                            glVertex3f(pos[0] + rx[0] - uy[0], pos[1] + rx[1] - uy[1], pos[2] + rx[2] - uy[2]);
                            glTexCoord2f(1.0, 1.0);
                            glVertex3f(pos[0] + rx[0] + uy[0], pos[1] + rx[1] + uy[1], pos[2] + rx[2] + uy[2]);
                            glTexCoord2f(0.0, 1.0);
                            glVertex3f(pos[0] - rx[0] + uy[0], pos[1] - rx[1] + uy[1], pos[2] - rx[2] + uy[2]);
                            glEnd();
                        }
                        glDisable(GL_BLEND);
                        glDepthMask(1);
                        glEnable(GL_DEPTH_TEST);
                    }
                }
            }

            // Lamp-break flash: a brief corona matching the lamp's flare size/color that vanishes after a moment.
            {
                let mut flashes = self.break_flashes.borrow_mut();
                flashes.retain(|f| time_sec - f.start_time < BREAK_FLASH_SECONDS && time_sec >= f.start_time);
                if opts.coronas && !flashes.is_empty() {
                    glDisable(GL_DEPTH_TEST);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_2D);
                    for f in flashes.iter() {
                        let to_camera = std::array::from_fn::<_, 3, _>(|i| cam_pos[i] - f.center[i]);
                        let distance = to_camera.iter().map(|v| v * v).sum::<f32>().sqrt();
                        if distance <= 1.0 || !distance.is_finite() { continue; }
                        let half_size = if f.scale < 0.0 {
                            distance * (-f.scale) * 0.1
                        } else if f.scale > 0.0 {
                            f.scale
                        } else {
                            10.0
                        };
                        let center: [f32; 3] = std::array::from_fn(|i| f.center[i] + to_camera[i] / distance);
                        glBindTexture(GL_TEXTURE_2D, f.texture_id);
                        glColor4f(f.color[0].clamp(0.0, 1.0), f.color[1].clamp(0.0, 1.0), f.color[2].clamp(0.0, 1.0), 1.0);
                        glBegin(GL_QUADS);
                        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                            let x = (u * 2.0 - 1.0) * half_size;
                            let y = (v * 2.0 - 1.0) * half_size;
                            glTexCoord2f(u, v);
                            glVertex3f(center[0] + right[0] * x + up[0] * y,
                                center[1] + right[1] * x + up[1] * y,
                                center[2] + right[2] * x + up[2] * y);
                        }
                        glEnd();
                    }
                    glEnable(GL_DEPTH_TEST);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // The client has already integrated these tumbling casings.
            if !self.replay_brass.is_empty() && let Some(model) = &self.cartridge_model {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                apply_cull_mode(model.cull_mode);
                glPushMatrix();
                for &[x,y,z,a,b,c,d,e,f,g,h,i] in &self.replay_brass {
                    let world = [a,b,c,0., d,e,f,0., g,h,i,0., x,y,z,1.];
                    let basis = [cam_right, cam_up, cam_forward.map(|v| -v)];
                    glLoadIdentity();
                    glMultMatrixf(weapon_world_to_eye(world, basis, eff_cam_pos).as_ptr());
                    let (amb, direct, light) = self.sample_light_grid_and_dlights_scaled(
                        [x,y,z], &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                    if opts.enhanced_shadows {
                        stencil_batch(&model.mesh.vertices, model.mesh.faces.iter().copied(), bone_light(&world, light));
                        apply_cull_mode(model.cull_mode);
                        batch_shadows = true;
                    }
                    draw_lit_mesh::<true>(&model.mesh.vertices, &model.mesh.normals, &model.mesh,
                        amb, direct, bone_light(&world, light), [1.; 3], false);
                }
                glPopMatrix();
                glDisable(GL_CULL_FACE);
                if opts.enhanced_shadows { glDisable(GL_STENCIL_TEST); }
                glColor4f(1., 1., 1., 1.);
            }
            // Breakable debris fragments (GrenadeDebris.smd, ClientSpawnType6ModelFragment 0x100176b0).
            // Drawn opaque before surface marks and translucent particle sprays so burn marks and
            // additive/nearest fireballs are not overwritten or darkened.
            {
                let mut frags = self.debris_fragments.borrow_mut();
                if !frags.is_empty() {
                    let step_dt = flare_dt.min(0.05);
                    let mut i = 0;
                    while i < frags.len() {
                        frags[i].ttl -= step_dt;
                        if frags[i].ttl <= 0.0 {
                            frags.swap_remove(i);
                            continue;
                        }
                        if matches!(frags[i].kind, DebrisKind::Explosion { .. }) {
                            // The lab advances the engine at 20 Hz. Snapshot times
                            // are quantized and only drive trajectory evaluation.
                            self.step_explosion_fragment(&mut frags[i], time_sec, 0.05);
                            i += 1;
                            continue;
                        }
                        let vel_sq = frags[i].vel[0] * frags[i].vel[0]
                            + frags[i].vel[1] * frags[i].vel[1]
                            + frags[i].vel[2] * frags[i].vel[2];
                        if vel_sq > 0.0 {
                            let previous_pos = frags[i].pos;
                            frags[i].vel[2] -= 800.0 * step_dt;
                            for axis in 0..3 {
                                let mut next = frags[i].pos;
                                next[axis] += frags[i].vel[axis] * step_dt;
                                if !self.point_solid(frags[i].pos) && self.point_solid(next) {
                                    let was_falling = axis == 2 && frags[i].vel[2] < 0.0;
                                    if !frags[i].bounced_once {
                                        if frags[i].kind == DebrisKind::Cartridge {
                                            frags[i].bounced_once = true;
                                            self.pending_brass_sounds.borrow_mut().push(frags[i].pos);
                                        } else if matches!(frags[i].kind, DebrisKind::Gib(_) | DebrisKind::RobotGib(_)) {
                                            frags[i].bounced_once = true;
                                            // `ClientSpawnMovingModelWithRandomLifetime` (0x10011cf0) sets
                                            // `nBounce_sound_media_id = 0x21` (`Misc/gib_sound.wav`);
                                            // `ClientPlayObjectCollisionSound` (0x100173d0) plays it once on first bounce.
                                            self.pending_gib_sounds.borrow_mut().push(frags[i].pos);
                                            if opts.show_blood && opts.bullet_marks {
                                                let (hit_pos, normal) = if let Ok(hit) = self.trace_world_box(frags[i].pos, next, [0.0; 3], [0.0; 3])
                                                    && hit.fraction < 1.0
                                                    && !hit.start_solid
                                                {
                                                    (
                                                        std::array::from_fn(|k| frags[i].pos[k] + (next[k] - frags[i].pos[k]) * hit.fraction),
                                                        hit.normal,
                                                    )
                                                } else {
                                                    let mut n = [0.0f32; 3];
                                                    n[axis] = if frags[i].vel[axis] > 0.0 { -1.0 } else { 1.0 };
                                                    (frags[i].pos, n)
                                                };
                                                let mut seed = self.break_seed.get();
                                                let rad = 16.0 + (((lcg_next(&mut seed) >> 16) & 0x1f) as f32);
                                                self.break_seed.set(seed);
                                                let kind = if matches!(frags[i].kind, DebrisKind::RobotGib(_)) {
                                                    SurfaceMarkKind::Oil
                                                } else {
                                                    SurfaceMarkKind::Blood
                                                };
                                                self.project_surface_mark(hit_pos, normal, rad, kind, [1.0; 4]);
                                            }
                                        }
                                    }
                                    let bounce = frags[i].restitution;
                                    frags[i].vel[0] *= bounce;
                                    frags[i].vel[1] *= bounce;
                                    frags[i].vel[2] *= bounce;
                                    frags[i].vel[axis] = -frags[i].vel[axis];
                                    if was_falling && frags[i].vel[2] < 40.0 {
                                        frags[i].vel = [0.0; 3];
                                        frags[i].avel = [0.0; 3];
                                        break;
                                    }
                                } else {
                                    frags[i].pos[axis] = next[axis];
                                }
                            }
                            for axis in 0..3 {
                                frags[i].angles[axis] += frags[i].avel[axis] * step_dt;
                            }
                            let emit_cartridge = opts.smoke_trails && opts.brass_trail && frags[i].kind == DebrisKind::Cartridge && frags[i].vel != [0.0; 3];
                            let emit_debris = opts.smoke_trails && frags[i].kind == DebrisKind::Debris && frags[i].vel != [0.0; 3];
                            // OG ClientUpdateTrajectoryTrailEffects (0x10007f60) / ClientEmitTrajectoryMediaTrail
                            // (0x10007e50): emits BloodTrail0 (0x17) / BloodTrail1 (0x57) every 0.15s while
                            // moving, radius=20.0, life=2.0s, total descent=50.0,
                            // and stops after the first bounce (ClientHandleObjectBounce 0x100172b0 sets
                            // nCollision_mark_media_id = -1).
                            let emit_gib_trail = opts.show_blood
                                && !frags[i].bounced_once
                                && matches!(frags[i].kind, DebrisKind::Gib(_) | DebrisKind::RobotGib(_))
                                && frags[i].vel != [0.0; 3];
                            if emit_gib_trail {
                                frags[i].trail_accum += step_dt;
                                if frags[i].trail_accum >= BloodTrail::INTERVAL {
                                    frags[i].trail_accum -= BloodTrail::INTERVAL;
                                    let lag = frags[i].trail_accum.min(step_dt);
                                    let t = if step_dt > 0.0 { lag / step_dt } else { 0.0 };
                                    let pos = std::array::from_fn(|a| frags[i].pos[a] + (previous_pos[a] - frags[i].pos[a]) * t);
                                    let kind = if matches!(frags[i].kind, DebrisKind::RobotGib(_)) {
                                        WorldEffectKind::OilTrail
                                    } else {
                                        WorldEffectKind::BloodTrail
                                    };
                                    self.spawn_world_effect(kind, pos, None, time_sec - lag);
                                }
                            } else if emit_cartridge || emit_debris {
                                frags[i].trail_accum += step_dt;
                                if frags[i].trail_accum >= 0.06 {
                                    frags[i].trail_accum -= 0.06;
                                    let mut seed = self.break_seed.get();
                                    let angle_deg = (lcg_unit_f32(&mut seed) - 0.5) * 720.0;
                                    self.break_seed.set(seed);
                                    // ClientUpdateTrajectoryTrailEffects (0x10007f60):
                                    // brass uses flags=0x212 (growth nibble 1), debris uses 0x242 (growth nibble 4).
                                    let (radius, grow_per_frame, life) = if emit_cartridge {
                                        (5.0, 1.0, 0.5)
                                    } else {
                                        (30.0, 4.0, 0.4)
                                    };
                                    self.smoke_puffs.borrow_mut().push(SmokeTrailPuff {
                                        pos: frags[i].pos,
                                        radius,
                                        grow_per_frame,
                                        angle_rad: angle_deg.to_radians(),
                                        start_time: time_sec,
                                        end_time: time_sec + life,
                                        alpha: 0.4,
                                        is_bubble: false,
                                    });
                                }
                            }
                        }
                        i += 1;
                    }
                    for f in frags.iter() {
                        let frag_model = match f.kind {
                            DebrisKind::Debris | DebrisKind::Explosion { .. } => self.debris_model.as_ref(),
                            DebrisKind::Cartridge => self.cartridge_model.as_ref(),
                            DebrisKind::Gib(idx) => self.gib_models.get(idx),
                            DebrisKind::RobotGib(idx) => self.robot_gib_models.get(idx).or_else(|| self.gib_models.get(idx)),
                        };
                        if let Some(model) = frag_model {
                            if matches!(f.kind, DebrisKind::Explosion { .. }) {
                                let ([a,b,c], [d,e,g], [h,i,j]) = portal_angles_to_basis(f.angles);
                                let [x,y,z] = f.pos;
                                let world = [a,b,c,0., -d,-e,-g,0., h,i,j,0., x,y,z,1.];
                                let basis = [cam_right, cam_up, cam_forward.map(|v| -v)];
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                                apply_cull_mode(model.cull_mode);
                                glPushMatrix();
                                glLoadIdentity();
                                glMultMatrixf(weapon_world_to_eye(world, basis, eff_cam_pos).as_ptr());
                                // GrenadeDebris uses RgbGen Identity.
                                glColor4f(1., 1., 1., 1.);
                                draw_smd_triangles(&model.mesh.vertices, &model.mesh);
                                glPopMatrix();
                                glDisable(GL_CULL_FACE);
                                glColor4f(1., 1., 1., 1.);
                                continue;
                            }
                            let (amb, dir_col, _) = self.sample_light_grid_and_dlights_scaled(f.pos, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                            let shade = [
                                (amb[0] + dir_col[0] * 0.5).clamp(0.15, 1.0),
                                (amb[1] + dir_col[1] * 0.5).clamp(0.15, 1.0),
                                (amb[2] + dir_col[2] * 0.5).clamp(0.15, 1.0),
                            ];
                            if model.texture_id != 0 {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                                glColor4f(shade[0], shade[1], shade[2], 1.0);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                                glColor4f(shade[0], shade[1], shade[2], 1.0);
                            }
                            glPushMatrix();
                            glTranslatef(f.pos[0], f.pos[1], f.pos[2]);
                            glRotatef(f.angles[0], 1.0, 0.0, 0.0);
                            glRotatef(f.angles[1], 0.0, 1.0, 0.0);
                            glRotatef(f.angles[2], 0.0, 0.0, 1.0);
                            glBegin(GL_TRIANGLES);
                            for (verts, uvs) in &model.mesh.faces {
                                for k in 0..3 {
                                    let v = model.mesh.vertices[verts[k] as usize];
                                    let uv = model.mesh.texcoords[uvs[k] as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v[0], v[1], v[2]);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                    }
                    glDisable(GL_BLEND);
                    glDepthMask(1);
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                }
            }

            // Projected surface marks (ClientRenderAndExpireMarks 0x1000b200) and HBExpWave rings.
            // Drawn before particle sprays so multiplicative burn marks do not darken explosion sparks/fire.
            {
                let mut marks = self.surface_marks.borrow_mut();
                marks.retain(|m| time_sec <= m.spawn_time + m.lifetime);
                let mut waves = self.hb_waves.borrow_mut();
                waves.retain(|w| time_sec < w.start_time + w.duration);
                if (opts.bullet_marks && !marks.is_empty()) || !waves.is_empty() {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_2D);
                    if opts.bullet_marks && !marks.is_empty() {
                        glEnable(GL_POLYGON_OFFSET_FILL);
                        glPolygonOffset(-1.0, -1.0);
                        let mut last_tex = 0u32;
                        let mut last_alpha_blend = true;
                        for mark in marks.iter_mut() {
                            if mark.fade_alpha_only && !opts.show_blood { continue; }
                            if mark.tex_id == 0 || (!opts.no_vis && !self.clusters_visible_with_portals(pvs_cam_pos, mark.origin, opts.portals)) {
                                continue;
                            }
                            self.update_pool_geometry(mark, time_sec);
                            if mark.fade_alpha_only != last_alpha_blend {
                                if mark.fade_alpha_only {
                                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                                } else {
                                    // Effectors/MARK.ses & weapon_actions.ses: S/bullet_mrk, S/burn_med_mrk, HB_mark.
                                    glBlendFunc(GL_ZERO, GL_ONE_MINUS_SRC_COLOR);
                                }
                                last_alpha_blend = mark.fade_alpha_only;
                            }
                            let remaining = (mark.spawn_time + mark.lifetime) - time_sec;
                            let fade = if remaining < 4.0 { (remaining / 4.0).clamp(0.0, 1.0) } else { 1.0 };
                            let mut c = mark.color;
                            if mark.fade_alpha_only {
                                c[3] *= fade;
                            } else {
                                c[0] *= fade;
                                c[1] *= fade;
                                c[2] *= fade;
                            }
                            if mark.tex_id != last_tex {
                                glBindTexture(GL_TEXTURE_2D, mark.tex_id);
                                last_tex = mark.tex_id;
                            }
                            glColor4f(c[0], c[1], c[2], c[3]);
                            self.draw_mark_polygons(&mark.polygons, time_sec);
                        }
                        if !last_alpha_blend {
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        }
                        glDisable(GL_POLYGON_OFFSET_FILL);
                    }
                    if !waves.is_empty() {
                        // ClientSpawnSpriteEffectAndSound (0x10017e20) sets nSprite_kind = 2,
                        // so ClientUpdateAndQueueSpriteEffects (0x10014010) projects HBExpWave
                        // via ClientProjectSurfaceMark rather than drawing an unclipped quad.
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        glEnable(GL_POLYGON_OFFSET_FILL);
                        glPolygonOffset(-1.0, -1.0);
                        let mut last_tex = 0u32;
                        for w in waves.iter_mut() {
                            if w.last_step_time != Some(time_sec) {
                                w.radius += w.grow_per_frame;
                                w.last_step_time = Some(time_sec);
                            }
                            let age = (time_sec - w.start_time).max(0.0);
                            let frac = (age / w.duration).clamp(0.0, 1.0);
                            let r = w.radius;
                            let c0 = (w.color[0].clamp(0.0, 1.0) * 255.0).trunc() / 255.0;
                            let c1 = (w.color[1].clamp(0.0, 1.0) * 255.0).trunc() / 255.0;
                            let c2 = (w.color[2].clamp(0.0, 1.0) * 255.0).trunc() / 255.0;
                            let alpha = (w.color[3] * (1.0 - frac)).clamp(0.0, 1.0);
                            let alpha_b = (alpha * 255.0).trunc() / 255.0;
                            if alpha_b <= 0.0 || w.tex_id == 0 {
                                continue;
                            }
                            let polys = self.clip_surface_mark_polys_exact(w.origin, w.normal, r, w.rot_angle.sin_cos());
                            if polys.is_empty() {
                                continue;
                            }
                            if w.tex_id != last_tex {
                                glBindTexture(GL_TEXTURE_2D, w.tex_id);
                                last_tex = w.tex_id;
                            }
                            glColor4f(c0, c1, c2, alpha_b);
                            for poly in &polys {
                                if poly.verts.len() < 3 { continue; }
                                let has_xform = poly.mover.is_some() || poly.rotator.is_some();
                                if has_xform {
                                    glPushMatrix();
                                    if let Some(lift) = poly.mover.and_then(|i| self.lifts.get(i)) {
                                        let t = lift.translation();
                                        glTranslatef(t[0], t[1], t[2]);
                                    }
                                    if let Some(rot) = poly.rotator.and_then(|i| self.rotators.get(i)) {
                                        glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                                        glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                                        glTranslatef(-rot.origin[0], -rot.origin[1], -rot.origin[2]);
                                    }
                                }
                                glBegin(GL_TRIANGLES);
                                let (p0, uv0) = poly.verts[0];
                                for tri in poly.verts[1..].windows(2) {
                                    glTexCoord2f(uv0[0], uv0[1]);
                                    glVertex3f(p0[0], p0[1], p0[2]);
                                    glTexCoord2f(tri[0].1[0], tri[0].1[1]);
                                    glVertex3f(tri[0].0[0], tri[0].0[1], tri[0].0[2]);
                                    glTexCoord2f(tri[1].1[0], tri[1].1[1]);
                                    glVertex3f(tri[1].0[0], tri[1].0[1], tri[1].0[2]);
                                }
                                glEnd();
                                if has_xform {
                                    glPopMatrix();
                                }
                            }
                        }
                        glDisable(GL_POLYGON_OFFSET_FILL);
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                }
            }

            // ShockWave sorts before the spray batches. Its alpha therefore
            // comes from the previous frame, even when SonicCloud is active.
            if opts.particles && !wave_order.is_empty()
                && let Some(material) = &self.impact_anims.shock_wave
            {
                let effects = self.world_effects.borrow();
                let alpha = self.spray_alpha.borrow();
                glEnable(GL_BLEND);
                glDepthMask(0);
                for (slot, &index) in wave_order.iter().enumerate() {
                    if let MovingWorldEffect::ShockWave(wave) = &effects[index] {
                        wave.draw(material, cam_pos, opts.material_time.unwrap_or(time_sec),
                            wave_normals.get(slot * 16..).unwrap_or_default(),
                            alpha.get(slot * 4..).unwrap_or_default());
                    }
                }
                glDepthMask(1);
                glDisable(GL_BLEND);
                glColor4f(1., 1., 1., 1.);
            }

            // Scripted sprays. Spawn bursts also appear in Low (NoParticles=1).
            {
                let mut sprays = self.particle_sprays.borrow_mut();
                sprays.retain(|s| !s.finished());
                if !sprays.is_empty() && (opts.particles || sprays.iter().any(|s| s.player_spawn)) {
                    for spray in sprays.iter_mut() {
                        if !spray.enabled || (!opts.particles && !spray.player_spawn) {
                            continue;
                        }
                        if spray.attached_lift.is_some() || spray.attached_rotator.is_some() {
                            let mut origin = spray.base_origin;
                            if let Some(lift) = spray.attached_lift.and_then(|i| self.lifts.get(i)) {
                                for k in 0..3 {
                                    origin[k] += lift.displacement()[k];
                                }
                            }
                            if let Some(rot) = spray.attached_rotator.and_then(|i| self.rotators.get(i)) {
                                origin = rot.transform_point(origin, time_sec);
                            }
                            spray.emitter_origin = origin;
                        }
                        spray.step_with_time(flare_dt, material_time, &mut self.spray_rng.borrow_mut());
                    }
                    let mut order: Vec<usize> = (0..sprays.len()).collect();
                    order.sort_by_key(|&i| sprays[i].config.sort_order);
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    for idx in order {
                        let spray = &sprays[idx];
                        if !spray.enabled || (!opts.particles && !spray.player_spawn) || spray.particles.is_empty() { continue; }
                        let simple = |mode| matches!(mode, ParticleSprayMode::Lines | ParticleSprayMode::Points);
                        let secondary = spray.config.collide_plane.as_ref().map(|c| &c.sparks);
                        // Line and point widths are screen-space; the world bounds
                        // only enclose their centerlines, so keep them at wall edges.
                        let use_wall = !simple(spray.config.mode) && !secondary.is_some_and(|s| simple(s.mode));
                        if !opts.no_cull && spray.outside_view(|lo, hi| {
                            aabb_outside_frustum(&frustum_planes, lo, hi)
                                || aabb_behind_clip_plane(far_plane, lo, hi)
                                || (use_wall && walls.as_ref().is_some_and(|w| w.hides(lo, hi)))
                        }) { continue; }
                        glBlendFunc(spray.config.blend_src, spray.config.blend_dst);
                        let separate = !simple(spray.config.mode) && secondary.is_some_and(|s| simple(s.mode));
                        let render_stage = |is_spark: bool,
                                            mode: ParticleSprayMode,
                                            smooth: bool,
                                            size: f32,
                                            segm_offs: f32,
                                            segms_max: usize| {
                            // A map client_effect has no beam endpoint. Its pool
                            // still advances, but it cannot draw a free spray.
                            if mode == ParticleSprayMode::Beam && spray.client_effect.is_some() { return; }
                            let mut active = spray.particles.iter().rev().filter(|p| !separate || p.is_spark == is_spark).peekable();
                            if active.peek().is_none() { return; }
                            if !simple(mode) {
                                let texture = spray.config.sequence.as_ref().and_then(|seq| {
                                    let i = crate::renderer::formats::resource::wall_sequence_frame(
                                        material_time, seq.frame_seconds, spray.sequence_ids.len())?;
                                    spray.sequence_ids.get(i).copied()
                                }).filter(|&id| id != 0).unwrap_or(spray.texture_id);
                                if texture != 0 {
                                    glEnable(GL_TEXTURE_2D);
                                    glBindTexture(GL_TEXTURE_2D, texture);
                                } else {
                                    glDisable(GL_TEXTURE_2D);
                                }
                                // RendOGL 2002dd70 combines the camera axes once,
                                // then scales the four corners only when size changes.
                                let top_left: [f32; 3] = std::array::from_fn(|i| up[i] - right[i]);
                                let top_right: [f32; 3] = std::array::from_fn(|i| up[i] + right[i]);
                                let corners = [top_left, top_right, top_left.map(|v| -v), top_right.map(|v| -v)];
                                let mut previous_size = f32::NAN;
                                let mut offsets = [[0.0; 3]; 4];
                                // Keep small segment offsets in emitter space until
                                // the modelview transform, even far from world zero.
                                let [x, y, z] = spray.emitter_origin;
                                glPushMatrix();
                                if let Some(view) = captured_view {
                                    let mut world = [0.; 16];
                                    world[0] = 1.;
                                    world[5] = 1.;
                                    world[10] = 1.;
                                    world[12..].copy_from_slice(&[x,y,z,1.]);
                                    glLoadIdentity();
                                    glMultMatrixf(crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world).as_ptr());
                                } else { glTranslatef(x, y, z); }
                                let mut alpha = self.spray_alpha.borrow_mut();
                                let mut cursor = 0;
                                glBegin(GL_TRIANGLES);
                                for p in active {
                                    let [r, g, b, a] = spray.config.fixed_rgba.unwrap_or_else(||
                                        p.color.map(packed_light));
                                    glColor4f(r, g, b, a);
                                    if previous_size != p.size {
                                        offsets = corners.map(|corner| corner.map(|v| v * (p.size * 0.5)));
                                        previous_size = p.size;
                                    }
                                    let (mode, stack, spacing, limit) = if p.is_spark && let Some(s) = secondary {
                                        (s.mode, s.stack_size, s.segm_offs, s.segms_max)
                                    } else {
                                        (mode, spray.config.stack_size, segm_offs, segms_max)
                                    };
                                    let (start, step, num_segs) = if mode == ParticleSprayMode::Polygons {
                                        (p.position, [0.0; 3], 1)
                                    } else {
                                        p.segments(stack, spacing, limit)
                                    };
                                    let mut seg_pos = start;
                                    for _ in 0..num_segs {
                                        // A later ShockWave batch consumes the separate color
                                        // buffer. Preserve its untouched tail across draws.
                                        if cursor < 256 * 4 {
                                            if cursor < alpha.len() { alpha[cursor] = a; } else { alpha.push(a); }
                                            cursor += 1;
                                        }
                                        let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                                        // Keep the upper-left to lower-right diagonal and
                                        // submit each triangle's lower corner first. Even a
                                        // cyclic shift changes texel rounding on clipped snow.
                                        for i in [2, 0, 1, 3, 0, 2] {
                                            let (u, v) = uv[i];
                                            let offset = offsets[i];
                                            glTexCoord2f(u, v);
                                            glVertex3f(
                                                seg_pos[0] + offset[0],
                                                seg_pos[1] + offset[1],
                                                seg_pos[2] + offset[2],
                                            );
                                        }
                                        seg_pos[0] += step[0];
                                        seg_pos[1] += step[1];
                                        seg_pos[2] += step[2];
                                    }
                                }
                                glEnd();
                                glPopMatrix();
                                return;
                            }
                            glDisable(GL_TEXTURE_2D);
                            let is_lines = mode == ParticleSprayMode::Lines;
                            let [x, y, z] = spray.emitter_origin;
                            glPushMatrix();
                            glTranslatef(x, y, z);
                            if is_lines {
                                if smooth { glEnable(GL_LINE_SMOOTH); }
                                glLineWidth(size.max(1.0));
                                glBegin(GL_LINES);
                            } else {
                                if smooth { glEnable(GL_POINT_SMOOTH); }
                                glPointSize(size.max(1.0));
                                glBegin(GL_POINTS);
                            }
                            // 20076f50 draws the complete active list once for
                            // point/line sprays, including collision sparks.
                            for p in active {
                                if is_lines {
                                    glColor4f(p.prev_color[0], p.prev_color[1], p.prev_color[2], p.prev_color[3]);
                                    glVertex3f(p.history[0][0], p.history[0][1], p.history[0][2]);
                                }
                                glColor4f(p.color[0], p.color[1], p.color[2], p.color[3]);
                                glVertex3f(p.position[0], p.position[1], p.position[2]);
                            }
                            glEnd();
                            glPopMatrix();
                            if is_lines {
                                glLineWidth(1.0);
                                if smooth { glDisable(GL_LINE_SMOOTH); }
                            } else {
                                glPointSize(1.0);
                                if smooth { glDisable(GL_POINT_SMOOTH); }
                            }
                        };
                        let cfg = &spray.config;
                        render_stage(false, cfg.mode, cfg.smooth, cfg.size, cfg.segm_offs, cfg.segms_max);
                        if separate && let Some(s) = secondary {
                            render_stage(true, s.mode, s.smooth, s.size, s.segm_offs, s.segms_max);
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // Debris smoke trail puffs (smtrail1_sp) + underwater bubbles (waterBubble0.ses 0x27)
            if opts.particles {
                let mut puffs = self.smoke_puffs.borrow_mut();
                puffs.retain(|p| time_sec >= p.start_time && time_sec < p.end_time);
                if !puffs.is_empty() {
                    let step_dt = flare_dt.min(0.05);
                    for p in puffs.iter_mut() {
                        if p.is_bubble {
                            p.pos[2] += 6.0 * step_dt;
                        } else {
                            p.radius += p.grow_per_frame * (step_dt * 60.0);
                        }
                    }
                    let bubble_tex = self.impact_anims.water_bubble.as_ref().and_then(|(_, f)| f.first().copied()).unwrap_or(0);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    for draw_bubbles in [false, true] {
                        let tex = if draw_bubbles { bubble_tex } else { self.smoke_trail_texture };
                        if tex != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, tex);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                        }
                        glBegin(GL_QUADS);
                        for p in puffs.iter().filter(|p| p.is_bubble == draw_bubbles) {
                            let t = ((time_sec - p.start_time) / (p.end_time - p.start_time)).clamp(0.0, 1.0);
                            let a = p.alpha * (1.0 - t);
                            if a <= 0.001 { continue; }
                            glColor4f(1.0, 1.0, 1.0, a);
                            let (s, c) = p.angle_rad.sin_cos();
                            // RenderQueuedBillboardsAndBeamQuads (0x20046ca0): flRadius is quad half-extent.
                            let half = p.radius;
                            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                                let lx = (u * 2.0 - 1.0) * half;
                                let ly = (v * 2.0 - 1.0) * half;
                                let rx = lx * c - ly * s;
                                let ry = lx * s + ly * c;
                                glTexCoord2f(u, v);
                                glVertex3f(
                                    p.pos[0] + right[0] * rx + up[0] * ry,
                                    p.pos[1] + right[1] * rx + up[1] * ry,
                                    p.pos[2] + right[2] * rx + up[2] * ry,
                                );
                            }
                        }
                        glEnd();
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // ShadowMark (0x40, ClientProjectObjectShadowMark 0x1000f5d0) +
            // WakeMark (0x3f, ClientEmitPlayerMuzzleOrWaterEffect 0x1000f840)
            {
                let has_shadow = self.impact_anims.mark_shadow != 0;
                let has_wake = self.impact_anims.mark_wake != 0;
                if has_shadow || has_wake {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_2D);
                    if has_shadow && opts.show_shadows && !opts.enhanced_shadows {
                        // Effectors/MARK.ses: ShadowMark uses Blend 'ZERO ONE_MINUS_SRC_COLOR'.
                        // OG ClientProjectObjectShadowMark (0x1000f5d0) disables ShadowMark when
                        // stencil shadows (`r_shadows` / `enhanced_shadows`) are active.
                        glBlendFunc(GL_ZERO, GL_ONE_MINUS_SRC_COLOR);
                        glBindTexture(GL_TEXTURE_2D, self.impact_anims.mark_shadow);
                        let draw_shadow = |x: f32, y: f32, z: f32, f: f32, yaw_deg: f32| {
                            let (sy, cy) = yaw_deg.to_radians().sin_cos();
                            let r = 34.0f32;
                            let rx = cy * r;
                            let ry = sy * r;
                            let ux = -sy * r;
                            let uy = cy * r;
                            glColor4f(f, f, f, 1.0);
                            glBegin(GL_QUADS);
                            glTexCoord2f(0.0, 0.0);
                            glVertex3f(x - rx - ux, y - ry - uy, z);
                            glTexCoord2f(1.0, 0.0);
                            glVertex3f(x + rx - ux, y + ry - uy, z);
                            glTexCoord2f(1.0, 1.0);
                            glVertex3f(x + rx + ux, y + ry + uy, z);
                            glTexCoord2f(0.0, 1.0);
                            glVertex3f(x - rx + ux, y - ry + uy, z);
                            glEnd();
                        };
                        if opts.third_person_player_death.is_none() {
                            let (sx, sy, sz, yaw, trace_dist) = if let Some((pfeet, pyaw, _, _)) = opts.third_person_player {
                                (pfeet[0], pfeet[1], pfeet[2] + 2.0, pyaw + 90.0, 128.0)
                            } else {
                                (cam_pos[0], cam_pos[1], cam_pos[2], 0.0, 183.0)
                            };
                            let start = [sx, sy, sz];
                            let end = [sx, sy, sz - trace_dist];
                            if let Ok(hit) = self.trace_world_box(start, end, [-15.0, -15.0, 0.0], [15.0, 15.0, 2.0])
                                && hit.fraction < 1.0
                            {
                                let z = start[2] + (end[2] - start[2]) * hit.fraction + 1.0;
                                let f = (1.0 - hit.fraction).clamp(0.0, 1.0);
                                draw_shadow(sx, sy, z, f, yaw);
                            }
                        }
                        glEnable(GL_POLYGON_OFFSET_FILL);
                        glPolygonOffset(-1.0, -1.0);
                        for bot in &self.bots {
                            if bot.health <= 0
                                || (!opts.no_vis && !self.clusters_visible_with_portals(pvs_cam_pos, bot.feet, opts.portals))
                            {
                                continue;
                            }
                            let start = bot.feet;
                            let end = [bot.feet[0], bot.feet[1], bot.feet[2] - 128.0];
                            if let Ok(hit) = self.trace_world_box(start, end, [-15.0, -15.0, 0.0], [15.0, 15.0, 2.0])
                                && hit.fraction < 1.0
                            {
                                // ClientProjectObjectShadowMark adds one to out_ground_z
                                // only. The actual decal projects from the trace endpoint.
                                let pos = [start[0], start[1], start[2] - 128.0 * hit.fraction];
                                let f = f32::from(((1.0 - hit.fraction) * 255.0) as u8) / 255.0;
                                glColor4f(f, f, f, 1.0);
                                // Rounding yaw to f32 radians shifts the clipped
                                // floor UVs even for a quarter turn.
                                let polys = self.clip_surface_mark_polys_exact(
                                    pos, hit.normal, 34.0, axis_sin_cos(bot.yaw),
                                );
                                self.draw_mark_polygons(&polys, time_sec);
                            }
                        }
                        glDisable(GL_POLYGON_OFFSET_FILL);
                    }
                    if has_wake && opts.water_splashes {
                        use crate::frontend::gl_backend::{
                            GL_CLAMP_TO_EDGE, GL_REPEAT, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T,
                        };
                        use crate::renderer::formats::resource::apply_texcoord_mods;
                        // Effectors/MARK.ses: WakeMark uses blend 'ONE ONE', ClampTexCoords,
                        // two counter-rotating/stretching layers, and wave brightness.
                        glBlendFunc(GL_ONE, GL_ONE);
                        glBindTexture(GL_TEXTURE_2D, self.impact_anims.mark_wake);
                        let player_feet = [cam_pos[0], cam_pos[1], cam_pos[2] - 50.0];
                        let wake_positions: Vec<[f32; 3]> = std::iter::once(player_feet)
                            .chain(self.bots.iter().filter(|b| b.health > 0).map(|b| b.feet))
                            .filter_map(|feet| {
                                ((self.point_contents([feet[0], feet[1], feet[2] + 4.0]) & 0x38) != 0
                                    && (self.point_contents([feet[0], feet[1], feet[2] + 55.0]) & 0x38) == 0)
                                    .then(|| {
                                        self.collision
                                            .trace_world_brushes(
                                                [feet[0], feet[1], feet[2] + 55.0],
                                                [feet[0], feet[1], feet[2] + 4.0],
                                                [0.0; 3],
                                                [0.0; 3],
                                                self.first_node,
                                                0x38,
                                            )
                                            .ok()
                                            .filter(|hit| hit.fraction < 1.0)
                                            .map(|hit| [feet[0], feet[1], (feet[2] + 55.0) - 51.0 * hit.fraction + 0.5])
                                    })
                                    .flatten()
                            })
                            .collect();
                        if !wake_positions.is_empty() {
                            if self.impact_anims.mark_wake_layers.is_empty() {
                                glColor4f(1.0, 1.0, 1.0, 1.0);
                                glBegin(GL_QUADS);
                                for center in &wake_positions {
                                    for (dx, dy, u, v) in [
                                        (-32.0, -32.0, 0.0, 0.0),
                                        (-32.0, 32.0, 0.0, 1.0),
                                        (32.0, 32.0, 1.0, 1.0),
                                        (32.0, -32.0, 1.0, 0.0),
                                    ] {
                                        glTexCoord2f(u, v);
                                        glVertex3f(center[0] + dx, center[1] + dy, center[2]);
                                    }
                                }
                                glEnd();
                            } else {
                                for layer in &self.impact_anims.mark_wake_layers {
                                    if layer.clamp_tex_coords {
                                        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                                        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
                                    }
                                    let bright = layer
                                        .rgb_wave
                                        .map(|w| w.eval(material_time).clamp(0.0, 1.0))
                                        .unwrap_or(1.0);
                                    glColor4f(bright, bright, bright, 1.0);
                                    glBegin(GL_QUADS);
                                    for center in &wake_positions {
                                        for (dx, dy, u, v) in [
                                            (-32.0, -32.0, 0.0, 0.0),
                                            (-32.0, 32.0, 0.0, 1.0),
                                            (32.0, 32.0, 1.0, 1.0),
                                            (32.0, -32.0, 1.0, 0.0),
                                        ] {
                                            let pos = [center[0] + dx, center[1] + dy, center[2]];
                                            let uv = apply_texcoord_mods([u, v], pos, material_time, &layer.tc_mods);
                                            glTexCoord2f(uv[0], uv[1]);
                                            glVertex3f(pos[0], pos[1], pos[2]);
                                        }
                                    }
                                    glEnd();
                                    if layer.clamp_tex_coords {
                                        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
                                        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
                                    }
                                }
                            }
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // Pass 5: Projectiles and impact sparks
            let cam_right = [view[0], view[4], view[8]];
            let cam_up = [view[1], view[5], view[9]];
            self.draw_projectiles_and_effects_lit(
                projectiles,
                impacts,
                cam_pos,
                cam_right,
                cam_up,
                time_sec,
                &opts,
                &dlights,
                self.hand_models.get(active_weapon).and_then(Option::as_ref)
                    .and_then(|hand| hand.view.as_ref()).filter(|_| opts.show_weapon && !opts.no_mesh_model),
                waves,
            );

            if opts.particles {
                let mut curved = self.curved_effects.borrow_mut();
                for c in curved.iter_mut() {
                    if (c.flags & 0x10) != 0 && (time_sec - c.start_time) / c.duration.max(1e-4) > 0.75 {
                        c.flags ^= 0x10;
                        c.start_time = time_sec;
                    }
                }
                curved.retain(|c| time_sec < c.start_time + c.duration);
                if !curved.is_empty() {
                    glDisable(GL_CULL_FACE);
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    for (c_idx, c) in curved.iter_mut().enumerate() {
                        // ClientUpdateCurvedSpriteEffect (0x10013670): integrate control points
                        // and radius once per client frame with disp = dt*dt*0.5 + dt.
                        if c.last_step_time != Some(time_sec) {
                            let dt = c.fixed_step.unwrap_or_else(|| match c.last_step_time {
                                Some(prev) => (f64::from(time_sec) - f64::from(prev)).clamp(0.0, 0.1),
                                None => (f64::from(time_sec) - f64::from(c.start_time)).clamp(0.0, 0.1),
                            });
                            let disp = dt * dt * 0.5 + dt;
                            for k in 0..3 {
                                c.p1[k] = (f64::from(c.p1[k]) + disp * f64::from(c.v1[k])) as f32;
                                c.p2[k] = (f64::from(c.p2[k]) + disp * f64::from(c.v2[k])) as f32;
                            }
                            c.radius = (f64::from(c.radius) + dt * f64::from(c.radius_rate)).max(0.0) as f32;
                            c.last_step_time = Some(time_sec);
                        }
                        let age = (time_sec - c.start_time).max(0.0);
                        let frac = (age / c.duration.max(1e-6)).clamp(0.0, 1.0);
                        let w0 = (1.0 - frac) * c.u_start;
                        let w1 = frac * c.u_end;
                        let mut fade_mix = w0 + w1;
                        if (c.flags & 0x2) != 0 {
                            fade_mix += fade_mix * 0.5 * (f64::from(age) * std::f64::consts::TAU).sin() as f32;
                        }
                        fade_mix = fade_mix.clamp(0.0, 1.0);
                        if (c.flags & 0x4) != 0 {
                            let h = time_sec.to_bits().wrapping_mul(1_664_525).wrapping_add((c_idx as u32).wrapping_mul(1_013_904_223));
                            let r = ((h >> 16) & 0x7fff) as f32 / 32767.0;
                            fade_mix *= r;
                        }
                        let rgba: [u8; 4] = std::array::from_fn(|k| {
                            let mut v = w0 * c.color[k] + w1 * c.alt_color[k];
                            if (c.flags & 0x8) == 0 {
                                v *= fade_mix;
                            }
                            (v.clamp(0.0, 1.0) * 255.0).trunc() as u8
                        });
                        let half_w = c.radius * 0.5;
                        if rgba[3] == 0 || half_w <= 0.0 {
                            continue;
                        }
                        if let Some(&tex) = c.frames.first()
                            && tex != 0
                        {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, tex);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                        }
                        glBlendFunc(c.blend_src, c.blend_dst);
                        glColor4f(
                            f32::from(rgba[0]) / 255.0,
                            f32::from(rgba[1]) / 255.0,
                            f32::from(rgba[2]) / 255.0,
                            f32::from(rgba[3]) / 255.0,
                        );
                        let p0 = c.p0;
                        let p1 = c.p1;
                        let p2 = c.p2;
                        let p3 = c.p3;
                        let eval = |t: f32| -> [f32; 3] {
                            let u = 1.0 - t;
                            let w0 = u * u * u;
                            let w1 = 3.0 * u * u * t;
                            let w2 = 3.0 * u * t * t;
                            let w3 = t * t * t;
                            // 10013b73 accumulates all four products on the x87
                            // stack before storing each world coordinate.
                            std::array::from_fn(|i| {
                                (f64::from(w2) * f64::from(p2[i]) + f64::from(w3) * f64::from(p3[i])
                                    + f64::from(w0) * f64::from(p0[i]) + f64::from(w1) * f64::from(p1[i])) as f32
                            })
                        };
                        let mut prev = p0;
                        let mut prev_top = prev;
                        let mut prev_bot = prev;
                        let mut has_prev = false;
                        glBegin(GL_TRIANGLES);
                        // ClientDrawCurvedSpriteSegments (0x10013ad0) iterates t = 0.0, 0.0625, ..., 1.0;
                        // step 0 starts with curr = prev = p0, pinching the start endpoint to a point.
                        for step in 0..=16 {
                            let t = step as f32 * 0.0625;
                            let curr = eval(t);
                            let view_to_b = [curr[0] - cam_pos[0], curr[1] - cam_pos[1], curr[2] - cam_pos[2]];
                            let seg = [curr[0] - prev[0], curr[1] - prev[1], curr[2] - prev[2]];
                            let sx = view_to_b[2] * seg[1] - view_to_b[1] * seg[2];
                            let sy = view_to_b[0] * seg[2] - view_to_b[2] * seg[0];
                            let sz = view_to_b[1] * seg[0] - view_to_b[0] * seg[1];
                            let slen = (sx * sx + sy * sy + sz * sz).sqrt();
                            let side = if slen > 1e-6 {
                                [sx / slen * half_w, sy / slen * half_w, sz / slen * half_w]
                            } else {
                                [0.0; 3]
                            };
                            if !has_prev {
                                prev_bot = [prev[0] - side[0], prev[1] - side[1], prev[2] - side[2]];
                                prev_top = [prev[0] + side[0], prev[1] + side[1], prev[2] + side[2]];
                                has_prev = true;
                            }
                            let curr_top = [curr[0] + side[0], curr[1] + side[1], curr[2] + side[2]];
                            let curr_bot = [curr[0] - side[0], curr[1] - side[1], curr[2] - side[2]];
                            let (v0, v1) = if (c.flags & 0x1000) != 0 {
                                ((step - 1).max(0) as f32 * 0.0625 * c.u_scale, t * c.u_scale)
                            } else {
                                (0.0, 1.0)
                            };
                            // ClientDrawViewFacingSpriteSegment (0x10013c40): u across width, v along segment.
                            glTexCoord2f(0.0, v0); glVertex3f(prev_bot[0], prev_bot[1], prev_bot[2]);
                            glTexCoord2f(1.0, v0); glVertex3f(prev_top[0], prev_top[1], prev_top[2]);
                            glTexCoord2f(1.0, v1); glVertex3f(curr_top[0], curr_top[1], curr_top[2]);
                            glTexCoord2f(0.0, v0); glVertex3f(prev_bot[0], prev_bot[1], prev_bot[2]);
                            glTexCoord2f(1.0, v1); glVertex3f(curr_top[0], curr_top[1], curr_top[2]);
                            glTexCoord2f(0.0, v1); glVertex3f(curr_bot[0], curr_bot[1], curr_bot[2]);
                            prev = curr;
                            prev_top = curr_top;
                            prev_bot = curr_bot;
                        }
                        glEnd();
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }
            let sb_until = self.screen_blood_until.get();
            if opts.show_blood
                && sb_until > time_sec
                && let Some((_, sb_frames)) = &self.impact_anims.screen_blood
                && let Some(&tex_id) = sb_frames.first()
                && tex_id != 0
            {
                // Matches ClientEmitScreenBloodEffect (0x10011b50): duration 0.5s,
                // alpha = clamp(0.85 - 2*dt, 0, 0.85), white tint (texture carries red).
                let dt = (0.5 - (sb_until - time_sec)).max(0.0);
                let alpha = (0.85 - 2.0 * dt).clamp(0.0, 0.85);
                let amt = self.screen_blood_amount.get().clamp(5.0, 10.0);
                let off = self.screen_blood_offset.get();
                let half = (amt / 10.0).clamp(0.5, 1.0) * 0.65;
                let cx = 0.5 - off[0] * 0.2;
                let cy = 0.5 - off[1] * 0.2;
                glMatrixMode(GL_PROJECTION);
                glPushMatrix();
                glLoadIdentity();
                glOrtho(0.0, 1.0, 1.0, 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glPushMatrix();
                glLoadIdentity();
                glDisable(GL_DEPTH_TEST);
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, tex_id);
                glColor4f(1.0, 1.0, 1.0, alpha);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 0.0);
                glVertex3f(cx - half, cy - half, 0.0);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(cx + half, cy - half, 0.0);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(cx + half, cy + half, 0.0);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(cx - half, cy + half, 0.0);
                glEnd();
                glDisable(GL_BLEND);
                glEnable(GL_DEPTH_TEST);
                glPopMatrix();
                glMatrixMode(GL_PROJECTION);
                glPopMatrix();
                glMatrixMode(GL_MODELVIEW);
            }

            // Environmental underwater tint & sun-flare blinding overlay (DrawViewEnvironmentalOverlay 0x20056b90)
            let cam_contents = self.point_contents(cam_pos);
            let submerged = cam_contents & CONTENTS_LIQUID_MASK != 0;
            let draw_environment = || {
                let mut env_rgba: Option<[f32; 4]> = None;
                if submerged {
                    let fallback = if (cam_contents & CONTENTS_LAVA) != 0 {
                        [0.6, 0.15, 0.05]
                    } else if (cam_contents & CONTENTS_SLIME) != 0 {
                        [0.1, 0.4, 0.1]
                    } else {
                        [0.1, 0.25, 0.45]
                    };
                    let surface_rgb = self.liquid_color_at(cam_pos).unwrap_or(fallback);
                    env_rgba = Some([surface_rgb[0], surface_rgb[1], surface_rgb[2], 0.4]);
                }
                if sun_flare_dot >= 0.75 {
                    let flare_alpha = 2.0 * sun_flare_dot - 1.5;
                    env_rgba = Some(match env_rgba {
                        Some([r, g, b, a]) => [r + 0.6, g + 0.6, b + 0.6, a + flare_alpha],
                        None => [0.847059, 0.847059, 0.74902, flare_alpha],
                    });
                }
                if let Some(rgba) = env_rgba {
                    glMatrixMode(GL_PROJECTION);
                    glPushMatrix();
                    glLoadIdentity();
                    glOrtho(0.0, 1.0, 1.0, 0.0, -1.0, 1.0);
                    glMatrixMode(GL_MODELVIEW);
                    glPushMatrix();
                    glLoadIdentity();
                    glDisable(GL_DEPTH_TEST);
                    glDisable(GL_CULL_FACE);
                    glDisable(GL_TEXTURE_2D);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glColor4f(
                        rgba[0].clamp(0.0, 1.0),
                        rgba[1].clamp(0.0, 1.0),
                        rgba[2].clamp(0.0, 1.0),
                        rgba[3].clamp(0.0, 1.0),
                    );
                    glBegin(GL_QUADS);
                    glVertex3f(0.0, 0.0, 0.0);
                    glVertex3f(1.0, 0.0, 0.0);
                    glVertex3f(1.0, 1.0, 0.0);
                    glVertex3f(0.0, 1.0, 0.0);
                    glEnd();
                    glDisable(GL_BLEND);
                    glEnable(GL_DEPTH_TEST);
                    glPopMatrix();
                    glMatrixMode(GL_PROJECTION);
                    glPopMatrix();
                    glMatrixMode(GL_MODELVIEW);
                }
            };

            if !submerged { draw_environment(); }
            if !stencil_shadow_volumes.is_empty() {
                draw_deferred_volumes(&stencil_shadow_volumes);
            }

            // Pass 5b: Recorded demo playback entities (before Pass 6 depth clear)
            if !self.demo_entities.is_empty() && !opts.no_mesh_model {
                glDisable(GL_BLEND);
                glEnable(GL_DEPTH_TEST);
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glMatrixMode(GL_MODELVIEW);
                let mut demo_shadow_volumes: Vec<StencilShadowVolume> = Vec::new();
                for ent in &self.demo_entities {
                    let key = ent.model_name.to_ascii_lowercase();
                    let (amb, dir, ldir) = if opts.model_lighting {
                        self.sample_light_grid_and_dlights_scaled(
                            ent.origin,
                            &dlights,
                            opts.ambient_light_scale,
                            opts.direct_light_scale,
                        )
                    } else {
                        ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                    };
                    let (sy, cy) = ent.yaw.to_radians().sin_cos();
                    let local_ldir = [
                        ldir[0] * cy + ldir[1] * sy,
                        -ldir[0] * sy + ldir[1] * cy,
                        ldir[2],
                    ];
                    let lit = [
                        (amb[0] + dir[0] * 0.55).clamp(0.0, 1.0),
                        (amb[1] + dir[1] * 0.55).clamp(0.0, 1.0),
                        (amb[2] + dir[2] * 0.55).clamp(0.0, 1.0),
                    ];
                    glPushMatrix();
                    glTranslatef(ent.origin[0], ent.origin[1], ent.origin[2]);
                    glRotatef(ent.yaw, 0.0, 0.0, 1.0);
                    if let Some(Some(cached)) = self.demo_smd_models.get(&key) {
                        let (model, pose, weapon_bone) = match cached {
                            DemoModel::Rigid(mesh) => (mesh, None, None),
                            DemoModel::Player(player) => match pose_demo_player(ent, player) {
                                Some((pose, bone)) => (&player.model, Some(pose), bone),
                                None => (&player.model, None, None),
                            },
                        };
                        let base_tint = if model.texture_id != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, model.texture_id);
                            [1.0f32, 1.0, 1.0]
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            [0.75f32, 0.78, 0.82]
                        };
                        let posed_normals = pose.as_ref().and_then(|(_, matrices)| {
                            model.mesh.skeleton.as_ref()
                                .zip(model.mesh.rigid_source_normals.as_deref())
                                .and_then(|(s, src)| s.rigid_normals_from_matrices(src, matrices).ok())
                        });
                        let vertices = pose.as_ref().map_or(model.mesh.vertices.as_slice(), |(v, _)| v.as_slice());
                        let normals = posed_normals.as_deref().unwrap_or(&model.mesh.normals);
                        if opts.model_lighting && model.lighting_diffuse {
                            draw_smd_triangles_lit(
                                vertices,
                                normals,
                                &model.mesh,
                                amb,
                                dir,
                                local_ldir,
                                base_tint,
                                opts.hw_lights,
                            );
                        } else {
                            glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
                            draw_smd_triangles(vertices, &model.mesh);
                        }
                        if let Some((_, matrices)) = &pose
                            && let Some(matrix) = weapon_bone.and_then(|i| matrices.get(i))
                            && ent.weapon < self.hand_models.len()
                        {
                            if opts.enhanced_shadows {
                                self.push_held_weapon_stencil_shadow(
                                    &mut demo_shadow_volumes,
                                    ent.origin,
                                    ent.yaw,
                                    ent.weapon,
                                    matrix,
                                    &dlights,
                                    cam_pos,
                                    &opts,
                                );
                            }
                            self.draw_held_weapon(
                                ent.weapon,
                                matrix,
                                ent.muzzle_flash,
                                opts.model_lighting.then_some((amb, dir, local_ldir)),
                            );
                        }
                        if opts.enhanced_shadows {
                            self.push_actor_stencil_shadow(
                                &mut demo_shadow_volumes,
                                ent.origin,
                                ent.yaw,
                                vertices,
                                &model.mesh.faces,
                                &dlights,
                                cam_pos,
                                &opts,
                            );
                        }
                    } else {
                        let (hx, hy, z_min, z_max, col) = if key.starts_with("players/") {
                            (16.0f32, 16.0f32, -24.0f32, 32.0f32, [0.25, 0.85, 0.35])
                        } else if key.contains("health") {
                            (10.0, 10.0, -4.0, 12.0, [0.95, 0.25, 0.25])
                        } else if key.contains("armor") {
                            (10.0, 10.0, -4.0, 14.0, [0.35, 0.65, 0.98])
                        } else if key.contains("flag") {
                            (8.0, 8.0, -8.0, 40.0, [0.95, 0.85, 0.20])
                        } else {
                            (8.0, 8.0, -6.0, 10.0, [0.95, 0.62, 0.20])
                        };
                        glDisable(GL_TEXTURE_2D);
                        glBegin(GL_QUADS);
                        glColor4f(col[0] * lit[0], col[1] * lit[1], col[2] * lit[2], 1.0);
                        glVertex3f(-hx, -hy, z_max); glVertex3f(hx, -hy, z_max);
                        glVertex3f(hx, hy, z_max);   glVertex3f(-hx, hy, z_max);
                        glColor4f(col[0] * lit[0] * 0.55, col[1] * lit[1] * 0.55, col[2] * lit[2] * 0.55, 1.0);
                        glVertex3f(-hx, hy, z_min);  glVertex3f(hx, hy, z_min);
                        glVertex3f(hx, -hy, z_min);  glVertex3f(-hx, -hy, z_min);
                        glColor4f(col[0] * lit[0] * 0.8, col[1] * lit[1] * 0.8, col[2] * lit[2] * 0.8, 1.0);
                        glVertex3f(hx, -hy, z_min);  glVertex3f(hx, hy, z_min);
                        glVertex3f(hx, hy, z_max);   glVertex3f(hx, -hy, z_max);
                        glVertex3f(-hx, hy, z_min);  glVertex3f(-hx, -hy, z_min);
                        glVertex3f(-hx, -hy, z_max); glVertex3f(-hx, hy, z_max);
                        glVertex3f(hx, hy, z_min);   glVertex3f(-hx, hy, z_min);
                        glVertex3f(-hx, hy, z_max);  glVertex3f(hx, hy, z_max);
                        glVertex3f(-hx, -hy, z_min); glVertex3f(hx, -hy, z_min);
                        glVertex3f(hx, -hy, z_max);  glVertex3f(-hx, -hy, z_max);
                        glEnd();
                    }
                    glPopMatrix();
                }
                if opts.enhanced_shadows && !demo_shadow_volumes.is_empty() {
                    glColorMask(0, 0, 0, 0);
                    glDepthMask(0);
                    glDisable(GL_TEXTURE_2D);
                    glEnable(GL_STENCIL_TEST);
                    glClearStencil(0);
                    glClear(GL_STENCIL_BUFFER_BIT);
                    glStencilMask(0xff);
                    glStencilFunc(GL_ALWAYS, 1, 0xff);
                    glEnable(GL_CULL_FACE);
                    for pass in 0..2 {
                        if pass == 0 {
                            glCullFace(GL_BACK);
                            glStencilOp(GL_KEEP, GL_KEEP, GL_INCR);
                        } else {
                            glCullFace(GL_FRONT);
                            glStencilOp(GL_KEEP, GL_KEEP, GL_DECR);
                        }
                        draw_stencil_shadow_volume_geometry(&demo_shadow_volumes);
                    }
                    glDisable(GL_CULL_FACE);
                    glColorMask(1, 1, 1, 1);
                    glStencilFunc(GL_NOTEQUAL, 0, 0xff);
                    glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
                    glDisable(GL_DEPTH_TEST);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_DST_COLOR, GL_ZERO);
                    glMatrixMode(GL_PROJECTION);
                    glPushMatrix();
                    glLoadIdentity();
                    glOrtho(0.0, 1.0, 1.0, 0.0, -1.0, 1.0);
                    glMatrixMode(GL_MODELVIEW);
                    glPushMatrix();
                    glLoadIdentity();
                    glColor4f(0.6, 0.6, 0.6, 1.0);
                    glBegin(GL_QUADS);
                    glVertex3f(0.0, 0.0, 0.0);
                    glVertex3f(1.0, 0.0, 0.0);
                    glVertex3f(1.0, 1.0, 0.0);
                    glVertex3f(0.0, 1.0, 0.0);
                    glEnd();
                    glPopMatrix();
                    glMatrixMode(GL_PROJECTION);
                    glPopMatrix();
                    glMatrixMode(GL_MODELVIEW);
                    glDisable(GL_BLEND);
                    glDisable(GL_STENCIL_TEST);
                    glEnable(GL_DEPTH_TEST);
                    glDepthMask(1);
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                }
            }

            if batch_shadows {
                glEnable(GL_STENCIL_TEST);
                glStencilFunc(GL_ALWAYS, 1, 0xff);
                glStencilOp(GL_KEEP, GL_KEEP, GL_DECR);
            }
            // Pass 6: First-person weapon viewmodel
            if split_depth { crate::frontend::gl_backend::glDepthRange(0.0, 1.0); }
            if !opts.no_mesh_model && opts.show_weapon && let Some(Some(hand)) = self.hand_models.get(active_weapon) {
                glClear(GL_DEPTH_BUFFER_BIT);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
                glMultMatrixf(Z_UP_TO_Y_UP.as_ptr());
                let bob_ang = viewmodel_bob_angles(time_sec, horizontal_speed, signed_stride, active_weapon);
                let dedicated_view = hand.view.is_some();
                if dedicated_view {
                    glTranslatef(
                        v_gun_offset[1],
                        v_gun_offset[0] - recoil_kick * 2.0,
                        view_weapon_fov_drop(fov, aspect as f32) + v_gun_offset[2],
                    );
                } else {
                    glTranslatef(
                        2.5 + v_gun_offset[1],
                        16.0 + v_gun_offset[0] - recoil_kick * 3.5,
                        -7.5 + v_gun_offset[2],
                    );
                }
                let x_scale = if weapon_hand == 1 { -1.0 } else { 1.0 };
                if weapon_hand == 1 {
                    glDisable(0x0B44);
                }
                glRotatef(bob_ang[1], 0.0, 0.0, 1.0);
                // Engine pitch is positive down; rotating +Y about +X points up.
                glRotatef(-bob_ang[0] + recoil_kick * if dedicated_view { 2.0 } else { 10.0 }, 1.0, 0.0, 0.0);
                glRotatef(bob_ang[2], 0.0, 1.0, 0.0);
                // Hand and weapon meshes use a separate camera-local modelview.
                // Apply the volume pass after chrome, before the screen tint.
                let weapon_fog = (submerged && opts.show_fog).then(|| {
                    self.view_fogs.iter().find(|f| (0..3).all(|i|
                        f.min[i] <= cam_pos[i] && cam_pos[i] <= f.max[i])).copied()
                }).flatten();
                let fog_weapon = |positions: &mut dyn Iterator<Item = [f32; 3]>| {
                    let Some(fog) = weapon_fog else { return };
                    let fog_view = fog.prepare(cam_pos, material_time);
                    let mut mv = [0.0; 16];
                    glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
                    let textured = !opts.fog_quality_high && self.fog_texture != 0;
                    if textured {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, self.fog_texture);
                        glColor4f(fog.color[0], fog.color[1], fog.color[2], 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                    }
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    glDepthFunc(GL_EQUAL);
                    glBegin(GL_TRIANGLES);
                    for [x, y, z] in positions {
                        let coord = |i: usize| mv[i]*x + mv[i+4]*y + mv[i+8]*z + mv[i+12];
                        let (right, up, depth) = (coord(0), coord(1), -coord(2));
                        let world = std::array::from_fn(|i| cam_pos[i] + right*cam_right[i]
                            + up*cam_up[i] + depth*cam_forward[i]);
                        if textured {
                            let [s, t] = fog_view.uv(cam_forward, world);
                            glTexCoord2f(s, t);
                        } else {
                            glColor4f(fog.color[0], fog.color[1], fog.color[2],
                                fog_view.alpha(world, opts.fog_quality_high));
                        }
                        glVertex3f(x, y, z);
                    }
                    glEnd();
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                    glEnable(GL_TEXTURE_2D);
                };
                if let Some(view) = &hand.view {
                    let bone_local = view.mesh.rigid_source_normals.is_some();
                    let posed = view.action.as_ref().and_then(|a| a.frame_time).and_then(|dt| {
                        let (frame, next, fraction) = weapon_switch
                            .and_then(|(draw, elapsed)| switch_pose_at(active_weapon, draw, elapsed, dt, time_sec))
                            .or_else(|| weapon_release_elapsed
                                .filter(|_| matches!(active_weapon, 1 | 6 | 7))
                                .and_then(|elapsed| release_weapon_frame(active_weapon, elapsed, dt)))
                            .or_else(|| view_weapon_frame(active_weapon, weapon_fire_elapsed, dt, shotgun_reload))?;
                        posed_weapon_geometry(view, frame, next, fraction, bone_local)
                    });
                    let (vertices, normals) = posed
                        .as_ref()
                        .map_or((view.mesh.vertices.as_slice(), view.mesh.normals.as_slice()), |(v, n, _)| {
                            (v.as_slice(), n.as_slice())
                        });
                    let (vm_amb, vm_dir, vm_ldir) = if opts.model_lighting {
                        self.sample_light_grid_and_dlights_scaled(cam_pos, &dlights, opts.ambient_light_scale, opts.direct_light_scale)
                    } else {
                        ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                    };
                    // Transform world light direction into Z-up camera/viewmodel coordinates
                    // where viewmodel vertices are emitted as (-y * x_scale, x, z).
                    // RendOGL 20043de0 uses the entity axes, including the
                    // weapon's sway and recoil, for sphere-map coordinates.
                    let mut weapon_mv = [0.0; 16];
                    glGetFloatv(GL_MODELVIEW_MATRIX, weapon_mv.as_mut_ptr());
                    let axis = |col: usize| std::array::from_fn(|i| {
                        weapon_mv[col] * cam_right[i] + weapon_mv[col + 1] * cam_up[i]
                            - weapon_mv[col + 2] * cam_forward[i]
                    });
                    let camera_basis = model_basis;
                    let model_pitch = view_axes.map(|[f,_]| {
                        let [x,y,z] = f.map(f64::from);
                        (-z).atan2(x.hypot(y)).to_degrees() as f32
                    }).unwrap_or(eff_pitch_deg);
                    use crate::renderer::formats::skeleton::smd_pose;
                    let offset = [v_gun_offset[0] - recoil_kick * 2.0, v_gun_offset[1],
                        view_weapon_fov_drop(fov, aspect as f32) + v_gun_offset[2]];
                    let origin = std::array::from_fn(|i| eff_cam_pos[i] +
                        (offset[0] * cam_forward[i] + offset[1] * cam_right[i] + offset[2] * cam_up[i]));
                    let entity = (bone_local && x_scale > 0.0 && eff_roll_deg == 0.0).then(|| {
                        let mut angles = viewmodel_angles([model_pitch, yaw_deg + 90., 0.],
                            time_sec, horizontal_speed, signed_stride, active_weapon);
                        angles[0] -= recoil_kick * 2.;
                        weapon_entity_matrix(origin, angles)
                    }).flatten();
                    let (cam_right, cam_fwd, cam_up) = (axis(0), axis(4), axis(8));
                    let local_ldir = [
                        vm_ldir[0] * cam_right[0] + vm_ldir[1] * cam_right[1] + vm_ldir[2] * cam_right[2],
                        vm_ldir[0] * cam_fwd[0] + vm_ldir[1] * cam_fwd[1] + vm_ldir[2] * cam_fwd[2],
                        vm_ldir[0] * cam_up[0] + vm_ldir[1] * cam_up[1] + vm_ldir[2] * cam_up[2],
                    ];
                    let use_smooth = normals.len() == vertices.len();
                    for group in &view.groups {
                        let bone = posed.as_ref().filter(|_| bone_local).and_then(|p| p.2.get(group.bone));
                        let world_bone = entity.as_ref().zip(bone).map(|(e, m)| smd_pose::mul::<true>(e, m));
                        if let Some(m) = bone {
                            let mv = match world_bone {
                                Some(world) => match captured_view {
                                    Some(view) => smd_pose::mul::<true>(&view, &world),
                                    None => weapon_world_to_eye(world, camera_basis, eff_cam_pos),
                                },
                                None => weapon_bone_modelview(&weapon_mv, *m, x_scale, camera_basis, eff_cam_pos),
                            };
                            glLoadIdentity();
                            glMultMatrixf(mv.as_ptr());
                        }
                        let position = |vi: usize| {
                            let [x, y, z] = vertices[vi];
                            if bone.is_some() { [x, y, z] } else { [-y * x_scale, x, z] }
                        };
                        let cull = match (group.cull, weapon_hand) {
                            (0 | 1, 1) => 1 - group.cull,
                            _ => group.cull,
                        };
                        apply_cull_mode(cull);
                        let base_tint = if group.texture != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, group.texture);
                            [1.0f32, 1.0, 1.0]
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            [0.65, 0.68, 0.72]
                        };
                        if opts.model_lighting && group.lighting_diffuse {
                            glBegin(GL_TRIANGLES);
                            for tri in group.corners.chunks_exact(3) {
                                let face_dot = if use_smooth {
                                    0.0
                                } else {
                                    let pt = |c: (u16, u16)| {
                                        let [x, y, z] = vertices[c.0 as usize];
                                        [-y * x_scale, x, z]
                                    };
                                    let [p0, p1, p2] = [pt(tri[0]), pt(tri[1]), pt(tri[2])];
                                    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                                    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                                    let mut nx = e1[1] * e2[2] - e1[2] * e2[1];
                                    let mut ny = e1[2] * e2[0] - e1[0] * e2[2];
                                    let mut nz = e1[0] * e2[1] - e1[1] * e2[0];
                                    if x_scale < 0.0 {
                                        nx = -nx;
                                        ny = -ny;
                                        nz = -nz;
                                    }
                                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                                    if len > 1e-6 {
                                        ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                                    } else {
                                        0.0
                                    }
                                };
                                for &(vert_idx, uv_idx) in tri {
                                    let vi = vert_idx as usize;
                                    let dot = if use_smooth {
                                        let n = normals[vi];
                                        let vn = [-n[1] * x_scale, n[0], n[2]];
                                        (vn[0] * local_ldir[0] + vn[1] * local_ldir[1] + vn[2] * local_ldir[2]).max(0.0)
                                    } else {
                                        face_dot
                                    };
                                    // RendOGL 20042c70 packs vertex lighting into
                                    // bytes before interpolation across the face.
                                    let lit = |i: usize| {
                                        let value = (vm_amb[i] + dot * vm_dir[i]) * base_tint[i];
                                        packed_light(value)
                                    };
                                    glColor4f(lit(0), lit(1), lit(2), 1.0);
                                    let [x, y, z] = position(vi);
                                    let uv = view.mesh.texcoords[uv_idx as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(x, y, z);
                                }
                            }
                            glEnd();
                        } else {
                            glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
                            glBegin(GL_TRIANGLES);
                            for &(vert_idx, uv_idx) in &group.corners {
                                let [x, y, z] = position(vert_idx as usize);
                                let uv = view.mesh.texcoords[uv_idx as usize];
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(x, y, z);
                            }
                            glEnd();
                        }
                        if group.chrome_texture != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, group.chrome_texture);
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                            glDepthMask(0);
                            glDepthFunc(GL_EQUAL);
                            glColor4f(1.0, 1.0, 1.0, 0.2);
                            glBegin(GL_TRIANGLES);
                            for &(vert_idx, _) in &group.corners {
                                let vi = vert_idx as usize;
                                let n = normals.get(vi).copied().unwrap_or([0.0, 0.0, 1.0]);
                                let uv = if let (Some(m), Some(src)) = (world_bone.as_ref(),
                                    view.mesh.rigid_source_normals.as_ref().and_then(|v| v.get(vi))) {
                                    weapon_chrome_uv(m, *src)
                                } else {
                                    view_weapon_sphere_map_env_uv(n, cam_right, cam_fwd, cam_up, x_scale)
                                };
                                let [x, y, z] = position(vi);
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(x, y, z);
                            }
                            glEnd();
                            glDepthFunc(GL_LEQUAL);
                            glDepthMask(1);
                            glDisable(GL_BLEND);
                        }
                        // The GL_EQUAL fog pass needs the same bone transform
                        // and triangle culling as the base and chrome layers.
                        fog_weapon(&mut group.corners.iter().map(|&(idx, _)| position(idx as usize)));
                    }
                    glDisable(GL_CULL_FACE);
                    glLoadIdentity();
                    glMultMatrixf(weapon_mv.as_ptr());
                } else {
                if hand.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, hand.texture_id);
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                } else {
                    glDisable(GL_TEXTURE_2D);
                    glColor4f(0.65, 0.68, 0.72, 1.0);
                }
                glBegin(GL_TRIANGLES);
                for (v, uv) in &hand.triangles {
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
                glEnd();
                fog_weapon(&mut hand.triangles.iter().map(|(v, _)| *v));
                if muzzle_flash && !hand.flash_triangles.is_empty() {
                    if hand.flash_texture_id != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, hand.flash_texture_id);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        let color = WEAPONS[active_weapon].color;
                        glColor4f(color[0], color[1], color[2], 0.8);
                    }
                    glEnable(GL_BLEND);
                    glBlendFunc(hand.flash_blend.0, hand.flash_blend.1);
                    glDepthMask(0);
                    glBegin(GL_TRIANGLES);
                    for (v, uv) in &hand.flash_triangles {
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                    glEnd();
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
                }
                if weapon_hand == 1 {
                    glEnable(0x0B44);
                }
                if opts.particles
                    && let Some(start_t) = self.sonic_preshot_start.get()
                {
                    if active_weapon != 8 || time_sec >= start_t + 1.5 {
                        self.sonic_preshot_start.set(None);
                    } else if time_sec >= start_t
                        && let Some((spec, frames)) = &self.impact_anims.sonic_preshot
                    {
                        // ClientDispatchSnapshotEvent (0x53): flags 0x8110, duration 1.5,
                        // initial radius 2.0, growth nibble 1 (+radius per frame), RGB fade 0x0100.
                        let age = (time_sec - start_t).max(0.0);
                        let fade = (1.0 - age / 1.5).clamp(0.0, 1.0);
                        let mut grown_spec = spec.clone();
                        let radius = 2.0 + age * 28.0;
                        grown_spec.width = radius;
                        grown_spec.height = radius;
                        let barrel_view = self.view_weapon_barrel_world_pos(
                            8,
                            CameraBasis {
                                eye: [0.0; 3],
                                fwd: [0.0, 1.0, 0.0],
                                right: [1.0, 0.0, 0.0],
                                up: [0.0, 0.0, 1.0],
                                fov,
                                aspect: aspect as f32,
                            },
                            ViewWeaponPose {
                                fire_elapsed: weapon_fire_elapsed,
                                release_elapsed: weapon_release_elapsed,
                                shotgun_reload,
                            },
                        );
                        let origin = [
                            barrel_view[0] * x_scale,
                            barrel_view[1],
                            barrel_view[2] - view_weapon_fov_drop(fov, aspect as f32),
                        ];
                        let inst = PolyBlendInstance::simple(origin, grown_spec, frames.clone(), start_t);
                        inst.fade_alpha.set(fade);
                        // Keep the active view-weapon GL_MODELVIEW so the flash tracks
                        // bob, sway, v_gun_offset, recoil kick, and fov drop exactly.
                        glDisable(GL_CULL_FACE);
                        glEnable(GL_BLEND);
                        glDepthMask(0);
                        draw_poly_blend_instance(
                            &inst,
                            [0.0; 3],
                            [1.0, 0.0, 0.0],
                            [0.0, 0.0, 1.0],
                            self.sun_dir,
                            time_sec,
                        );
                        glDisable(GL_TEXTURE_2D);
                        glDepthMask(1);
                        glDisable(GL_BLEND);
                    }
                }
            }
            if opts.enhanced_shadows && (batch_shadows || !stencil_shadow_volumes.is_empty()) {
                finish_shadows();
            }
            // The liquid tint covers the weapon as well as the world.
            if submerged { draw_environment(); }
        }
    }
}
