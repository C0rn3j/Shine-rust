//! Recursive mirror and portal surface rendering pass.

use super::gl::*;
use super::types::*;
use super::*;
use super::render::{
    aabb_behind_clip_plane, aabb_outside_frustum, draw_smd_triangles, pose_bot_model,
    pose_bot_model_stateful, reflect_frustum_planes,
};
use super::render_surfaces::*;

// Slopes in eye space are unchanged by the projection shared by the stencil
// and its contents. Bound the mask before switching to the child modelview.
// If the mask crosses the eye plane, keep the full view.
fn aperture(view: &[f32; 16], points: impl Iterator<Item = [f32; 3]>) -> Option<[f32; 4]> {
    let mut bounds = [f32::NEG_INFINITY; 4];
    for [x, y, z] in points {
        let row = |r: usize| view[r] * x + view[4 + r] * y + view[8 + r] * z + view[12 + r];
        let depth = -row(2);
        if depth <= 1.0 { return None; }
        let (u, v) = (row(0), row(1));
        for (limit, value) in bounds.iter_mut().zip([u, -u, v, -v]) {
            // Expand in both position and depth to cover transform roundoff.
            let outer = value + 0.5;
            *limit = limit.max(outer / (depth - outer.signum() * 0.5) + 0.002);
        }
    }
    bounds.iter().all(|v| v.is_finite()).then_some(bounds)
}

// Pull each inequality (limit * -z >= signed coordinate) back through
// the actual child transform, including all enclosing portal transforms.
fn aperture_planes(view: &[f32; 16], bounds: [f32; 4]) -> [[f64; 4]; 4] {
    std::array::from_fn(|i| {
        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        std::array::from_fn(|j| {
            -f64::from(bounds[i]) * f64::from(view[4 * j + 2]) - sign * f64::from(view[4 * j + i / 2])
        })
    })
}

#[test]
fn aperture_keeps_edge_intersections_in_translated_child_view() {
    let mut view = [0.0; 16];
    for i in [0, 5, 10, 15] { view[i] = 1.0; }
    let mask = [[-2.0, -2.0, -20.0], [2.0, 2.0, -20.0]];
    let bounds = aperture(&view, mask.into_iter()).unwrap();
    assert!(aperture(&view, mask.into_iter().chain([[0.0; 3]])).is_none());
    view[12] = -100.0;
    let planes = aperture_planes(&view, bounds);
    let outside = |lo, hi| planes.iter().any(|&p| aabb_behind_clip_plane(p, lo, hi));
    assert!(!outside([109.0, -1.0, -100.0], [130.0, 1.0, -90.0]));
    assert!(outside([120.0, -1.0, -100.0], [130.0, 1.0, -90.0]));
    assert!(outside([99.0, -30.0, -100.0], [101.0, -20.0, -90.0]));
}

pub(super) struct PortalRenderCtx<'a> {
    pub(super) far_limit: f64,
    pub(super) walls: Option<super::render::WallOccluders>,
    pub(super) far_plane: [f64; 4],
    pub(super) opts: &'a RenderOptions,
    pub(super) cam_pos: [f32; 3],
    pub(super) cam_forward: [f32; 3],
    pub(super) pvs_cam_pos: [f32; 3],
    pub(super) time_sec: f32,
    pub(super) material_time: f32,
    pub(super) demo_time_active: bool,
    pub(super) lightmaps: bool,
    pub(super) curve_lod_bias: f32,
    pub(super) projectiles: &'a [Projectile],
    pub(super) impacts: &'a [ImpactEffect],
}

impl LoadedMap {
    pub(super) unsafe fn render_portal_surfaces_recursive(
        &self,
        ctx: &PortalRenderCtx<'_>,
        depth: u8,
        skip_surface: Option<usize>,
        frustum_planes: Option<&[[f32; 4]; 4]>,
    ) { unsafe {
        let PortalRenderCtx {
            opts, cam_pos, cam_forward, pvs_cam_pos, time_sec, material_time, demo_time_active, lightmaps, curve_lod_bias, projectiles, impacts, ..
        } = *ctx;
        if depth >= 3 || (depth > 0 && !opts.portals_recursive) {
            return;
        }
        const GL_CW: u32 = 0x0900;
        const GL_CCW: u32 = 0x0901;
        const GL_CLIP_PLANE0: u32 = 0x3000;
        const GL_ALWAYS_STENCIL: u32 = 0x0207;
        const GL_EQUAL_STENCIL: u32 = 0x0202;
        const GL_KEEP: u32 = 0x1E00;
        const GL_REPLACE: u32 = 0x1E01;
        const GL_INCR: u32 = 0x1E02;
        const GL_DECR: u32 = 0x1E03;

        let active_stencil = i32::from(depth) + 1;
        let pvs_src = if opts.no_vis { None } else { self.pvs_source_leaf(pvs_cam_pos) };
        for &m_idx in &self.portal_surfaces {
            if skip_surface == Some(m_idx) {
                continue;
            }
            let mirror = &self.surfaces[m_idx];
            if mirror.vertices.is_empty()
                || mirror.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
            {
                continue;
            }
            let rot_ref = mirror.rotator.and_then(|i| self.rotators.get(i));
            let lift_t = mirror
                .mover
                .and_then(|i| self.lifts.get(i))
                .map(|l| l.translation())
                .unwrap_or([0.0, 0.0, 0.0]);
            let mut p = mirror.vertices[0].position;
            let mut n = mirror.vertices[0].normal;
            if let Some(rot) = rot_ref {
                p = rot.transform_point(p, time_sec);
                let origin_world = rot.transform_point([0.0, 0.0, 0.0], time_sec);
                let tip_world = rot.transform_point(n, time_sec);
                n = [
                    tip_world[0] - origin_world[0],
                    tip_world[1] - origin_world[1],
                    tip_world[2] - origin_world[2],
                ];
            }
            p[0] += lift_t[0];
            p[1] += lift_t[1];
            p[2] += lift_t[2];
            let n_len = len3(n);
            if n_len <= 1e-5 {
                continue;
            }
            n[0] /= n_len;
            n[1] /= n_len;
            n[2] /= n_len;
            let cam_dist = (cam_pos[0] - p[0]) * n[0]
                + (cam_pos[1] - p[1]) * n[1]
                + (cam_pos[2] - p[2]) * n[2];
            if cam_dist <= 0.1 {
                continue;
            }
            if let Some(planes) = frustum_planes {
                let mut bmin = mirror.bounds_min;
                let mut bmax = mirror.bounds_max;
                if let Some(rot) = rot_ref {
                    let mut tmin = [f32::INFINITY; 3];
                    let mut tmax = [f32::NEG_INFINITY; 3];
                    for sx in [bmin[0], bmax[0]] {
                        for sy in [bmin[1], bmax[1]] {
                            for sz in [bmin[2], bmax[2]] {
                                let tp = rot.transform_point([sx, sy, sz], time_sec);
                                for a in 0..3 {
                                    tmin[a] = tmin[a].min(tp[a]);
                                    tmax[a] = tmax[a].max(tp[a]);
                                }
                            }
                        }
                    }
                    bmin = tmin;
                    bmax = tmax;
                }
                for a in 0..3 {
                    bmin[a] += lift_t[a];
                    bmax[a] += lift_t[a];
                }
                // A fully clipped stencil cannot expose a reflection. Child
                // cameras have a different view, so only use the main plane here.
                if aabb_outside_frustum(planes, bmin, bmax)
                    || (depth == 0 && !opts.no_cull && aabb_behind_clip_plane(ctx.far_plane, bmin, bmax))
                    || (depth == 0 && ctx.walls.as_ref().is_some_and(|walls| walls.hides(bmin, bmax)))
                {
                    continue;
                }
            }
            if !opts.no_vis
                && !self.surface_pvs_visible_from_leaf(pvs_src, mirror, n, rot_ref, lift_t, time_sec, opts.portals)
            {
                continue;
            }

            let opening = if !opts.no_cull && mirror.mover.is_none() && mirror.rotator.is_none() {
                let mut view = [0.0; 16];
                glGetFloatv(GL_MODELVIEW_MATRIX, view.as_mut_ptr());
                aperture(&view, mirror.vertices.iter().map(|v| v.position))
            } else {
                None
            };
            glEnable(GL_STENCIL_TEST);
            glDisable(GL_BLEND);
            glDisable(GL_ALPHA_TEST);
            glDepthFunc(GL_LEQUAL);
            if depth == 0 {
                glClear(GL_STENCIL_BUFFER_BIT);
                glStencilFunc(GL_ALWAYS_STENCIL, 1, 0xFF);
                glStencilOp(GL_KEEP, GL_KEEP, GL_REPLACE);
            } else {
                glStencilFunc(GL_EQUAL_STENCIL, i32::from(depth), 0xFF);
                glStencilOp(GL_KEEP, GL_KEEP, GL_INCR);
            }
            glColorMask(0, 0, 0, 0);
            glDepthMask(0);
            apply_cull_mode(mirror.cull_mode);
            glPushMatrix();
            if let Some(lift) = mirror.mover.and_then(|i| self.lifts.get(i)) {
                let t = lift.translation();
                glTranslatef(t[0], t[1], t[2]);
            }
            if let Some(rot) = mirror.rotator.and_then(|i| self.rotators.get(i)) {
                glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
            }
            glBegin(GL_TRIANGLES);
            for &idx in &mirror.indices {
                let v = &mirror.vertices[idx as usize];
                glVertex3f(v.position[0], v.position[1], v.position[2]);
            }
            glEnd();
            glPopMatrix();

            // Clear depth buffer only within the stenciled portal mask.
            glDisable(GL_CULL_FACE);
            glDisable(GL_TEXTURE_2D);
            glDisable(GL_ALPHA_TEST);
            glDisable(GL_BLEND);
            glStencilFunc(GL_EQUAL_STENCIL, active_stencil, 0xFF);
            glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
            glDepthMask(1);
            glDepthFunc(GL_ALWAYS_STENCIL);
            glMatrixMode(GL_PROJECTION);
            glPushMatrix();
            glLoadIdentity();
            glMatrixMode(GL_MODELVIEW);
            glPushMatrix();
            glLoadIdentity();
            glBegin(GL_QUADS);
            glVertex3f(-1.0, -1.0, 1.0);
            glVertex3f(1.0, -1.0, 1.0);
            glVertex3f(1.0, 1.0, 1.0);
            glVertex3f(-1.0, 1.0, 1.0);
            glEnd();
            glPopMatrix();
            glMatrixMode(GL_PROJECTION);
            glPopMatrix();
            glMatrixMode(GL_MODELVIEW);
            glDepthFunc(GL_LEQUAL);
            glColorMask(1, 1, 1, 1);

            let (view_mat, clip_eq, flip_front_face, child_cam_pos, child_cam_fwd, child_pvs_pos) =
                if let Some(ref pc) = mirror.portal_camera {
                    // Portal-camera surface (dwFlags & 0x20 != 0 in BuildPortalOrMirrorCoordinateFrames 0x2004aa00)
                    let center = mirror.center;
                    let (fwd, mut right, mut up) = portal_angles_to_basis(pc.target_angles);
                    if pc.rotate_speed != 0.0 {
                        let ang = (pc.rotate_speed * time_sec).to_radians();
                        let (s, c) = ang.sin_cos();
                        let new_r = [
                            right[0] * c + up[0] * s,
                            right[1] * c + up[1] * s,
                            right[2] * c + up[2] * s,
                        ];
                        let new_u = [
                            up[0] * c - right[0] * s,
                            up[1] * c - right[1] * s,
                            up[2] * c - right[2] * s,
                        ];
                        right = new_r;
                        up = new_u;
                    }
                    let (src_u, src_v) = build_perp_basis(n);
                    let dst_z = [-fwd[0], -fwd[1], -fwd[2]];
                    let o = pc.target_origin;
                    // M = T(center) * R_src * R_dst^T * T(-o)
                    let r_src = [src_u, src_v, n];
                    let r_dst = [right, up, dst_z];
                    let mut rot3 = [[0.0f32; 3]; 3];
                    for row in 0..3 {
                        for col in 0..3 {
                            rot3[row][col] = r_src[0][row] * r_dst[0][col]
                                + r_src[1][row] * r_dst[1][col]
                                + r_src[2][row] * r_dst[2][col];
                        }
                    }
                    let tx = center[0] - dot3(rot3[0], o);
                    let ty = center[1] - dot3(rot3[1], o);
                    let tz = center[2] - dot3(rot3[2], o);
                    let mat: [f32; 16] = [
                        rot3[0][0], rot3[1][0], rot3[2][0], 0.0,
                        rot3[0][1], rot3[1][1], rot3[2][1], 0.0,
                        rot3[0][2], rot3[1][2], rot3[2][2], 0.0,
                        tx,         ty,         tz,         1.0,
                    ];
                    let d_clip = -dot3(fwd, o);
                    let clip = [f64::from(fwd[0]), f64::from(fwd[1]), f64::from(fwd[2]), f64::from(d_clip)];
                    (mat, clip, false, o, fwd, o)
                } else {
                    // Mirror surface (dwFlags & 0x20 == 0)
                    let d = -dot3(n, p);
                    let refl: [f32; 16] = [
                        1.0 - 2.0 * n[0] * n[0], -2.0 * n[0] * n[1],       -2.0 * n[0] * n[2],       0.0,
                        -2.0 * n[0] * n[1],       1.0 - 2.0 * n[1] * n[1], -2.0 * n[1] * n[2],       0.0,
                        -2.0 * n[0] * n[2],       -2.0 * n[1] * n[2],       1.0 - 2.0 * n[2] * n[2], 0.0,
                        -2.0 * d * n[0],          -2.0 * d * n[1],          -2.0 * d * n[2],          1.0,
                    ];
                    let clip = [f64::from(n[0]), f64::from(n[1]), f64::from(n[2]), f64::from(d)];
                    let refl_cam = [
                        cam_pos[0] - 2.0 * cam_dist * n[0],
                        cam_pos[1] - 2.0 * cam_dist * n[1],
                        cam_pos[2] - 2.0 * cam_dist * n[2],
                    ];
                    let fwd_dot = dot3(cam_forward, n);
                    let refl_fwd = [
                        cam_forward[0] - 2.0 * fwd_dot * n[0],
                        cam_forward[1] - 2.0 * fwd_dot * n[1],
                        cam_forward[2] - 2.0 * fwd_dot * n[2],
                    ];
                    let vis_pos = [
                        cam_pos[0] + (refl_cam[0] - cam_pos[0]) * 0.499,
                        cam_pos[1] + (refl_cam[1] - cam_pos[1]) * 0.499,
                        cam_pos[2] + (refl_cam[2] - cam_pos[2]) * 0.499,
                    ];
                    (refl, clip, true, refl_cam, refl_fwd, vis_pos)
                };

            glPushMatrix();
            glMultMatrixf(view_mat.as_ptr());
            let mut child_view = [0.0; 16];
            glGetFloatv(GL_MODELVIEW_MATRIX, child_view.as_mut_ptr());
            let mask_planes = opening.map(|bounds| aperture_planes(&child_view, bounds));
            // The camera target is not necessarily the transformed eye.
            // Use the actual modelview Z row for the axial far test.
            let mut child_far = [2, 6, 10, 14].map(|i| f64::from(child_view[i]));
            child_far[3] += ctx.far_limit;
            if flip_front_face {
                glFrontFace(GL_CW);
            }
            glClipPlane(GL_CLIP_PLANE0, clip_eq.as_ptr());
            glEnable(GL_CLIP_PLANE0);

            let child_frustum_planes = if flip_front_face {
                frustum_planes.map(|planes| reflect_frustum_planes(planes, n, child_cam_pos))
            } else {
                None
            };
            let child_pvs_src = if opts.no_vis { None } else { self.pvs_source_leaf(child_pvs_pos) };

            if opts.portals_recursive && depth + 1 < 3 {
                let child_ctx = PortalRenderCtx {
                    cam_pos: child_cam_pos,
                    cam_forward: child_cam_fwd,
                    pvs_cam_pos: child_pvs_pos,
                    ..*ctx
                };
                self.render_portal_surfaces_recursive(
                    &child_ctx,
                    depth + 1,
                    Some(m_idx),
                    child_frustum_planes.as_ref(),
                );
                glEnable(GL_STENCIL_TEST);
                glStencilFunc(GL_EQUAL_STENCIL, active_stencil, 0xFF);
                glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
                if flip_front_face {
                    glFrontFace(GL_CW);
                }
                glClipPlane(GL_CLIP_PLANE0, clip_eq.as_ptr());
                glEnable(GL_CLIP_PLANE0);
            }

            let mut opaque_visible = Vec::with_capacity(self.surfaces.len() / 2);
            let mut translucent_visible = Vec::new();
            for (s_idx, surf) in self.surfaces.iter().enumerate() {
                if s_idx == m_idx
                    || surf.is_portal_surface()
                    || matches!(surf.blend, SurfaceBlend::Sky)
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                {
                    continue;
                }
                if surf.mover.is_none() && surf.rotator.is_none() {
                    let outside = |p| aabb_behind_clip_plane(p, surf.bounds_min, surf.bounds_max);
                    if !opts.no_cull && surf.wave_deform.is_none()
                        && (outside(child_far) || mask_planes.as_ref().is_some_and(|planes|
                            planes.iter().copied().any(outside)))
                    {
                        continue;
                    }
                    if aabb_behind_clip_plane(clip_eq, surf.bounds_min, surf.bounds_max) {
                        continue;
                    }
                    if !opts.no_cull
                        && child_frustum_planes
                            .as_ref()
                            .is_some_and(|planes| aabb_outside_frustum(planes, surf.bounds_min, surf.bounds_max))
                    {
                        continue;
                    }
                    if !opts.no_vis && child_pvs_src.is_some() {
                        let sn = surf.vertices.first().map(|v| v.normal).unwrap_or([0.0, 0.0, 0.0]);
                        if !self.surface_pvs_visible_from_leaf(
                            child_pvs_src,
                            surf,
                            sn,
                            None,
                            [0.0, 0.0, 0.0],
                            time_sec,
                            opts.portals,
                        ) {
                            continue;
                        }
                    }
                }
                if matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) {
                    opaque_visible.push(s_idx);
                } else {
                    translucent_visible.push(s_idx);
                }
            }

            let modern_single_pass_lm = supports_single_pass_lightmaps();
            let mut portal_batched_opaque: Vec<(u8, u32, u32, usize)> = if modern_single_pass_lm {
                Vec::with_capacity(opaque_visible.len())
            } else {
                Vec::new()
            };
            for &s_idx in &opaque_visible {
                let surf = &self.surfaces[s_idx];
                let texture_id = surf.texture_at(opts.material_time.unwrap_or(time_sec));
                let use_inline_lm = modern_single_pass_lm
                    && surf.blend == SurfaceBlend::Opaque
                    && lightmaps
                    && surf.lightmap_id != 0
                    && texture_id != 0
                    && !opts.no_bind_textures;
                if use_inline_lm
                    && surf.mover.is_none()
                    && surf.rotator.is_none()
                {
                    portal_batched_opaque.push((surf.cull_mode, texture_id, surf.lightmap_id, s_idx));
                    continue;
                }
                apply_cull_mode(surf.cull_mode);
                if matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0 {
                    glEnable(GL_ALPHA_TEST);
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
                    glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
                }
                if modern_single_pass_lm {
                    set_lightmap_texture(if use_inline_lm { surf.lightmap_id } else { 0 });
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
                let lod_indices = surface_lod_indices(surf, child_cam_pos, child_cam_fwd, curve_lod_bias);
                draw_surface_animated_base(surf, &lod_indices, child_cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts, None);
                if !use_inline_lm && lightmaps && surf.lightmap_id != 0 {
                    // Modulate static lightmap immediately per surface so coplanar
                    // overlapping BSP faces never double-darken the framebuffer.
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_DST_COLOR, GL_ZERO);
                    glDepthMask(0);
                    glDepthFunc(GL_EQUAL);
                    glEnable(GL_TEXTURE_2D);
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                    glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
                    glBegin(GL_TRIANGLES);
                    for &idx in lod_indices.as_ref() {
                        let v = &surf.vertices[idx as usize];
                        let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, opts);
                        glTexCoord2f(v.lightmap_uv[0], v.lightmap_uv[1]);
                        glVertex3f(pos[0], pos[1], pos[2]);
                    }
                    glEnd();
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
                glPopMatrix();
            }
            if !portal_batched_opaque.is_empty() {
                portal_batched_opaque.sort_by_key(|&(cull, tex, lm, _)| (cull, tex, lm));
                glDisable(GL_ALPHA_TEST);
                glEnable(GL_TEXTURE_2D);
                for &(cull, texture_id, lightmap_id, s_idx) in &portal_batched_opaque {
                    let surf = &self.surfaces[s_idx];
                    apply_cull_mode(cull);
                    let lod_indices = surface_lod_indices(surf, child_cam_pos, child_cam_fwd, curve_lod_bias);
                    draw_surface_animated_base(surf, &lod_indices, child_cam_pos, None, time_sec, opts, Some((texture_id, lightmap_id)));
                }
            }
            if modern_single_pass_lm {
                set_lightmap_texture(0);
            }
            glDisable(GL_ALPHA_TEST);
            if lightmaps {
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
            if let Some(ref model) = self.torch_model {
                for &(origin, pitch, yaw) in &self.torches {
                    let signed = clip_eq[0] * f64::from(origin[0])
                        + clip_eq[1] * f64::from(origin[1])
                        + clip_eq[2] * f64::from(origin[2])
                        + clip_eq[3];
                    if signed < -32.0
                        || (!opts.no_vis && !self.point_visible_from_leaf(child_pvs_src, origin, opts.portals))
                    {
                        continue;
                    }
                    if model.texture_id != 0 && !opts.no_bind_textures {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        glColor4f(0.85, 0.7, 0.4, 1.0);
                    }
                    glPushMatrix();
                    glTranslatef(origin[0], origin[1], origin[2]);
                    glRotatef(yaw, 0.0, 0.0, 1.0);
                    if pitch != 0.0 {
                        glRotatef(pitch, 0.0, 1.0, 0.0);
                    }
                    draw_smd_triangles(&model.mesh.vertices, &model.mesh);
                    glPopMatrix();
                }
            }
            let mut mirror_shadow_volumes: Vec<super::render::StencilShadowVolume> = Vec::new();
            if !opts.no_mesh_model && !opts.simple_items {
                for p in &self.pickups {
                    if p.respawn_timer > 0.0 {
                        continue;
                    }
                    let signed = clip_eq[0] * f64::from(p.origin[0])
                        + clip_eq[1] * f64::from(p.origin[1])
                        + clip_eq[2] * f64::from(p.origin[2])
                        + clip_eq[3];
                    if signed < -32.0
                        || (!opts.no_vis && !self.point_visible_from_leaf(child_pvs_src, p.origin, opts.portals))
                    {
                        continue;
                    }
                    let Some(model) = self.pickup_models.get(p.model_index) else {
                        continue;
                    };
                    if model.texture_id != 0 && !opts.no_bind_textures {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        glColor4f(0.8, 0.8, 0.8, 1.0);
                    }
                    glPushMatrix();
                    apply_cull_mode(model.cull_mode);
                    glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                    let spin = pickup_visual_yaw(p.kind, p.yaw, time_sec);
                    glMultMatrixf(pickup_yaw_matrix(spin).as_ptr());
                    draw_smd_triangles(&model.mesh.vertices, &model.mesh);
                    glPopMatrix();
                    glDisable(GL_CULL_FACE);
                    if opts.enhanced_shadows {
                        self.push_actor_stencil_shadow(
                            &mut mirror_shadow_volumes,
                            p.origin,
                            spin,
                            &model.mesh.vertices,
                            &model.mesh.faces,
                            &[],
                            child_cam_pos,
                            opts,
                        );
                    }
                }
            }
            if !opts.no_mesh_model {
                glDisable(GL_CULL_FACE);
                if let Some((pfeet, pyaw, _pvel, pweapon)) = opts.mirror_player.or(opts.third_person_player)
                    && !opts.third_person_player_death.is_some_and(|(_, _, gibbed)| gibbed)
                    && let Some(bot_model) = self.mirror_model()
                {
                    let distance = (0..3).map(|i| (child_cam_pos[i] - pfeet[i]).powi(2)).sum::<f32>().sqrt();
                    let level = (distance / opts.mesh_model_lod_bias.max(1.0)) as usize;
                    let lod = level.min(bot_model.lods.len()).checked_sub(1)
                        .filter(|_| opts.third_person_player_damage_levels == [0; 8])
                        .map(|index| &bot_model.lods[index]);
                    let model = lod.map_or(bot_model, |(model, _)| model);
                    let pose = if let Some((death_age, death_variant, _)) = opts.third_person_player_death {
                        bot_death_slot(&model.actions, death_age, death_variant)
                            .and_then(|s| pose_bot_model(model, &[s], &[]))
                    } else {
                        pose_bot_model_stateful(model, &self.local_player_anim.borrow())
                    };
                    let weapon_matrix = pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
                    let model = &model.model;
                    let vertices = pose.as_ref().map(|(v, _)| v.as_slice()).unwrap_or(&model.mesh.vertices);
                    if model.texture_id != 0 && !opts.no_bind_textures {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        if self.no_mipmaps_textures.contains(&model.texture_id) {
                            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
                        }
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        glColor4f(0.55, 0.58, 0.62, 1.0);
                    }
                    glPushMatrix();
                    glTranslatef(pfeet[0], pfeet[1], pfeet[2]);
                    glRotatef(pyaw + 90.0, 0.0, 0.0, 1.0);
                    let tp_levels = &opts.third_person_player_damage_levels;
                    let basis = [0, 1, 2].map(|i| [child_view[i], child_view[i+4], child_view[i+8]]);
                    let entity = weapon_entity_matrix(pfeet, [0., pyaw + 90., 0.]);
                    let lighting = self.sample_light_grid_and_dlights_scaled(
                        pfeet, &[], opts.ambient_light_scale, opts.direct_light_scale);
                    if bot_model.is_robotic && tp_levels.iter().any(|&l| l > 0) && !opts.no_bind_textures {
                        glBegin(GL_TRIANGLES);
                        for (verts, uvs) in &model.mesh.faces {
                            if self.face_uses_robot_damage_layer(bot_model, verts, tp_levels) {
                                continue;
                            }
                            for k in 0..3 {
                                let v = vertices[verts[k] as usize];
                                let uv = model.mesh.texcoords[uvs[k] as usize];
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(v[0], v[1], v[2]);
                            }
                        }
                        glEnd();
                        self.draw_robot_damage_layers(bot_model, vertices, tp_levels, None, [1.0, 1.0, 1.0]);
                    } else {
                        if opts.model_lighting && model.texture_id != 0 && !opts.no_bind_textures {
                            apply_cull_mode(model.cull_mode);
                            let drawn = pose.as_ref().and_then(|(_, matrices)| {
                                let skin = lod.map(|(_, skin)| skin).or(model.mesh.skeleton.as_ref())?;
                                super::render::draw_reflected_bones(&model.mesh, skin, matrices,
                                    entity.as_ref()?, basis, child_cam_pos, lighting)
                            });
                            if drawn.is_none() {
                                let normals = pose.as_ref().and_then(|(_, matrices)| {
                                    model.mesh.skeleton.as_ref().zip(model.mesh.rigid_source_normals.as_deref())
                                        .and_then(|(sk, src)| sk.rigid_normals_from_matrices(src, matrices).ok())
                                });
                                let (amb, color, dir) = lighting;
                                let (s, c) = axis_sin_cos(pyaw + 90.);
                                let local = [dir[0] * c + dir[1] * s, -dir[0] * s + dir[1] * c, dir[2]];
                                super::render::draw_lit_mesh::<true>(vertices, normals.as_deref().unwrap_or(&model.mesh.normals),
                                    &model.mesh, amb, color, local, [1.; 3], false);
                            }
                            glDisable(GL_CULL_FACE);
                        } else {
                            draw_smd_triangles(vertices, &model.mesh);
                        }
                        if !opts.no_bind_textures {
                            self.draw_bot_blood_overlays(bot_model, vertices, tp_levels, opts.show_blood);
                        }
                    }
                    if let Some(matrix) = weapon_matrix {
                        if opts.enhanced_shadows && opts.third_person_player_death.is_none() {
                            self.push_held_weapon_stencil_shadow(
                                &mut mirror_shadow_volumes,
                                pfeet,
                                pyaw + 90.0,
                                pweapon,
                                matrix,
                                &[],
                                child_cam_pos,
                                opts,
                            );
                        }
                        let show_flash = opts.mirror_player_fire_age.is_some_and(|age| age < 0.132);
                        if let Some(e) = entity {
                            let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(&e, matrix);
                            self.draw_attachment(pweapon, &world, show_flash,
                                opts.model_lighting.then_some(lighting), Some((basis, child_cam_pos)), false);
                        } else {
                            self.draw_held_weapon(pweapon, matrix, show_flash, None);
                        }
                    }
                    glPopMatrix();
                    if opts.enhanced_shadows && opts.third_person_player_death.is_none() {
                        self.push_actor_stencil_shadow(
                            &mut mirror_shadow_volumes,
                            pfeet,
                            pyaw + 90.0,
                            vertices,
                            &model.mesh.faces,
                            &[],
                            child_cam_pos,
                            opts,
                        );
                    }
                }
                let fallback_corpse_model = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next());
                for corpse in &self.player_corpses {
                    if time_sec >= corpse.despawn_time
                        || !self.clusters_visible_with_portals(child_pvs_pos, corpse.feet, opts.portals)
                    {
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
                    let Some((vertices, _)) = pose_bot_model(bot_model, &[slot], &[]) else {
                        continue;
                    };
                    let m = &bot_model.model;
                    if m.texture_id != 0 && !opts.no_bind_textures {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, m.texture_id);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        glColor4f(0.55, 0.58, 0.62, 1.0);
                    }
                    glPushMatrix();
                    glTranslatef(corpse.feet[0], corpse.feet[1], corpse.feet[2]);
                    glRotatef(corpse.yaw, 0.0, 0.0, 1.0);
                    if bot_model.is_robotic && corpse.body_group_levels.iter().any(|&l| l > 0) && !opts.no_bind_textures {
                        glBegin(GL_TRIANGLES);
                        for (verts, uvs) in &m.mesh.faces {
                            if self.face_uses_robot_damage_layer(bot_model, verts, &corpse.body_group_levels) {
                                continue;
                            }
                            for k in 0..3 {
                                let v = vertices[verts[k] as usize];
                                let uv = m.mesh.texcoords[uvs[k] as usize];
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(v[0], v[1], v[2]);
                            }
                        }
                        glEnd();
                        self.draw_robot_damage_layers(bot_model, &vertices, &corpse.body_group_levels, None, [1.0, 1.0, 1.0]);
                    } else {
                        draw_smd_triangles(&vertices, &m.mesh);
                        if !opts.no_bind_textures {
                            self.draw_bot_blood_overlays(bot_model, &vertices, &corpse.body_group_levels, opts.show_blood);
                        }
                    }
                    glPopMatrix();
                    if opts.enhanced_shadows {
                        self.push_actor_stencil_shadow(
                            &mut mirror_shadow_volumes,
                            corpse.feet,
                            corpse.yaw,
                            &vertices,
                            &m.mesh.faces,
                            &[],
                            child_cam_pos,
                            opts,
                        );
                    }
                }
                for (bot, model) in self.bots.iter().zip(&self.bot_models) {
                    if (bot.health <= 0 && bot.gibbed)
                        || !self.clusters_visible_with_portals(child_pvs_pos, bot.feet, opts.portals)
                    {
                        continue;
                    }
                    let Some(bot_model) = model.as_ref() else {
                        continue;
                    };
                    let model = bot_model;
                    let pose = if bot.health <= 0 {
                        let Some(slot) = bot_death_slot(&model.actions, (BOT_RESPAWN_DELAY - bot.respawn_timer).max(0.0), bot.death_variant) else {
                            continue;
                        };
                        pose_bot_model(model, &[slot], &[])
                    } else {
                        pose_bot_model_stateful(model, &bot.anim)
                    };
                    if bot.health <= 0 && pose.is_none() {
                        continue;
                    }
                    let weapon_matrix = pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
                    let model = &model.model;
                    let vertices = pose.as_ref().map(|(v, _)| v.as_slice()).unwrap_or(&model.mesh.vertices);
                    if model.texture_id != 0 && !opts.no_bind_textures {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        glColor4f(0.75, 0.75, 0.75, 1.0);
                    }
                    glPushMatrix();
                    glTranslatef(bot.feet[0], bot.feet[1], bot.feet[2]);
                    glRotatef(bot.yaw, 0.0, 0.0, 1.0);
                    if bot_model.is_robotic && bot.body_group_levels.iter().any(|&l| l > 0) && !opts.no_bind_textures {
                        glBegin(GL_TRIANGLES);
                        for (verts, uvs) in &model.mesh.faces {
                            if self.face_uses_robot_damage_layer(bot_model, verts, &bot.body_group_levels) {
                                continue;
                            }
                            for k in 0..3 {
                                let v = vertices[verts[k] as usize];
                                let uv = model.mesh.texcoords[uvs[k] as usize];
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(v[0], v[1], v[2]);
                            }
                        }
                        glEnd();
                        self.draw_robot_damage_layers(bot_model, vertices, &bot.body_group_levels, None, [1.0, 1.0, 1.0]);
                    } else {
                        draw_smd_triangles(vertices, &model.mesh);
                        if !opts.no_bind_textures {
                            self.draw_bot_blood_overlays(bot_model, vertices, &bot.body_group_levels, opts.show_blood);
                        }
                    }
                    if let Some(matrix) = weapon_matrix {
                        if opts.enhanced_shadows && bot.health > 0 {
                            self.push_held_weapon_stencil_shadow(
                                &mut mirror_shadow_volumes,
                                bot.feet,
                                bot.yaw,
                                bot.active_weapon,
                                matrix,
                                &[],
                                child_cam_pos,
                                opts,
                            );
                        }
                        self.draw_held_weapon(bot.active_weapon, matrix, bot.fire_animation_remaining > 0.0, None);
                    }
                    glPopMatrix();
                    if opts.enhanced_shadows && bot.health > 0 {
                        self.push_actor_stencil_shadow(
                            &mut mirror_shadow_volumes,
                            bot.feet,
                            bot.yaw,
                            vertices,
                            &model.mesh.faces,
                            &[],
                            child_cam_pos,
                            opts,
                        );
                    }
                }
            }

            // Stencil shadow volumes inside mirror reflection (using bit 0x80 with
            // GL_INVERT so the mirror's low recursion stencil bits 0x0f remain intact).
            if opts.enhanced_shadows {
                self.push_inline_brush_stencil_shadows(
                    &mut mirror_shadow_volumes,
                    time_sec,
                    &[],
                    child_cam_pos,
                    child_pvs_pos,
                    opts,
                );
            }
            if opts.enhanced_shadows && !mirror_shadow_volumes.is_empty() {
                const GL_INVERT_STENCIL: u32 = 0x150A;
                const GL_ZERO_STENCIL: u32 = 0x0000;
                const GL_FRONT_FACE_CULL: u32 = 0x0404;
                const GL_BACK_FACE_CULL: u32 = 0x0405;
                glColorMask(0, 0, 0, 0);
                glDepthMask(0);
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_STENCIL_TEST);
                glStencilMask(0x80);
                glStencilFunc(GL_EQUAL_STENCIL, active_stencil, 0x7F);
                glStencilOp(GL_KEEP, GL_KEEP, GL_INVERT_STENCIL);
                glEnable(GL_CULL_FACE);
                // Match OG BuildAndRenderStencilShadowVolume (0x200762a0): flip cull
                // order inside reflected portal views (VIEW_FLAG_PORTAL_CLIP_PLANE).
                glCullFace(GL_FRONT_FACE_CULL);
                super::render::draw_stencil_shadow_volume_geometry(&mirror_shadow_volumes);
                glCullFace(GL_BACK_FACE_CULL);
                super::render::draw_stencil_shadow_volume_geometry(&mirror_shadow_volumes);
                glDisable(GL_CULL_FACE);
                glColorMask(1, 1, 1, 1);
                glStencilFunc(GL_EQUAL_STENCIL, active_stencil | 0x80, 0xFF);
                glStencilOp(GL_KEEP, GL_KEEP, GL_ZERO_STENCIL);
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
                glEnable(GL_DEPTH_TEST);
                glDepthMask(1);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glStencilMask(0xFF);
                glStencilFunc(GL_EQUAL_STENCIL, active_stencil, 0xFF);
                glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
            }

            // Translucent / additive animated surfaces inside the portal/mirror.
            glDepthMask(0);
            glEnable(GL_BLEND);
            for &s_idx in &translucent_visible {
                let surf = &self.surfaces[s_idx];
                apply_cull_mode(surf.cull_mode);
                match surf.blend {
                    SurfaceBlend::Additive | SurfaceBlend::AdditiveAlpha | SurfaceBlend::VertDecay(_) => {
                        glBlendFunc(GL_ONE, GL_ONE);
                    }
                    SurfaceBlend::Alpha(_) => glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA),
                    _ => {}
                }
                let texture_id = surf.texture_at(opts.material_time.unwrap_or(time_sec));
                if texture_id != 0 && !opts.no_bind_textures {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, texture_id);
                } else {
                    glDisable(GL_TEXTURE_2D);
                }
                let alpha = match surf.blend {
                    SurfaceBlend::Alpha(a) => a,
                    _ => surf.tint[3],
                };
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
                let lod_indices = surface_lod_indices(surf, child_cam_pos, child_cam_fwd, curve_lod_bias);
                if surf.depth_write {
                    glDepthMask(1);
                }
                draw_surface_animated_base(surf, &lod_indices, child_cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts, None);
                if surf.depth_write {
                    glDepthMask(0);
                }
                glPopMatrix();
            }
            glDisable(GL_BLEND);
            glDepthMask(1);

            // Render stepped particle sprays inside the portal/mirror view (0x20075380 -> 0x2002dd70).
            // Mirror views (VIEW_FLAG_MIRROR / dwFlags & 2) negate the billboard up axis.
            {
                let child_spray_right = [child_view[0], child_view[4], child_view[8]];
                let child_spray_up = if flip_front_face {
                    [-child_view[1], -child_view[5], -child_view[9]]
                } else {
                    [child_view[1], child_view[5], child_view[9]]
                };
                glDisable(GL_CULL_FACE);
                self.render_particle_sprays_in_view(
                    material_time,
                    demo_time_active,
                    opts,
                    Some(child_view),
                    child_spray_right,
                    child_spray_up,
                    i32::MIN,
                    i32::MAX,
                    false,
                    None,
                    |lo, hi| {
                        aabb_behind_clip_plane(child_far, lo, hi)
                            || mask_planes.as_ref().is_some_and(|planes| {
                                planes.iter().copied().any(|p| aabb_behind_clip_plane(p, lo, hi))
                            })
                            || aabb_behind_clip_plane(clip_eq, lo, hi)
                            || child_frustum_planes
                                .as_ref()
                                .is_some_and(|planes| aabb_outside_frustum(planes, lo, hi))
                            || (!opts.no_vis
                                && child_pvs_src.is_some()
                                && !self.point_visible_from_raw_leaf(
                                    child_pvs_src,
                                    [
                                        (lo[0] + hi[0]) * 0.5,
                                        (lo[1] + hi[1]) * 0.5,
                                        (lo[2] + hi[2]) * 0.5,
                                    ],
                                    opts.portals,
                                ))
                    },
                );
                glDepthMask(1);
                glDisable(GL_BLEND);
                glColor4f(1.0, 1.0, 1.0, 1.0);
            }

            if !projectiles.is_empty() || !impacts.is_empty() || (opts.particles && !self.world_effects.borrow().is_empty()) {
                let child_cam_right = [child_view[0], child_view[4], child_view[8]];
                let child_cam_up = [child_view[1], child_view[5], child_view[9]];
                glDisable(GL_CULL_FACE);
                self.draw_projectiles_and_effects(
                    projectiles,
                    impacts,
                    child_cam_pos,
                    child_cam_right,
                    child_cam_up,
                    time_sec,
                    opts,
                );
            }

            glDisable(GL_CLIP_PLANE0);
            glFrontFace(GL_CCW);
            glPopMatrix();

            // Restore the mirror surface's own depth so later passes occlude against the mirror plane.
            glStencilFunc(GL_EQUAL_STENCIL, active_stencil, 0xFF);
            glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
            glColorMask(0, 0, 0, 0);
            glDepthMask(1);
            glDepthFunc(GL_ALWAYS_STENCIL);
            apply_cull_mode(mirror.cull_mode);
            glPushMatrix();
            if let Some(lift) = mirror.mover.and_then(|i| self.lifts.get(i)) {
                let t = lift.translation();
                glTranslatef(t[0], t[1], t[2]);
            }
            if let Some(rot) = mirror.rotator.and_then(|i| self.rotators.get(i)) {
                glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
            }
            glBegin(GL_TRIANGLES);
            for &idx in &mirror.indices {
                let v = &mirror.vertices[idx as usize];
                glVertex3f(v.position[0], v.position[1], v.position[2]);
            }
            glEnd();
            glPopMatrix();
            glDepthFunc(GL_LEQUAL);
            glColorMask(1, 1, 1, 1);

            if depth > 0 {
                // Restore parent stencil value on the nested portal mask.
                glStencilFunc(GL_EQUAL_STENCIL, active_stencil, 0xFF);
                glStencilOp(GL_KEEP, GL_KEEP, GL_DECR);
                glColorMask(0, 0, 0, 0);
                glDepthMask(0);
                apply_cull_mode(mirror.cull_mode);
                glPushMatrix();
                if let Some(lift) = mirror.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = mirror.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                glBegin(GL_TRIANGLES);
                for &idx in &mirror.indices {
                    let v = &mirror.vertices[idx as usize];
                    glVertex3f(v.position[0], v.position[1], v.position[2]);
                }
                glEnd();
                glPopMatrix();
                glColorMask(1, 1, 1, 1);
                glDepthMask(1);
            } else {
                glDisable(GL_STENCIL_TEST);
            }
            glDisable(GL_CULL_FACE);
        }
    }}
}
