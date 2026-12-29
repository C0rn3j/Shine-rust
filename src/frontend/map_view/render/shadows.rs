//! Stencil shadow silhouette extraction, volume extrusion, and shadow darkening pass.

use std::collections::HashMap;

use super::super::gl::*;
use super::super::types::*;
use super::super::*;

// Snapshot construction assigns animation only to live type-2 actors.
pub(super) fn demo_shadow_caster(entity: &DemoRenderEntity) -> Option<([f32; 3], f32)> {
    if entity.suppress_shadow { return None; }
    entity.animation.as_ref().map(|_| (entity.origin, entity.yaw))
}

#[test]
fn demo_shadow_selects_live_snapshot_actors() {
    use crate::engine::demo::object_state::ObjectState;
    let feet = [4., 8., 16.];
    let caster = |kind, powerups| {
        let mut obj = ObjectState { number: 17, fields: [0; 54] };
        obj.fields[0] = kind;
        obj.fields[47] = powerups;
        demo_shadow_caster(&DemoRenderEntity::from_snapshot(
            &obj, "players/ron.smd", feet, 90., 0., None, None, &mut [],
        ))
    };
    assert_eq!(caster(2, 0), Some((feet, 90.)));
    assert_eq!(caster(2, 0x20), None);
    assert_eq!(caster(0, 0), None);
}

pub(super) fn trace_actor_shadow(
    feet: [f32; 3],
    trace: impl Fn([f32; 3], [f32; 3], [f32; 3], [f32; 3])
        -> Option<crate::renderer::formats::slv::BrushTrace>,
) -> Option<([f32; 3], [f32; 3], f32)> {
    let [x, y, z] = feet;
    let end = [x, y, z - 128.0];
    let sweep = |start| trace(start, end, [-15., -15., 0.], [15., 15., 2.]);
    let hit = sweep(feet)?;
    // A box exactly touching the floor starts inside its brush. Recover
    // the entry plane without extending the 128-unit range or changing fade.
    let (hit, fraction) = if hit.start_solid {
        let raised = sweep([x, y, z + 2.0])?;
        (raised, (raised.fraction * 130.0 - 2.0) / 128.0)
    } else {
        (hit, hit.fraction)
    };
    if fraction >= 1.0 { return None; }
    let brightness = f32::from(((1.0 - fraction) * 255.0) as u8) * (1.0 / 255.0);
    Some(([x, y, z - 128.0 * fraction], hit.normal, brightness))
}

#[test]
fn actor_shadow_recovers_floor_contact_and_preserves_fade() {
    use crate::renderer::formats::slv::{Plane, trace_convex_brush};
    let floor = [Plane { normal: [0., 0., 1.], distance: 0., source_type: 0, sign_bits: 0 }];
    let project = |z| trace_actor_shadow([0., 0., z], |a, b, min, max| {
        trace_convex_brush(&floor, a, b, min, max)
    });
    let (pos, normal, brightness) = project(0.).unwrap();
    assert!(pos[2].abs() < 0.1);
    assert_eq!(normal, floor[0].normal);
    assert_eq!(brightness, 1.);
    assert_eq!(project(64.).unwrap().2, 127. * (1.0 / 255.0));
    assert!(project(130.).is_none());
}

#[cfg(test)]
pub(in crate::frontend::map_view) fn clamp_shadow_light_dir(ldir: [f32; 3]) -> [f32; 3] {
    let mut d = if ldir.iter().all(|v| v.is_finite()) { ldir } else { [0.0, 0.0, 1.0] };
    // Keep shadow projection angled downward so silhouettes land near the actor
    // instead of blasting sideways across rooms or upward onto ceilings.
    d[2] = d[2].max(0.55);
    normalize3_or(d, [0.0, 0.0, 1.0])
}

fn batch_silhouette(
    vertices: &[[f32; 3]],
    faces: impl Iterator<Item = ([u16; 3], [u16; 3])>,
    light: [f32; 3],
) -> Vec<(u16, u16)> {
    let mut edges = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (v, uv) in faces {
        let [a, b, c] = v.map(|i| vertices[i as usize]);
        // Match BuildAndRenderStencilShadowVolume (0x200762a0, 0x200763df..0x20076465):
        // keep ab and ac2 on x87, spill ac0/ac1 and cross_x/cross_y to f32, keep cross_z on x87.
        let ab: [f64; 3] = std::array::from_fn(|i| f64::from(b[i]) - f64::from(a[i]));
        let ac0 = (f64::from(c[0]) - f64::from(a[0])) as f32;
        let ac1 = (f64::from(c[1]) - f64::from(a[1])) as f32;
        let ac2 = f64::from(c[2]) - f64::from(a[2]);
        let cross_x = (ac2 * ab[1] - f64::from(ac1) * ab[2]) as f32;
        let cross_y = (f64::from(ac0) * ab[2] - ac2 * ab[0]) as f32;
        let cross_z = f64::from(ac1) * ab[0] - f64::from(ac0) * ab[1];
        let dot = f64::from(light[2]) * cross_z
            + f64::from(light[1]) * f64::from(cross_y)
            + f64::from(light[0]) * f64::from(cross_x);
        if dot <= 0.0 { continue; }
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

pub(super) unsafe fn stencil_batch(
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
        let ext = light.map(|v| v * 512.0);
        for (face, op) in [(GL_BACK, GL_INCR), (GL_FRONT, GL_DECR)] {
            glCullFace(face);
            glStencilOp(GL_KEEP, GL_KEEP, op);
            for &(i, j) in &edges {
                let a = vertices[i as usize];
                let b = vertices[j as usize];
                let ea = std::array::from_fn(|k| a[k] - ext[k]);
                let eb = std::array::from_fn(|k| b[k] - ext[k]);
                glBegin(GL_TRIANGLE_STRIP);
                for [x, y, z] in [a, ea, b, eb] {
                    glVertex3f(x, y, z);
                }
                glEnd();
            }
        }
        glDisable(GL_CULL_FACE);
        // RendOGL 20076636 leaves GL_DECR active for the following mesh.
        glColorMask(1, 1, 1, 1);
        glDepthMask(1);
    }
}

pub(in crate::frontend::map_view) type StencilShadowVolume = (
    [f32; 3],
    f32,
    [f32; 3],
    f32,
    f32,
    Vec<([f32; 3], [f32; 3])>,
    Vec<([f32; 3], [f32; 3], [f32; 3])>,
);

pub(in crate::frontend::map_view) unsafe fn draw_stencil_shadow_volume_geometry(volumes: &[StencilShadowVolume]) {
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

pub(in crate::frontend::map_view) fn collect_stencil_shadow_volume_with_eps(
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
pub(in crate::frontend::map_view) fn collect_stencil_shadow_volume(
    vertices: &[[f32; 3]],
    faces: &[([u16; 3], [u16; 3])],
    local_ldir: [f32; 3],
) -> (Vec<([f32; 3], [f32; 3])>, Vec<([f32; 3], [f32; 3], [f32; 3])>) {
    collect_stencil_shadow_volume_with_eps(vertices, faces, local_ldir, 0.5)
}

#[cfg(test)]
pub(in crate::frontend::map_view) fn collect_stencil_silhouette_edges(
    vertices: &[[f32; 3]],
    faces: &[([u16; 3], [u16; 3])],
    local_ldir: [f32; 3],
) -> Vec<([f32; 3], [f32; 3])> {
    collect_stencil_shadow_volume(vertices, faces, local_ldir).0
}

pub(in crate::frontend::map_view) unsafe fn draw_deferred_stencil_volumes(
    stencil_shadow_volumes: &[StencilShadowVolume],
) {
    unsafe {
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
    }
}

pub(in crate::frontend::map_view) unsafe fn finish_stencil_shadows() {
    unsafe {
        // Match DrawStencilShadowFullscreenOverlay (0x20076670): packed state 0x113 keeps
        // GL_DEPTH_TEST enabled with glDepthMask(1) and draws at eye-space z = -10.0 under
        // the active projection, so the viewmodel in depth range [0, 0.3] is never shadowed.
        glEnable(GL_STENCIL_TEST);
        glDisable(GL_TEXTURE_2D);
        glStencilFunc(GL_NOTEQUAL, 0, 0xff);
        glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
        glEnable(GL_DEPTH_TEST);
        glEnable(GL_BLEND);
        glBlendFunc(GL_DST_COLOR, GL_ZERO);
        glDepthMask(1);
        glMatrixMode(GL_MODELVIEW);
        glPushMatrix();
        glLoadIdentity();
        glColor4f(0.6, 0.6, 0.6, 1.0);
        glBegin(GL_QUADS);
        glVertex3f(-100.0, 100.0, -10.0);
        glVertex3f(100.0, 100.0, -10.0);
        glVertex3f(100.0, -100.0, -10.0);
        glVertex3f(-100.0, -100.0, -10.0);
        glEnd();
        glPopMatrix();
        glDisable(GL_BLEND);
        glDisable(GL_STENCIL_TEST);
        glColor4f(1.0, 1.0, 1.0, 1.0);
    }
}

impl LoadedMap {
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
    pub(in crate::frontend::map_view) fn push_actor_stencil_shadow(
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
    pub(in crate::frontend::map_view) fn push_held_weapon_stencil_shadow(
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
    pub(in crate::frontend::map_view) fn push_inline_brush_stencil_shadows(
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
        for &surf_idx in &self.inline_brush_surfaces {
            let surf = &self.surfaces[surf_idx];
            if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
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
        let raw_pvs = self.raw_point_leaf(pvs_cam_pos);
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
            if !opts.no_vis && !self.point_visible_from_raw_leaf(raw_pvs, center, opts.portals) {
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

}
