use std::collections::HashMap;
use std::os::raw::c_int;

use crate::renderer::formats::lightmap::{self, SIDE as LIGHTMAP_SIDE};
use crate::renderer::formats::resource::{
    apply_texcoord_mods, lava_preview_uv, vert_decay_alpha,
    ShaderColorMode, TexGenMode, WaveDeformSpec,
};
use crate::renderer::formats::slv_geometry::Vertex;

use super::gl::*;
use super::types::*;
use super::*;
use super::loader::*;

pub(super) fn collect_stencil_silhouette_edges(
    vertices: &[[f32; 3]],
    faces: &[([u16; 3], [u16; 3])],
    local_ldir: [f32; 3],
) -> Vec<([f32; 3], [f32; 3])> {
    let mut front_edges: std::collections::HashSet<(u16, u16)> = std::collections::HashSet::with_capacity(faces.len() * 2);
    let mut ordered_front_edges: Vec<(u16, u16)> = Vec::with_capacity(faces.len() * 2);
    for (verts, _) in faces {
        let p0 = vertices[verts[0] as usize];
        let p1 = vertices[verts[1] as usize];
        let p2 = vertices[verts[2] as usize];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let nx = e1[1] * e2[2] - e1[2] * e2[1];
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        let nz = e1[0] * e2[1] - e1[1] * e2[0];
        if nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2] > 0.0 {
            let tri_edges = [(verts[0], verts[1]), (verts[1], verts[2]), (verts[2], verts[0])];
            for edge in tri_edges {
                front_edges.insert(edge);
                ordered_front_edges.push(edge);
            }
        }
    }
    ordered_front_edges
        .into_iter()
        .filter(|&(a, b)| !front_edges.contains(&(b, a)))
        .map(|(a, b)| (vertices[a as usize], vertices[b as usize]))
        .collect()
}

pub(super) fn frustum_planes_world(
    cam_pos: [f32; 3],
    yaw_deg: f32,
    pitch_deg: f32,
    fov_deg: f32,
    aspect: f32,
) -> [[f32; 4]; 4] {
    let yr = yaw_deg.to_radians();
    let pr = pitch_deg.to_radians();
    let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
    let right = [yr.cos(), yr.sin(), 0.0];
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    let tan_v = (fov_deg * 0.5).to_radians().tan();
    let tan_h = tan_v * aspect.max(0.1);
    let make_plane = |n: [f32; 3]| -> [f32; 4] {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        let nx = n[0] / len;
        let ny = n[1] / len;
        let nz = n[2] / len;
        [nx, ny, nz, nx * cam_pos[0] + ny * cam_pos[1] + nz * cam_pos[2]]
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
        let dot = p[0] * n[0] + p[1] * n[1] + p[2] * n[2];
        let rx = p[0] - 2.0 * dot * n[0];
        let ry = p[1] - 2.0 * dot * n[1];
        let rz = p[2] - 2.0 * dot * n[2];
        let rw = rx * refl_cam[0] + ry * refl_cam[1] + rz * refl_cam[2];
        [rx, ry, rz, rw]
    })
}

unsafe fn draw_smd_triangles(vertices: &[[f32; 3]], mesh: &crate::renderer::formats::smd::SmdModelData) { unsafe {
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

type PosedBotGeometry = (Vec<[f32; 3]>, Vec<[f32; 16]>);

fn pose_bot_model(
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
    let vertices = skeleton.rigid_vertices_from_matrices(source, &matrices).ok()?;
    Some((vertices, matrices))
}

struct PortalRenderCtx<'a> {
    opts: &'a RenderOptions,
    cam_pos: [f32; 3],
    cam_forward: [f32; 3],
    pvs_cam_pos: [f32; 3],
    time_sec: f32,
    lightmaps: bool,
    curve_lod_bias: f32,
    projectiles: &'a [Projectile],
    impacts: &'a [ImpactEffect],
}

impl LoadedMap {
    pub(super) unsafe fn draw_additive_env_layers(&self, surf: &LoadedSurface, cam_pos: [f32; 3], time_sec: f32) { unsafe {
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
            let su = layer.scroll[0] * time_sec;
            let sv = layer.scroll[1] * time_sec;
            let du = su - su.ceil();
            let dv = sv - sv.ceil();
            glBindTexture(GL_TEXTURE_2D, layer.texture_id);
            glColor4f(layer.alpha, layer.alpha, layer.alpha, 1.0);
            glBegin(GL_TRIANGLES);
            for triangle in surf.indices.chunks_exact(3) {
                let vertices = [
                    &surf.vertices[triangle[0] as usize],
                    &surf.vertices[triangle[1] as usize],
                    &surf.vertices[triangle[2] as usize],
                ];
                let coords = vertices.map(|v| {
                    let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                        v.position, v.normal, eye, layer.scale)?;
                    let uv = crate::renderer::formats::slv_geometry::rotate_uv(
                        uv, layer.rotate_deg_per_sec, time_sec);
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
        let dir_from_angles = |p_deg: f32, y_deg: f32| -> ([f32; 3], [f32; 3]) {
            let (sp, cp) = p_deg.to_radians().sin_cos();
            let (sy, cy) = y_deg.to_radians().sin_cos();
            // Sdl3Window forward = [-sin(yaw)*cos(pitch), cos(yaw)*cos(pitch), -sin(pitch)]
            let fwd = [-sy * cp, cy * cp, -sp];
            let right = [cy, sy, 0.0];
            (fwd, right)
        };
        let (focus_fwd, _) = dir_from_angles(clamped_pitch, yaw_deg);
        let focus = [
            eye_pos[0] + focus_fwd[0] * 512.0,
            eye_pos[1] + focus_fwd[1] * 512.0,
            eye_pos[2] + focus_fwd[2] * 512.0,
        ];
        let (half_fwd, half_right) = dir_from_angles(pitch_deg * 0.5, yaw_deg);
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

    unsafe fn draw_held_weapon(
        &self,
        weapon_idx: usize,
        weapon_matrix: &[f32; 16],
        show_flash: bool,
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
        if weapon.texture_id != 0 {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, weapon.texture_id);
            glColor4f(1.0, 1.0, 1.0, 1.0);
        } else {
            glDisable(GL_TEXTURE_2D);
            glColor4f(0.75, 0.75, 0.75, 1.0);
        }
        glPushMatrix();
        glMultMatrixf(weapon_matrix.as_ptr());
        glBegin(GL_TRIANGLES);
        for (verts, uvs) in &mesh.faces {
            if crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden) {
                continue;
            }
            for k in 0..3 {
                let v = mesh.vertices[verts[k] as usize];
                let uv = mesh.texcoords[uvs[k] as usize];
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(v[0], v[1], v[2]);
            }
        }
        glEnd();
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
            glBegin(GL_TRIANGLES);
            for (verts, uvs) in &mesh.faces {
                if !crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden) {
                    continue;
                }
                for k in 0..3 {
                    let v = mesh.vertices[verts[k] as usize];
                    let uv = mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            glEnd();
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
        glPopMatrix();
    }}

    unsafe fn draw_projectiles_and_effects(
        &self,
        projectiles: &[Projectile],
        impacts: &[ImpactEffect],
        cam_pos: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        time_sec: f32,
        opts: &RenderOptions,
    ) { unsafe {
        for proj in projectiles {
            let model_opt = match proj.weapon_idx {
                3 => self.grenade_model.as_ref(),
                5 => self.rocket_model.as_ref(),
                _ => None,
            };
            if let Some(model) = model_opt {
                if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                } else {
                    glDisable(GL_TEXTURE_2D);
                }
                glColor4f(1.0, 1.0, 1.0, 1.0);
                let yaw_deg = proj.vel[1].atan2(proj.vel[0]).to_degrees();
                let horiz = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1]).sqrt();
                let pitch_deg = (-proj.vel[2]).atan2(horiz.max(1e-4)).to_degrees();
                glPushMatrix();
                glTranslatef(proj.pos[0], proj.pos[1], proj.pos[2]);
                glRotatef(yaw_deg, 0.0, 0.0, 1.0);
                glRotatef(pitch_deg, 0.0, 1.0, 0.0);
                glRotatef(time_sec * 250.0, 1.0, 0.0, 0.0);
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
            } else if let Some((spec, frames)) = match proj.weapon_idx {
                6 => self.impact_anims.proj_blaster.as_ref(),
                8 => self.impact_anims.proj_sonic.as_ref(),
                _ => None,
            } {
                glEnable(GL_BLEND);
                glDepthMask(0);
                if proj.weapon_idx == 6
                    && let Some((_, trail_frames)) = &self.impact_anims.hb_fly_trail
                    && let Some(&trail_tex) = trail_frames.first()
                    && trail_tex != 0
                {
                    // ClientDrawProjectileRadialEffect (0x10018940): 16-vertex triangle fan cone
                    const RING: [[f32; 2]; 14] = [
                        [0.0, 1.0],
                        [0.4338837, 0.9009689],
                        [0.7818315, 0.6234898],
                        [0.9749279, 0.2225209],
                        [0.9749279, -0.2225209],
                        [0.7818315, -0.6234898],
                        [0.4338837, -0.9009689],
                        [0.0, -1.0],
                        [-0.4338837, -0.9009689],
                        [-0.7818315, -0.6234898],
                        [-0.9749279, -0.2225209],
                        [-0.9749279, 0.2225209],
                        [-0.7818315, 0.6234898],
                        [-0.4338837, 0.9009689],
                    ];
                    let vlen = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2]).sqrt();
                    let fwd = if vlen > 1e-4 {
                        [proj.vel[0] / vlen, proj.vel[1] / vlen, proj.vel[2] / vlen]
                    } else {
                        [1.0, 0.0, 0.0]
                    };
                    let ref_up = if fwd[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
                    let rx = fwd[1] * ref_up[2] - fwd[2] * ref_up[1];
                    let ry = fwd[2] * ref_up[0] - fwd[0] * ref_up[2];
                    let rz = fwd[0] * ref_up[1] - fwd[1] * ref_up[0];
                    let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
                    let p_right = [rx / rlen, ry / rlen, rz / rlen];
                    let p_up = [
                        p_right[1] * fwd[2] - p_right[2] * fwd[1],
                        p_right[2] * fwd[0] - p_right[0] * fwd[2],
                        p_right[0] * fwd[1] - p_right[1] * fwd[0],
                    ];
                    let scale = ((time_sec - proj.spawn_time) * 40.0 - 2.0).clamp(0.1, 15.0);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, trail_tex);
                    glBegin(GL_TRIANGLES);
                    for i in 0..14 {
                        let [cx0, cy0] = RING[i];
                        let [cx1, cy1] = RING[(i + 1) % 14];
                        glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 1.0);
                        glTexCoord2f(0.5, 0.5);
                        glVertex3f(proj.pos[0], proj.pos[1], proj.pos[2]);
                        glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 0.0);
                        for [cx, cy] in [[cx0, cy0], [cx1, cy1]] {
                            let vx = (p_right[0] * cx + p_up[0] * cy - fwd[0] * 15.0) * scale + proj.pos[0];
                            let vy = (p_right[1] * cx + p_up[1] * cy - fwd[1] * 15.0) * scale + proj.pos[1];
                            let vz = (p_right[2] * cx + p_up[2] * cy - fwd[2] * 15.0) * scale + proj.pos[2];
                            glTexCoord2f(cx, cy);
                            glVertex3f(vx, vy, vz);
                        }
                    }
                    glEnd();
                }
                let inst = PolyBlendInstance {
                    origin: proj.pos,
                    end_origin: None,
                    spec: spec.clone(),
                    frames: frames.clone(),
                    start_time: 0.0,
                    is_sky: false,
                    sky_sun_dir: false,
                    attached_lift: None,
                    attached_rotator: None,
                    targetname: None,
                    enabled: true,
                    fade_alpha: std::cell::Cell::new(1.0),
                };
                draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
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
                        let inst = PolyBlendInstance {
                            origin: start,
                            end_origin: Some(imp.pos),
                            spec: spec.clone(),
                            frames: frames.clone(),
                            start_time: time_sec,
                            is_sky: false,
                            sky_sun_dir: false,
                            attached_lift: None,
                            attached_rotator: None,
                            targetname: None,
                            enabled: true,
                            fade_alpha: std::cell::Cell::new(1.0),
                        };
                        draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                }
                if imp.oil || imp.blood {
                    let variants = if imp.oil { &self.impact_anims.oil } else { &self.impact_anims.blood };
                    if opts.show_blood
                        && let Some(state) = evaluate_air_blood_sprite(imp.pos, imp.ttl, 1.0, variants.len(), seed as u32)
                    {
                        let (spec, frames) = &variants[state.variant_idx];
                        let mut pspec = spec.clone();
                        pspec.width = state.radius;
                        pspec.height = state.radius;
                        pspec.tint = state.color;
                        let (sin_a, cos_a) = state.angle_rad.sin_cos();
                        let rot_right = [
                            cam_right[0] * cos_a + cam_up[0] * sin_a,
                            cam_right[1] * cos_a + cam_up[1] * sin_a,
                            cam_right[2] * cos_a + cam_up[2] * sin_a,
                        ];
                        let rot_up = [
                            cam_up[0] * cos_a - cam_right[0] * sin_a,
                            cam_up[1] * cos_a - cam_right[1] * sin_a,
                            cam_up[2] * cos_a - cam_right[2] * sin_a,
                        ];
                        let inst = PolyBlendInstance {
                            origin: state.origin,
                            end_origin: None,
                            spec: pspec,
                            frames: frames.clone(),
                            start_time: time_sec - (1.0 - imp.ttl).max(0.0),
                            is_sky: false,
                            sky_sun_dir: false,
                            attached_lift: None,
                            attached_rotator: None,
                            targetname: None,
                            enabled: true,
                            fade_alpha: std::cell::Cell::new(1.0),
                        };
                        draw_poly_blend_instance(&inst, cam_pos, rot_right, rot_up, self.sun_dir, time_sec);
                    }
                    continue;
                }
                if imp.weapon_idx == Some(8) {
                    // SonicCloud (event 0x52, weapon_actions.ses): swirling additive blue
                    // Lens/flare5_blue ParticleSpray; do not fall through to orange Explode*.
                    if let Some((spec, frames)) = &self.impact_anims.sonic_cloud {
                        let age = (3.0 - imp.ttl).max(0.0);
                        let fade = (imp.ttl / 3.0).clamp(0.0, 1.0);
                        let base_seed = (imp.pos[0].to_bits() ^ imp.pos[1].to_bits() ^ imp.pos[2].to_bits()) as usize;
                        for p in 0..24usize {
                            let h = (base_seed.wrapping_add(p.wrapping_mul(2_654_435_761))) as u32;
                            let h2 = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            let h3 = h2.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            let angle0 = ((h & 0xffff) as f32 / 65535.0) * std::f32::consts::TAU;
                            let elev = (((h2 & 0xffff) as f32 / 65535.0) - 0.5) * std::f32::consts::PI;
                            let rad = 18.0 + ((h3 & 0xffff) as f32 / 65535.0) * 65.0;
                            let spin = angle0 + age * (1.2 + (p % 5) as f32 * 0.35);
                            let wave = (age * 2.5 + angle0).sin() * 14.0;
                            let px = imp.pos[0] + spin.cos() * elev.cos() * rad;
                            let py = imp.pos[1] + spin.sin() * elev.cos() * rad;
                            let pz = imp.pos[2] + elev.sin() * rad + wave;
                            let sz = 6.0 + ((h >> 16) & 0x7) as f32;
                            let mut pspec = spec.clone();
                            pspec.width = sz;
                            pspec.height = sz;
                            let inst = PolyBlendInstance {
                                origin: [px, py, pz],
                                end_origin: None,
                                spec: pspec,
                                frames: frames.clone(),
                                start_time: time_sec - age,
                                is_sky: false,
                                sky_sun_dir: false,
                                attached_lift: None,
                                attached_rotator: None,
                                targetname: None,
                                enabled: true,
                                fade_alpha: std::cell::Cell::new(fade),
                            };
                            draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                        }
                    }
                    continue;
                }
                let (variants, max_ttl) = match imp.weapon_idx {
                    Some(6) if !self.impact_anims.hb_exp.is_empty() => (&self.impact_anims.hb_exp, 0.45f32),
                    Some(5) if !self.impact_anims.rocket_exp.is_empty() => (&self.impact_anims.rocket_exp, 0.45f32),
                    Some(3) if !self.impact_anims.grenade_exp.is_empty() => (&self.impact_anims.grenade_exp, 0.45f32),
                    _ if imp.size >= 8.0 => (&self.impact_anims.explode, 0.45f32),
                    _ if imp.color[2] > imp.color[0] => (&self.impact_anims.plasma, 0.45f32),
                    _ => (&self.impact_anims.smoke, 0.35f32),
                };
                if !variants.is_empty() {
                    let (spec, frames) = &variants[seed % variants.len()];
                    let age = (max_ttl - imp.ttl).max(0.0);
                    let inst = PolyBlendInstance {
                        origin: imp.pos,
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: time_sec - age,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                        fade_alpha: std::cell::Cell::new(1.0),
                    };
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
                for e in effects.iter() {
                    if let Some(vel) = e.vel {
                        let age = (time_sec - e.inst.start_time).max(0.0);
                        let mut moved = e.inst.clone();
                        moved.origin = [
                            e.inst.origin[0] + vel[0] * age,
                            e.inst.origin[1] + vel[1] * age,
                            e.inst.origin[2] + vel[2] * age,
                        ];
                        moved.fade_alpha.set((1.0 - age).clamp(0.0, 1.0));
                        draw_poly_blend_instance(&moved, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    } else {
                        draw_poly_blend_instance(&e.inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                }
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
    }}

    unsafe fn render_portal_surfaces_recursive(
        &self,
        ctx: &PortalRenderCtx<'_>,
        depth: u8,
        skip_surface: Option<usize>,
        frustum_planes: Option<&[[f32; 4]; 4]>,
    ) { unsafe {
        let PortalRenderCtx {
            opts, cam_pos, cam_forward, pvs_cam_pos, time_sec, lightmaps, curve_lod_bias, projectiles, impacts,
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
        for m_idx in 0..self.surfaces.len() {
            if skip_surface == Some(m_idx) {
                continue;
            }
            let mirror = &self.surfaces[m_idx];
            if !mirror.is_portal_surface()
                || mirror.vertices.is_empty()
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
            let n_len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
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
                if aabb_outside_frustum(planes, bmin, bmax) {
                    continue;
                }
            }
            if !opts.no_vis
                && !self.surface_pvs_visible_from_leaf(pvs_src, mirror, n, rot_ref, lift_t, time_sec, opts.portals)
            {
                continue;
            }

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
                    let tx = center[0] - (rot3[0][0] * o[0] + rot3[0][1] * o[1] + rot3[0][2] * o[2]);
                    let ty = center[1] - (rot3[1][0] * o[0] + rot3[1][1] * o[1] + rot3[1][2] * o[2]);
                    let tz = center[2] - (rot3[2][0] * o[0] + rot3[2][1] * o[1] + rot3[2][2] * o[2]);
                    let mat: [f32; 16] = [
                        rot3[0][0], rot3[1][0], rot3[2][0], 0.0,
                        rot3[0][1], rot3[1][1], rot3[2][1], 0.0,
                        rot3[0][2], rot3[1][2], rot3[2][2], 0.0,
                        tx,         ty,         tz,         1.0,
                    ];
                    let d_clip = -(fwd[0] * o[0] + fwd[1] * o[1] + fwd[2] * o[2]);
                    let clip = [f64::from(fwd[0]), f64::from(fwd[1]), f64::from(fwd[2]), f64::from(d_clip)];
                    (mat, clip, false, o, fwd, o)
                } else {
                    // Mirror surface (dwFlags & 0x20 == 0)
                    let d = -(n[0] * p[0] + n[1] * p[1] + n[2] * p[2]);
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
                    let fwd_dot = cam_forward[0] * n[0] + cam_forward[1] * n[1] + cam_forward[2] * n[2];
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

            for &s_idx in &opaque_visible {
                let surf = &self.surfaces[s_idx];
                apply_cull_mode(surf.cull_mode);
                let texture_id = surf.texture_at(time_sec);
                if matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0 {
                    glEnable(GL_ALPHA_TEST);
                    glAlphaFunc(GL_GEQUAL, 128.0 / 255.0);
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
                draw_surface_animated_base(surf, &lod_indices, child_cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                glPopMatrix();
            }
            glDisable(GL_ALPHA_TEST);
            if lightmaps {
                glEnable(GL_BLEND);
                glBlendFunc(GL_DST_COLOR, GL_ZERO);
                glDepthMask(0);
                glDepthFunc(GL_EQUAL);
                glEnable(GL_TEXTURE_2D);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                for &s_idx in &opaque_visible {
                    let surf = &self.surfaces[s_idx];
                    if surf.lightmap_id == 0 {
                        continue;
                    }
                    apply_cull_mode(surf.cull_mode);
                    glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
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
                    glBegin(GL_TRIANGLES);
                    for &idx in lod_indices.as_ref() {
                        let v = &surf.vertices[idx as usize];
                        glTexCoord2f(v.lightmap_uv[0], v.lightmap_uv[1]);
                        glVertex3f(v.position[0], v.position[1], v.position[2]);
                    }
                    glEnd();
                    glPopMatrix();
                }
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
                    glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                    glRotatef(pickup_visual_yaw(p.kind, p.yaw, time_sec), 0.0, 0.0, 1.0);
                    draw_smd_triangles(&model.mesh.vertices, &model.mesh);
                    glPopMatrix();
                }
            }
            if !opts.no_mesh_model {
                glDisable(GL_CULL_FACE);
                if let Some((pfeet, pyaw, pvel, pweapon)) = opts.mirror_player.or(opts.third_person_player)
                    && !opts.third_person_player_death.is_some_and(|(_, _, gibbed)| gibbed)
                    && let Some(model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next())
                {
                    let slots = if let Some((death_age, death_variant, _)) = opts.third_person_player_death {
                        bot_death_slot(&model.actions, death_age, death_variant).map(|s| vec![s])
                    } else {
                        bot_animation_slots(&model.actions, pvel, time_sec, opts.mirror_player_fire_age, pweapon, 0.0)
                    };
                    let pose = slots.and_then(|slots| pose_bot_model(model, &slots, &[]));
                    let weapon_matrix = pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
                    let model = &model.model;
                    let vertices = pose.as_ref().map(|(v, _)| v.as_slice()).unwrap_or(&model.mesh.vertices);
                    if model.texture_id != 0 && !opts.no_bind_textures {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        glColor4f(0.55, 0.58, 0.62, 1.0);
                    }
                    glPushMatrix();
                    glTranslatef(pfeet[0], pfeet[1], pfeet[2]);
                    glRotatef(pyaw + 90.0, 0.0, 0.0, 1.0);
                    draw_smd_triangles(vertices, &model.mesh);
                    if let Some(matrix) = weapon_matrix {
                        let show_flash = opts.mirror_player_fire_age.is_some_and(|age| age < 0.132);
                        self.draw_held_weapon(pweapon, matrix, show_flash);
                    }
                    glPopMatrix();
                }
                if let Some(model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next()) {
                    for corpse in &self.player_corpses {
                        if time_sec >= corpse.despawn_time
                            || !self.clusters_visible_with_portals(child_pvs_pos, corpse.feet, opts.portals)
                        {
                            continue;
                        }
                        let age = (time_sec - corpse.death_time).max(0.0);
                        let Some(slot) = bot_death_slot(&model.actions, age, corpse.death_variant.into()) else {
                            continue;
                        };
                        let Some((vertices, _)) = pose_bot_model(model, &[slot], &[]) else {
                            continue;
                        };
                        let m = &model.model;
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
                        draw_smd_triangles(&vertices, &m.mesh);
                        glPopMatrix();
                    }
                }
                for (bot, model) in self.bots.iter().zip(&self.bot_models) {
                    if (bot.health <= 0 && bot.gibbed)
                        || !self.clusters_visible_with_portals(child_pvs_pos, bot.feet, opts.portals)
                    {
                        continue;
                    }
                    let Some(model) = model.as_ref() else {
                        continue;
                    };
                    let fire_age = (bot.fire_animation_remaining > 0.0)
                        .then_some(0.132 - bot.fire_animation_remaining);
                    let slots = if bot.health <= 0 {
                        bot_death_slot(&model.actions, (BOT_RESPAWN_DELAY - bot.respawn_timer).max(0.0), bot.death_variant)
                            .map(|s| vec![s])
                    } else {
                        bot_animation_slots(
                            &model.actions,
                            bot.velocity,
                            time_sec,
                            fire_age,
                            bot.active_weapon,
                            bot.pain_animation_remaining,
                        )
                    };
                    let pose = slots.and_then(|slots| pose_bot_model(model, &slots, &[]));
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
                    draw_smd_triangles(vertices, &model.mesh);
                    if let Some(matrix) = weapon_matrix {
                        self.draw_held_weapon(bot.active_weapon, matrix, bot.fire_animation_remaining > 0.0);
                    }
                    glPopMatrix();
                }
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
                let texture_id = surf.texture_at(time_sec);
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
                draw_surface_animated_base(surf, &lod_indices, child_cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                glPopMatrix();
            }
            glDisable(GL_BLEND);
            glDepthMask(1);

            if !projectiles.is_empty() || !impacts.is_empty() || (opts.particles && !self.world_effects.borrow().is_empty()) {
                let mut child_view = [0.0f32; 16];
                glGetFloatv(GL_MODELVIEW_MATRIX, child_view.as_mut_ptr());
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
        let RenderCamera {
            pos: cam_pos, yaw_deg, pitch_deg, width: win_w, height: win_h, fov,
        } = camera;
        let ViewWeaponFrame {
            active_weapon,
            recoil_kick,
            fire_elapsed: weapon_fire_elapsed,
            release_elapsed: weapon_release_elapsed,
            switch: weapon_switch,
            hand: weapon_hand,
            gun_offset: v_gun_offset,
            shotgun_reload,
            horizontal_speed,
            on_ground,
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
        let lightmaps = opts.lightmaps && !opts.full_bright;
        if opts.light_styles != self.last_light_styles_opt.get() {
            self.last_light_styles_opt.set(opts.light_styles);
            self.lightmaps_dirty.set(true);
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
                    lightmap::composite_lightmap_styles(
                        base,
                        &mut composited,
                        &atlases.placements,
                        refs,
                        &atlases.images,
                        |style_idx| light_style_rgb(&self.light_styles, &break_scale, style_idx, opts.light_styles),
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
        let aspect = (win_w.max(1) as f64) / (win_h.max(1) as f64);
        let near = f64::from(opts.z_near.max(0.1));
        let far = f64::from(opts.z_far.max(opts.z_near + 1.0));
        let top = near * (f64::from(fov.clamp(50.0, 120.0)) * 0.5).to_radians().tan();
        let right = top * aspect;
        let frustum_planes = frustum_planes_world(cam_pos, yaw_deg, pitch_deg, fov.clamp(50.0, 120.0), aspect as f32);
        if !opts.draw_world || opts.no_draw {
            unsafe {
                glClearColor(0.0, 0.0, 0.0, 1.0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            }
            return;
        }

        unsafe {
            if opts.tex_procedures {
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
                    let w = procedure.width() as c_int;
                    let h = procedure.height() as c_int;
                    if let Some(pixels) = procedure.advance(time_sec) {
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    }
                }
                for (id, procedure) in &mut *self.water_procedures.borrow_mut() {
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
                        let pixels = procedure.advance(frame);
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                        *last_frame = frame;
                    }
                }
            }
            }
            glClearColor(opts.sky_color[0], opts.sky_color[1], opts.sky_color[2], 1.0);
            let curve_lod_bias = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_lod_bias(self.world_detail);
            let (cam_sp, cam_cp) = pitch_deg.to_radians().sin_cos();
            let (cam_sy, cam_cy) = yaw_deg.to_radians().sin_cos();
            let cam_forward = [-cam_sy * cam_cp, cam_cy * cam_cp, -cam_sp];
            if opts.enhanced_shadows {
                glClearStencil(0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            } else {
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
            }
            let mut stencil_shadow_volumes: Vec<([f32; 3], f32, [f32; 3], Vec<([f32; 3], [f32; 3])>)> = Vec::new();

            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            glFrustum(-right, right, -top, top, near, far);

            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();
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
            glRotatef(bob_tilt.1 + opts.damage_roll_deg, 0.0, 0.0, 1.0);
            glRotatef(-(pitch_deg + bob_tilt.0), 1.0, 0.0, 0.0);
            glRotatef(-yaw_deg, 0.0, 1.0, 0.0);
            // SLV world coordinates are Z-up; rotate -90 deg around X to map +Z -> +Y and +Y -> -Z.
            glRotatef(-90.0, 1.0, 0.0, 0.0);
            glTranslatef(-cam_pos[0], -cam_pos[1], -(cam_pos[2] + bob_up));

            glEnable(GL_DEPTH_TEST);
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            if opts.sky_texture && let Some(sky) = self.sky.as_ref().filter(|_|
                opts.sky_always || self.surfaces.iter().any(|s| s.blend == SurfaceBlend::Sky)) {
                glDisable(GL_DEPTH_TEST);
                glDepthMask(0);
                glPushMatrix();
                glTranslatef(cam_pos[0], cam_pos[1], cam_pos[2]);
                draw_sky_preview(sky, time_sec, opts.sky_rend_type);
                glPopMatrix();
                if !self.sky_planets.is_empty() {
                    let yr = yaw_deg.to_radians();
                    let pr = pitch_deg.to_radians();
                    let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                    let cam_right = [yr.cos(), yr.sin(), 0.0];
                    let cam_up = [
                        cam_right[1] * forward[2] - cam_right[2] * forward[1],
                        cam_right[2] * forward[0] - cam_right[0] * forward[2],
                        cam_right[0] * forward[1] - cam_right[1] * forward[0],
                    ];
                    glEnable(GL_BLEND);
                    for planet in &self.sky_planets {
                        draw_poly_blend_instance(planet, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                    glDisable(GL_BLEND);
                }
                glEnable(GL_DEPTH_TEST);
                glDepthMask(1);
                // Sky polygons occlude geometry behind them while preserving
                // the camera-centered background already drawn in color.
                glColorMask(0, 0, 0, 0);
                glDisable(GL_TEXTURE_2D);
                for surf in &self.surfaces {
                    if surf.blend != SurfaceBlend::Sky { continue; }
                    glBegin(GL_TRIANGLES);
                    for &index in &surf.indices {
                        let p = surf.vertices[index as usize].position;
                        glVertex3f(p[0], p[1], p[2]);
                    }
                    glEnd();
                }
                glColorMask(1, 1, 1, 1);
            }

            // Pass 1: Opaque surfaces (base texture)
            for surf in &self.surfaces {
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
                apply_cull_mode(surf.cull_mode);
                let texture_id = surf.texture_at(time_sec);
                if matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0 {
                    glEnable(GL_ALPHA_TEST);
                    glAlphaFunc(GL_GEQUAL, 128.0 / 255.0);
                } else {
                    glDisable(GL_ALPHA_TEST);
                }
                if matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0 {
                    glEnable(GL_ALPHA_TEST);
                    glAlphaFunc(GL_GEQUAL, 128.0 / 255.0);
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
                draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                glPopMatrix();
            }
            glDisable(GL_CULL_FACE);
            glDisable(GL_ALPHA_TEST);

            // Pass 1a: Pre-decal additive environment layers on opaque/cutout surfaces
            // (e.g., Landa/wreck.ses Layer 1 T98/LASR02GB scrolling under Layer 2 Ship/shipbrd4).
            glEnable(GL_BLEND);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            for surf in &self.surfaces {
                if (surf.additive_env_layers.is_empty() && surf.extra_wall_layers.is_empty())
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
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
                if !surf.additive_env_layers.is_empty() {
                    self.draw_additive_env_layers(surf, cam_pos, time_sec);
                }
                if !surf.extra_wall_layers.is_empty() {
                    draw_extra_wall_layers(
                        surf,
                        cam_pos,
                        surf.rotator.and_then(|i| self.rotators.get(i)),
                        time_sec,
                        opts.wave_scale,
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
                        opts.two_part_fog,
                        opts.fog_quality_high,
                        time_sec,
                    );
                    glEnable(GL_TEXTURE_2D);
                }
                glPopMatrix();
            }
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // Pass 1b: Alpha-blended regular-UV decal overlays (e.g., Landa/wreck.ses Layer 2 Ship/shipbrd4)
            // drawn over opaque base + additive environment layers before lightmap modulation.
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            glEnable(GL_TEXTURE_2D);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            for surf in &self.surfaces {
                if surf.decal_texture_id == 0
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                    || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                {
                    continue;
                }
                glBindTexture(GL_TEXTURE_2D, surf.decal_texture_id);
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
                draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                glPopMatrix();
            }
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // Pass 2: Static lightmaps modulated over opaque surfaces
            glEnable(GL_BLEND);
            glBlendFunc(GL_DST_COLOR, GL_ZERO);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            glEnable(GL_TEXTURE_2D);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            for surf in &self.surfaces {
                if surf.is_portal_surface()
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                {
                    continue;
                }
                if !lightmaps || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) || surf.lightmap_id == 0 {
                    continue;
                }
                apply_cull_mode(surf.cull_mode);
                glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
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
                glBegin(GL_TRIANGLES);
                for &idx in lod_indices.as_ref() {
                    let v = &surf.vertices[idx as usize];
                    glTexCoord2f(v.lightmap_uv[0], v.lightmap_uv[1]);
                    glVertex3f(v.position[0], v.position[1], v.position[2]);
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

            // Camera-dependent environment layers are drawn after the base
            // lightmap. Equal depth keeps them on their opaque base surfaces.
            glEnable(GL_TEXTURE_2D);
            glEnable(GL_BLEND);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            for surf in &self.surfaces {
                if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                    continue;
                }
                let Some(overlay) = surf.overlay else { continue };
                let lift = surf.mover.and_then(|i| self.lifts.get(i));
                let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                let mut eye = cam_pos;
                if let Some(lift) = lift {
                    for i in 0..3 {
                        eye[i] -= lift.direction[i] * lift.offset;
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
                    glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
                }
                if let Some(rot) = rot {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                glBegin(GL_TRIANGLES);
                for triangle in surf.indices.chunks_exact(3) {
                    let vertices = [ &surf.vertices[triangle[0] as usize],
                        &surf.vertices[triangle[1] as usize], &surf.vertices[triangle[2] as usize] ];
                    let coords = vertices.map(|v| {
                        let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, opts.wave_scale);
                        let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                            pos, v.normal, eye, overlay.scale)?;
                        Some(if overlay.turbulence {
                            crate::renderer::formats::slv_geometry::lighting_n04_turbulence(
                                uv, pos, time_sec).unwrap_or(uv)
                        } else { uv })
                    });
                    if let [Some(a), Some(b), Some(c)] = coords {
                        for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                            let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, opts.wave_scale);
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
            // Detail microtextures (r_DetailScale, r_DetailDistance, r_DetailNums,
            // 2x modulate via GL_DST_COLOR, GL_SRC_COLOR; each layer scales distance by 0.25x and UV scale by 4.0x).
            if opts.detail_textures && opts.detail_nums > 0 && opts.detail_distance > 0.0 {
                glEnable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glBlendFunc(GL_DST_COLOR, GL_SRC_COLOR);
                glDepthFunc(GL_EQUAL);
                glDepthMask(0);
                #[cfg(not(target_os = "emscripten"))]
                {
                    let neutral = [0.5f32, 0.5, 0.5, 1.0];
                    glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_COMBINE);
                    glTexEnvi(GL_TEXTURE_ENV, GL_COMBINE_RGB, GL_INTERPOLATE);
                    glTexEnvfv(GL_TEXTURE_ENV, GL_TEXTURE_ENV_COLOR, neutral.as_ptr());
                    glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE0_RGB, GL_TEXTURE);
                    glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND0_RGB, GL_SRC_COLOR as i32);
                    glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE1_RGB, GL_CONSTANT);
                    glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND1_RGB, GL_SRC_COLOR as i32);
                    glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE2_RGB, GL_PRIMARY_COLOR);
                    glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND2_RGB, GL_SRC_ALPHA as i32);
                }
                glColor4f(1.0, 1.0, 1.0, 1.0);
                let mut layer_dist = opts.detail_distance;
                let mut layer_scale = opts.detail_scale;
                for _layer in 0..opts.detail_nums.min(8) {
                    let layer_dist_sq = layer_dist * layer_dist;
                    for surf in &self.surfaces {
                        if surf.detail_texture_id == 0
                            || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                            || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        {
                            continue;
                        }
                        let lift = surf.mover.and_then(|i| self.lifts.get(i));
                        let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                        let mut local_cam = cam_pos;
                        if let Some(lift) = lift {
                            for i in 0..3 { local_cam[i] -= lift.direction[i] * lift.offset; }
                        }
                        if let Some(rot) = rot {
                            local_cam = rot.local_point(local_cam, time_sec);
                        }
                        let mut any_visible = false;
                        for &idx in &surf.indices {
                            let p = surf.vertices[idx as usize].position;
                            let dx = p[0] - local_cam[0];
                            let dy = p[1] - local_cam[1];
                            let dz = p[2] - local_cam[2];
                            if dx * dx + dy * dy + dz * dz < layer_dist_sq {
                                any_visible = true;
                                break;
                            }
                        }
                        if !any_visible {
                            continue;
                        }
                        glBindTexture(GL_TEXTURE_2D, surf.detail_texture_id);
                        glPushMatrix();
                        if let Some(lift) = lift {
                            glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
                        }
                        if let Some(rot) = rot {
                            glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                            glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                        }
                        let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                        glBegin(GL_TRIANGLES);
                        for tri in lod_indices.chunks_exact(3) {
                            let verts = [
                                &surf.vertices[tri[0] as usize],
                                &surf.vertices[tri[1] as usize],
                                &surf.vertices[tri[2] as usize],
                            ];
                            let fades = verts.map(|v| {
                                let p = v.position;
                                let dx = p[0] - local_cam[0];
                                let dy = p[1] - local_cam[1];
                                let dz = p[2] - local_cam[2];
                                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                                (1.0 - dist / layer_dist).clamp(0.0, 1.0)
                            });
                            if fades[0] <= 0.0 && fades[1] <= 0.0 && fades[2] <= 0.0 {
                                continue;
                            }
                            for (v, fade) in verts.into_iter().zip(fades) {
                                let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, opts.wave_scale);
                                glColor4f(1.0, 1.0, 1.0, fade);
                                glTexCoord2f(v.texture_uv[0] * layer_scale, v.texture_uv[1] * layer_scale);
                                glVertex3f(pos[0], pos[1], pos[2]);
                            }
                        }
                        glEnd();
                        glPopMatrix();
                    }
                    layer_dist *= 0.25;
                    layer_scale *= 4.0;
                }
                #[cfg(not(target_os = "emscripten"))]
                {
                    glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
                }
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
                glColor4f(1.0, 1.0, 1.0, 1.0);
            }

            // Moving models and exact original fog coordinates remain separate.
            glDisable(GL_TEXTURE_2D);
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            // BSP SFog volume overlay pass (FogN52, FogN02, FogLavaGreen01, etc.).
            if opts.show_fog {
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glDepthFunc(GL_EQUAL);
                glDepthMask(0);
                for surf in &self.surfaces {
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                        continue;
                    }
                    let Some(fog) = surf.fog else { continue };
                    if surf.mover.is_some() || surf.rotator.is_some()
                        || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) { continue; }
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    draw_surface_fog_pass(
                        surf,
                        fog,
                        &lod_indices,
                        cam_pos,
                        opts.two_part_fog,
                        opts.fog_quality_high,
                        time_sec,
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
                    let dl = match proj.weapon_idx {
                        3 => Some((proj.pos, 300.0, [1.0, 0.498, 0.0])),
                        5 => Some((proj.pos, 200.0, [1.0, 0.75, 0.0])),
                        6 => Some((proj.pos, 160.0, [0.3, 0.9, 1.0])),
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
                    let yaw_r = yaw_deg.to_radians();
                    let pitch_r = pitch_deg.to_radians();
                    let fwd = [-yaw_r.sin() * pitch_r.cos(), yaw_r.cos() * pitch_r.cos(), pitch_r.sin()];
                    let right = [yaw_r.cos(), yaw_r.sin(), 0.0];
                    let up = [yaw_r.sin() * pitch_r.sin(), -yaw_r.cos() * pitch_r.sin(), pitch_r.cos()];
                    let hand_sign = match weapon_hand { 1 => -1.0, 2 => 0.0, _ => 1.0 };
                    let mpos = [
                        cam_pos[0] + fwd[0] * 16.0 + right[0] * (6.0 * hand_sign) + up[0] * -4.0,
                        cam_pos[1] + fwd[1] * 16.0 + right[1] * (6.0 * hand_sign) + up[1] * -4.0,
                        cam_pos[2] + fwd[2] * 16.0 + right[2] * (6.0 * hand_sign) + up[2] * -4.0,
                    ];
                    let pulse = ((time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
                    list.push((mpos, pulse, muzzle_col));
                }
                for bot in &self.bots {
                    if bot.health > 0 && bot.fire_animation_remaining > 0.0 && (0.132 - bot.fire_animation_remaining) <= 0.02 {
                        let muzzle_col = muzzle_flash_color(bot.active_weapon);
                        let pulse = ((time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
                        list.push(([bot.feet[0], bot.feet[1], bot.feet[2] + 36.0], pulse, muzzle_col));
                    }
                }
                if (opts.player_powerup_bits & (0x40 | 0x80 | 0x100)) != 0 {
                    // `ClientEmitPlayerFlagTrailEffects` (0x1000efe0): priority 0x40 Fatality > 0x80 Boomer > 0x100 Protector.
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
                for bot in &self.bots {
                    if bot.health > 0 && bot.fire_animation_remaining > 0.112 {
                        let muzzle_col = muzzle_flash_color(bot.active_weapon);
                        let (sy, cy) = bot.yaw.to_radians().sin_cos();
                        let fwd = [cy, sy, 0.0];
                        let right = [sy, -cy, 0.0];
                        let mpos = [
                            bot.feet[0] + fwd[0] * 20.0 + right[0] * 6.0,
                            bot.feet[1] + fwd[1] * 20.0 + right[1] * 6.0,
                            bot.feet[2] + PLAYER_EYE_HEIGHT - 8.0,
                        ];
                        let pulse = ((time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
                        list.push((mpos, pulse, muzzle_col));
                    }
                }
                list
            } else {
                Vec::new()
            };
            let draw_loaded_flag = |model: &LoadedFlagModel, origin: [f32; 3], yaw: f32| {
                let (amb, dir_col, _) = self.sample_light_grid_and_dlights_scaled(origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                let shade = [
                    (amb[0] + dir_col[0] * 0.5).clamp(0.15, 1.0),
                    (amb[1] + dir_col[1] * 0.5).clamp(0.15, 1.0),
                    (amb[2] + dir_col[2] * 0.5).clamp(0.15, 1.0),
                ];
                glPushMatrix();
                glTranslatef(origin[0], origin[1], origin[2]);
                glRotatef(yaw, 0.0, 0.0, 1.0);
                // Layer 0 (`EQU.ses`): Map = $whiteimage, RGBGen 'Fixed', AlphaGen 'Fixed' = 1
                glDisable(GL_TEXTURE_2D);
                glColor4f(model.color[0] * shade[0], model.color[1] * shade[1], model.color[2] * shade[2], model.color[3]);
                glBegin(GL_TRIANGLES);
                for (verts, _) in &model.mesh.faces {
                    for k in 0..3 {
                        let v = model.mesh.vertices[verts[k] as usize];
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                // Layer 1 (`EQU.ses`): Map = env/chrome, TexGen = SphereMapEnvironment, Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA', AlphaGen 'Fixed' (0.2)
                #[cfg(not(target_os = "emscripten"))]
                if model.chrome_texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.chrome_texture_id);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_GEN_S);
                    glEnable(GL_TEXTURE_GEN_T);
                    glTexGeni(GL_S, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                    glTexGeni(GL_T, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                    glColor4f(1.0, 1.0, 1.0, model.chrome_alpha);
                    glBegin(GL_TRIANGLES);
                    for (verts, _) in &model.mesh.faces {
                        let p0 = model.mesh.vertices[verts[0] as usize];
                        let p1 = model.mesh.vertices[verts[1] as usize];
                        let p2 = model.mesh.vertices[verts[2] as usize];
                        let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                        let w = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        if len > 1e-8 {
                            glNormal3f(n[0] / len, n[1] / len, n[2] / len);
                        }
                        for k in 0..3 {
                            let v = model.mesh.vertices[verts[k] as usize];
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    glDisable(GL_TEXTURE_GEN_S);
                    glDisable(GL_TEXTURE_GEN_T);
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
                    let (amb, dir_col, _) = self.sample_light_grid_and_dlights_scaled(origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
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
                        glColor4f(0.85 * shade[0], 0.7 * shade[1], 0.4 * shade[2], 1.0);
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
            if opts.trees {
            for tree in &self.trees {
                glPushMatrix();
                if let Some(lift) = tree.attached_lift.and_then(|i| self.lifts.get(i)) {
                    glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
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
                // Approximate rotation; original timing remains unknown.
                let spin = pickup_visual_yaw(p.kind, p.yaw, time_sec);
                let (amb, dir_col, ldir) = if opts.model_lighting && model.lighting_diffuse {
                    self.sample_light_grid_and_dlights_scaled(p.origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale)
                } else {
                    ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                };
                let (sy, cy) = spin.to_radians().sin_cos();
                let local_ldir = [
                    ldir[0] * cy + ldir[1] * sy,
                    -ldir[0] * sy + ldir[1] * cy,
                    ldir[2],
                ];
                glPushMatrix();
                glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                glRotatef(spin, 0.0, 0.0, 1.0);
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
            if let Some((pfeet, pyaw, pvel, pweapon)) = opts.third_person_player
                && !opts.third_person_player_death.is_some_and(|(_, _, gibbed)| gibbed)
                && let Some(model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next())
            {
                let slots = if let Some((death_age, death_variant, _)) = opts.third_person_player_death {
                    bot_death_slot(&model.actions, death_age, death_variant).map(|s| vec![s])
                } else {
                    bot_animation_slots(&model.actions, pvel, time_sec, None, pweapon, 0.0)
                };
                let pose = slots.and_then(|slots| pose_bot_model(model, &slots, &[]));
                let weapon_matrix = pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
                let model = &model.model;
                let vertices = pose.as_ref().map(|(v, _)| v.as_slice()).unwrap_or(&model.mesh.vertices);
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
                let light = [
                    (amb[0] + dir_col[0] * (0.5 + 0.5 * dir_vec[2].abs())).clamp(0.15, 1.0),
                    (amb[1] + dir_col[1] * (0.5 + 0.5 * dir_vec[2].abs())).clamp(0.15, 1.0),
                    (amb[2] + dir_col[2] * (0.5 + 0.5 * dir_vec[2].abs())).clamp(0.15, 1.0),
                ];
                glPushMatrix();
                glTranslatef(pfeet[0], pfeet[1], pfeet[2]);
                glRotatef(pyaw + 90.0, 0.0, 0.0, 1.0);
                if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    glColor4f(light[0], light[1], light[2], 1.0);
                } else {
                    glDisable(GL_TEXTURE_2D);
                    glColor4f(0.55 * light[0], 0.58 * light[1], 0.62 * light[2], 1.0);
                }
                draw_smd_triangles(vertices, &model.mesh);
                if let Some(matrix) = weapon_matrix {
                    self.draw_held_weapon(pweapon, matrix, false);
                }
                glPopMatrix();
            }
            // Draw player corpses stored in the 4-slot bodyque ring buffer.
            if let Some(model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next()) {
                for corpse in &self.player_corpses {
                    if time_sec >= corpse.despawn_time {
                        continue;
                    }
                    let age = (time_sec - corpse.death_time).max(0.0);
                    let Some(slot) = bot_death_slot(&model.actions, age, corpse.death_variant.into()) else {
                        continue;
                    };
                    let Some((vertices, _)) = pose_bot_model(model, &[slot], &[]) else {
                        continue;
                    };
                    let m = &model.model;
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
                        let dot = if opts.hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                        glColor4f(
                            ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                            ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                            ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                            1.0,
                        );
                        for k in 0..3 {
                            let uv = m.mesh.texcoords[uvs[k] as usize];
                            let v = vertices[verts[k] as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    glPopMatrix();
                }
            }
            // Approximate locomotion; fall back to the static pose when the
            // animation or skeleton is missing or unsupported.
            for (bot, model) in self.bots.iter().zip(&self.bot_models) {
                let Some(model) = model else { continue };
                let fire_age = (bot.fire_animation_remaining > 0.0)
                    .then_some(0.132 - bot.fire_animation_remaining);
                let slots = if bot.health <= 0 {
                    bot_death_slot(&model.actions, (BOT_RESPAWN_DELAY - bot.respawn_timer).max(0.0), bot.death_variant)
                        .map(|slot| vec![slot])
                } else {
                    bot_animation_slots(&model.actions, bot.velocity, time_sec, fire_age, bot.active_weapon, bot.pain_animation_remaining)
                };
                // Avoid showing an upright static corpse when no death action exists or when gibbed.
                if bot.health <= 0 && (bot.gibbed || slots.is_none()) { continue; }
                let pose = slots
                    .and_then(|slots| {
                        let skeleton = model.model.mesh.skeleton.as_ref()?;
                        let waist_override = bot.health > 0
                            && (bot.fire_animation_remaining > 0.0
                                || (bot.crouching && bot.velocity[0].hypot(bot.velocity[1]) >= 10.0));
                        let rotations: Vec<(usize, [f32; 3])> = if waist_override {
                            skeleton.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist"))
                                .map(|waist_idx| vec![(waist_idx, [32.76, 0.0, 0.0])])
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        };
                        pose_bot_model(model, &slots, &rotations)
                    });
                if bot.health <= 0 && pose.is_none() { continue; }
                let weapon_matrix = if bot.health > 0 {
                    pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)))
                } else { None };
                let model = &model.model;
                let vertices = pose.as_ref().map(|(vertices, _)| vertices.as_slice()).unwrap_or(&model.mesh.vertices);
                let (amb, dir_col, ldir) = if opts.model_lighting {
                    self.sample_light_grid_and_dlights_scaled(
                        [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_EYE_HEIGHT * 0.5],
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
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &model.mesh.faces {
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
                    let mut dot = if opts.hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                    if opts.bump_mapping {
                        dot = (dot * 1.12 - 0.04).max(0.0);
                    }
                    glColor4f(
                        ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                        ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                        ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                        1.0,
                    );
                    for k in 0..3 {
                        let v = vertices[verts[k] as usize];
                        let uv = model.mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                if opts.enhanced_shadows
                    && bot.health > 0
                    && (opts.no_vis || self.clusters_visible_with_portals(pvs_cam_pos, bot.feet, opts.portals))
                {
                    let edges = collect_stencil_silhouette_edges(vertices, &model.mesh.faces, local_ldir);
                    if !edges.is_empty() {
                        stencil_shadow_volumes.push((bot.feet, bot.yaw, local_ldir, edges));
                    }
                }
                if let Some(matrix) = weapon_matrix {
                    self.draw_held_weapon(bot.active_weapon, matrix, bot.fire_animation_remaining > 0.0);
                }
                glPopMatrix();
                if bot.health > 0
                    && (opts.team_game || ctf.is_some())
                    && bot.roster.option(b"t") == Some(b"1")
                    && let Some((spec, frames)) = &self.impact_anims.friend_sprite
                {
                    // ClientEmitEntitySpriteEffect (0x1000f440): origin.z + 70.0 (render_origin is feet), radius 10.0.
                    let inst = PolyBlendInstance {
                        origin: [bot.feet[0], bot.feet[1], bot.feet[2] + 70.0],
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: 0.0,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                        fade_alpha: std::cell::Cell::new(1.0),
                    };
                    let (yr, pr) = (yaw_deg.to_radians(), pitch_deg.to_radians());
                    let cam_right = [yr.cos(), yr.sin(), 0.0];
                    let cam_up = [yr.sin() * pr.sin(), -yr.cos() * pr.sin(), pr.cos()];
                    glEnable(GL_BLEND);
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    glDisable(GL_BLEND);
                }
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
                                for i in 0..3 { local_lpos[i] -= lift.direction[i] * lift.offset; }
                            }
                            if let Some(rot) = rot {
                                local_lpos = rot.local_point(local_lpos, time_sec);
                            }
                            glPushMatrix();
                            if let Some(lift) = lift {
                                glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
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
                                    glColor4f(lcol[0] * a, lcol[1] * a, lcol[2] * a, 1.0);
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
                let yr = yaw_deg.to_radians();
                let pr = pitch_deg.to_radians();
                let fwd = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                let right = [yr.cos(), yr.sin(), 0.0];
                let up = [
                    right[1] * fwd[2] - right[2] * fwd[1],
                    right[2] * fwd[0] - right[0] * fwd[2],
                    right[0] * fwd[1] - right[1] * fwd[0],
                ];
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
                if matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout | SurfaceBlend::Sky) {
                    continue;
                }
                let depth = surface_eye_depth(surf.center,
                    surf.rotator.and_then(|i| self.rotators.get(i)),
                    surf.mover.and_then(|i| self.lifts.get(i)), time_sec, &view);
                translucent.push((depth, surf));
            }
            sort_back_to_front(&mut translucent);
            glEnable(GL_BLEND);
            glDepthMask(0);
            for (_, surf) in translucent {
                let alpha = match surf.blend {
                    SurfaceBlend::Opaque | SurfaceBlend::Cutout | SurfaceBlend::Sky => continue,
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
                let texture_id = surf.texture_at(time_sec);
                if matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0 {
                    glEnable(GL_ALPHA_TEST);
                    glAlphaFunc(GL_GEQUAL, 128.0 / 255.0);
                } else {
                    glDisable(GL_ALPHA_TEST);
                }
                if texture_id != 0 && !opts.no_bind_textures {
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
                            for i in 0..3 { eye[i] -= lift.direction[i] * lift.offset; }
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
                        let brightness = tesla_brightness(layer, time_sec);
                        glColor4f(brightness, brightness, brightness, 1.0);
                        glBegin(GL_TRIANGLES);
                        for &idx in &surf.indices {
                            let v = &surf.vertices[idx as usize];
                            let uv = tesla_uv(v.texture_uv, v.position, layer, time_sec);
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
                    glBegin(GL_TRIANGLES);
                    for &idx in &surf.indices {
                        let v = &surf.vertices[idx as usize];
                        let alpha = vert_decay_alpha(decay, surf.decay_max_z, v.position[2]).unwrap_or(0);
                        let uv = apply_texcoord_mods(v.texture_uv, v.position, time_sec, &surf.tc_mods);
                        glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], f32::from(alpha) / 255.0);
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v.position[0], v.position[1], v.position[2]);
                    }
                    glEnd();
                } else if !surf.additive_env_layers.is_empty() {
                    self.draw_additive_env_layers(surf, cam_pos, time_sec);
                } else {
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                }
                if !surf.extra_wall_layers.is_empty() {
                    draw_extra_wall_layers(
                        surf,
                        cam_pos,
                        surf.rotator.and_then(|i| self.rotators.get(i)),
                        time_sec,
                        opts.wave_scale,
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
                        opts.two_part_fog,
                        opts.fog_quality_high,
                        time_sec,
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
                let style_on = !opts.light_styles || flare.light_style.is_none_or(|style_idx| {
                    self.light_styles
                        .iter()
                        .find(|s| s.style_index == style_idx)
                        .is_none_or(|s| s.on)
                });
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
                    for i in 0..3 { center[i] += lift.direction[i] * lift.offset; }
                }
                for i in 0..3 { center[i] += normal[i] * flare.offset; }
                let to_camera = std::array::from_fn::<_, 3, _>(|i| cam_pos[i] - center[i]);
                let distance = to_camera.iter().map(|v| v * v).sum::<f32>().sqrt();
                if distance <= 1.0 || !distance.is_finite() { continue; }

                let break_fade = flare_fade_factor(flare.fade_start_time, flare.fade_end_time, time_sec);
                let mut visible = style_on && break_fade > 0.001;
                let mut normal_scale = 1.0f32;
                if visible && !flare.emit_point {
                    let dot = (to_camera[0] * normal[0] + to_camera[1] * normal[1] + to_camera[2] * normal[2]) / distance;
                    if dot <= 0.0 {
                        visible = false;
                    } else {
                        normal_scale = dot;
                    }
                }
                if visible {
                    visible = is_point_depth_visible(center, &view, &proj, &viewport);
                }
                let next_alpha = step_fade_alpha(&flare.fade_alpha, visible, fade_step);
                if next_alpha <= 0.001 { continue; }

                for i in 0..3 { center[i] += to_camera[i] / distance; }
                glBindTexture(GL_TEXTURE_2D, flare.texture_id);
                let r = (flare.color[0] * normal_scale).clamp(0.0, 1.0) * next_alpha * break_fade;
                let g = (flare.color[1] * normal_scale).clamp(0.0, 1.0) * next_alpha * break_fade;
                let b = (flare.color[2] * normal_scale).clamp(0.0, 1.0) * next_alpha * break_fade;
                glColor4f(r, g, b, 1.0);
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
                    let y = (v * 2.0 - 1.0) * half_size;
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
                let yr = yaw_deg.to_radians();
                let pr = pitch_deg.to_radians();
                let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                let cam_right = [yr.cos(), yr.sin(), 0.0];
                let cam_up = [
                    cam_right[1] * forward[2] - cam_right[2] * forward[1],
                    cam_right[2] * forward[0] - cam_right[0] * forward[2],
                    cam_right[0] * forward[1] - cam_right[1] * forward[0],
                ];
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
                                origin[k] += lift.direction[k] * lift.offset;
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
                        let visible = is_point_depth_visible(live_origin, &view, &proj, &viewport);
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
                let yr = yaw_deg.to_radians();
                let pr = pitch_deg.to_radians();
                let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                let cam_right = [yr.cos(), yr.sin(), 0.0];
                let cam_up = [
                    cam_right[1] * forward[2] - cam_right[2] * forward[1],
                    cam_right[2] * forward[0] - cam_right[0] * forward[2],
                    cam_right[0] * forward[1] - cam_right[1] * forward[0],
                ];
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

            // Persistent spark & smoke client_effect ("SparkN01", "SmokeN01", "SmokeN11", etc.)
            if opts.particles {
                let mut sprays = self.particle_sprays.borrow_mut();
                sprays.retain(|s| !s.finished());
                if !sprays.is_empty() {
                    for spray in sprays.iter_mut() {
                        if !spray.enabled {
                            continue;
                        }
                        if spray.attached_lift.is_some() || spray.attached_rotator.is_some() {
                            let mut origin = spray.base_origin;
                            if let Some(lift) = spray.attached_lift.and_then(|i| self.lifts.get(i)) {
                                for k in 0..3 {
                                    origin[k] += lift.direction[k] * lift.offset;
                                }
                            }
                            if let Some(rot) = spray.attached_rotator.and_then(|i| self.rotators.get(i)) {
                                origin = rot.transform_point(origin, time_sec);
                            }
                            spray.emitter_origin = origin;
                        }
                        spray.step(flare_dt);
                    }
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    for spray in sprays.iter() {
                        if !spray.enabled || spray.particles.is_empty() { continue; }
                        glBlendFunc(spray.config.blend_src, spray.config.blend_dst);
                        let render_stage = |is_spark: bool,
                                            mode: ParticleSprayMode,
                                            smooth: bool,
                                            size: f32,
                                            segm_offs: f32,
                                            segms_max: usize| {
                            if !spray.particles.iter().any(|p| p.is_spark == is_spark) {
                                return;
                            }
                            if matches!(
                                mode,
                                ParticleSprayMode::PolySegs
                                    | ParticleSprayMode::Polygons
                                    | ParticleSprayMode::Beam
                            ) {
                                if spray.texture_id != 0 {
                                    glEnable(GL_TEXTURE_2D);
                                    glBindTexture(GL_TEXTURE_2D, spray.texture_id);
                                } else {
                                    glDisable(GL_TEXTURE_2D);
                                }
                                glBegin(GL_QUADS);
                                for p in spray.particles.iter().filter(|p| p.is_spark == is_spark) {
                                    glColor4f(
                                        p.color[0].clamp(0.0, 1.0),
                                        p.color[1].clamp(0.0, 1.0),
                                        p.color[2].clamp(0.0, 1.0),
                                        p.color[3].clamp(0.0, 1.0),
                                    );
                                    let half_size = p.size * 0.5;
                                    let curr = [
                                        spray.emitter_origin[0] + p.position[0],
                                        spray.emitter_origin[1] + p.position[1],
                                        spray.emitter_origin[2] + p.position[2],
                                    ];
                                    let prev = [
                                        spray.emitter_origin[0] + p.prev_position[0],
                                        spray.emitter_origin[1] + p.prev_position[1],
                                        spray.emitter_origin[2] + p.prev_position[2],
                                    ];
                                    let delta = [curr[0] - prev[0], curr[1] - prev[1], curr[2] - prev[2]];
                                    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                                    let seg_step_len = segm_offs * p.size;
                                    let (mut seg_pos, step, num_segs) = if mode != ParticleSprayMode::Polygons
                                        && seg_step_len > 1e-4
                                        && dist > seg_step_len
                                    {
                                        let ratio = dist / seg_step_len;
                                        let n = (ratio as usize).clamp(1, segms_max.max(1));
                                        let inv = 1.0 / ratio;
                                        (prev, [delta[0] * inv, delta[1] * inv, delta[2] * inv], n)
                                    } else {
                                        (curr, [0.0; 3], 1)
                                    };
                                    for _ in 0..num_segs {
                                        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                                            let x = (u * 2.0 - 1.0) * half_size;
                                            let y = (v * 2.0 - 1.0) * half_size;
                                            glTexCoord2f(u, v);
                                            glVertex3f(
                                                seg_pos[0] + right[0] * x + up[0] * y,
                                                seg_pos[1] + right[1] * x + up[1] * y,
                                                seg_pos[2] + right[2] * x + up[2] * y,
                                            );
                                        }
                                        seg_pos[0] += step[0];
                                        seg_pos[1] += step[1];
                                        seg_pos[2] += step[2];
                                    }
                                }
                                glEnd();
                                return;
                            }
                            glDisable(GL_TEXTURE_2D);
                            let is_lines = mode == ParticleSprayMode::Lines;
                            if is_lines {
                                if smooth { glEnable(GL_LINE_SMOOTH); }
                                glLineWidth(size.max(1.0));
                                glBegin(GL_LINES);
                            } else {
                                if smooth { glEnable(GL_POINT_SMOOTH); }
                                glPointSize(size.max(1.0));
                                glBegin(GL_POINTS);
                            }
                            for p in spray.particles.iter().filter(|p| p.is_spark == is_spark) {
                                if is_lines {
                                    glColor4f(p.prev_color[0], p.prev_color[1], p.prev_color[2], p.prev_color[3]);
                                    glVertex3f(
                                        spray.emitter_origin[0] + p.prev_position[0],
                                        spray.emitter_origin[1] + p.prev_position[1],
                                        spray.emitter_origin[2] + p.prev_position[2],
                                    );
                                }
                                glColor4f(p.color[0], p.color[1], p.color[2], p.color[3]);
                                glVertex3f(
                                    spray.emitter_origin[0] + p.position[0],
                                    spray.emitter_origin[1] + p.position[1],
                                    spray.emitter_origin[2] + p.position[2],
                                );
                            }
                            glEnd();
                            if is_lines {
                                glLineWidth(1.0);
                                if smooth { glDisable(GL_LINE_SMOOTH); }
                            } else {
                                glPointSize(1.0);
                                if smooth { glDisable(GL_POINT_SMOOTH); }
                            }
                        };
                        if matches!(
                            spray.config.mode,
                            ParticleSprayMode::Points | ParticleSprayMode::Lines
                        ) {
                            render_stage(
                                false,
                                spray.config.mode,
                                spray.config.smooth,
                                spray.config.size,
                                spray.config.segm_offs,
                                spray.config.segms_max,
                            );
                            render_stage(
                                true,
                                spray.config.mode,
                                spray.config.smooth,
                                spray.config.size,
                                spray.config.segm_offs,
                                spray.config.segms_max,
                            );
                        } else {
                            render_stage(
                                false,
                                spray.config.mode,
                                spray.config.smooth,
                                spray.config.size,
                                spray.config.segm_offs,
                                spray.config.segms_max,
                            );
                            if let Some(ref collide) = spray.config.collide_plane {
                                render_stage(
                                    true,
                                    collide.sparks.mode,
                                    collide.sparks.smooth,
                                    collide.sparks.size,
                                    collide.sparks.segm_offs,
                                    collide.sparks.segms_max,
                                );
                            }
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // Breakable debris fragments (GrenadeDebris.smd, ClientSpawnType6ModelFragment 0x100176b0).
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
                        let vel_sq = frags[i].vel[0] * frags[i].vel[0]
                            + frags[i].vel[1] * frags[i].vel[1]
                            + frags[i].vel[2] * frags[i].vel[2];
                        if vel_sq > 0.0 {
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
                                                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                                self.break_seed.set(seed);
                                                let rad = 16.0 + (((seed >> 16) & 0x1f) as f32);
                                                let kind = if matches!(frags[i].kind, DebrisKind::RobotGib(_)) {
                                                    SurfaceMarkKind::Oil
                                                } else {
                                                    SurfaceMarkKind::Blood
                                                };
                                                self.project_surface_mark(hit_pos, normal, rad, kind, [1.0; 4]);
                                            }
                                        }
                                    }
                                    let bounce = if frags[i].kind == DebrisKind::Cartridge { 0.45 } else { 0.3 };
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
                            let emit_gib_trail = opts.show_blood
                                && matches!(frags[i].kind, DebrisKind::Gib(_) | DebrisKind::RobotGib(_))
                                && frags[i].vel != [0.0; 3];
                            if emit_gib_trail {
                                frags[i].trail_accum += step_dt;
                                if frags[i].trail_accum >= 0.15 {
                                    frags[i].trail_accum -= 0.15;
                                    let is_robot = matches!(frags[i].kind, DebrisKind::RobotGib(_));
                                    let idx = usize::from(is_robot);
                                    let trail_opt = self.impact_anims.blood_trail.get(idx)
                                        .or_else(|| self.impact_anims.blood_trail.first());
                                    if let Some((spec, frames)) = trail_opt {
                                        let mut effects = self.world_effects.borrow_mut();
                                        if effects.len() >= 256 {
                                            effects.remove(0);
                                        }
                                        effects.push(MovingWorldEffect {
                                            inst: PolyBlendInstance {
                                                origin: frags[i].pos,
                                                end_origin: None,
                                                spec: spec.clone(),
                                                frames: frames.clone(),
                                                start_time: time_sec,
                                                is_sky: false,
                                                sky_sun_dir: false,
                                                attached_lift: None,
                                                attached_rotator: None,
                                                targetname: None,
                                                enabled: true,
                                                fade_alpha: std::cell::Cell::new(1.0),
                                            },
                                            vel: Some([0.0, 0.0, -25.0]),
                                        });
                                    }
                                }
                            } else if emit_cartridge || emit_debris {
                                frags[i].trail_accum += step_dt;
                                if frags[i].trail_accum >= 0.06 {
                                    frags[i].trail_accum -= 0.06;
                                    let mut seed = self.break_seed.get();
                                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                    self.break_seed.set(seed);
                                    let angle_deg = (((seed >> 16) & 0x7fff) as f32 / 32767.0 - 0.5) * 720.0;
                                    let (radius, life) = if emit_cartridge { (5.0, 0.5) } else { (30.0, 0.4) };
                                    self.smoke_puffs.borrow_mut().push(SmokeTrailPuff {
                                        pos: frags[i].pos,
                                        radius,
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
                            DebrisKind::Debris => self.debris_model.as_ref(),
                            DebrisKind::Cartridge => self.cartridge_model.as_ref(),
                            DebrisKind::Gib(idx) => self.gib_models.get(idx),
                            DebrisKind::RobotGib(idx) => self.robot_gib_models.get(idx).or_else(|| self.gib_models.get(idx)),
                        };
                        if let Some(model) = frag_model {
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
                }
            }

            // Debris smoke trail puffs (smtrail1_sp) + underwater bubbles (waterBubble0.ses 0x27)
            if opts.particles {
                let mut puffs = self.smoke_puffs.borrow_mut();
                puffs.retain(|p| time_sec >= p.start_time && time_sec < p.end_time);
                if !puffs.is_empty() {
                    let step_dt = flare_dt.min(0.05);
                    let expand = 4.0 * (step_dt * 60.0);
                    for p in puffs.iter_mut() {
                        if p.is_bubble {
                            p.pos[2] += 6.0 * step_dt;
                        } else {
                            p.radius += expand;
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
                            let half = p.radius * 0.5;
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

            // Projected surface marks (ClientRenderAndExpireMarks 0x1000b200) +
            // ShadowMark (0x40, ClientProjectObjectShadowMark 0x1000f5d0) +
            // WakeMark (0x3f, ClientEmitPlayerMuzzleOrWaterEffect 0x1000f840)
            {
                let mut marks = self.surface_marks.borrow_mut();
                marks.retain(|m| time_sec <= m.spawn_time + m.lifetime);
                let has_shadow = self.impact_anims.mark_shadow != 0;
                let has_wake = self.impact_anims.mark_wake != 0;
                if (opts.bullet_marks && !marks.is_empty()) || has_shadow || has_wake {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_2D);
                    if opts.bullet_marks {
                        glEnable(GL_POLYGON_OFFSET_FILL);
                        glPolygonOffset(-1.0, -1.0);
                        let mut last_tex = 0u32;
                        let mut last_alpha_blend = true;
                        for mark in marks.iter() {
                        if mark.tex_id == 0 || (!opts.no_vis && !self.clusters_visible_with_portals(pvs_cam_pos, mark.origin, opts.portals)) {
                            continue;
                        }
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
                        for poly in &mark.polygons {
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
                        if !last_alpha_blend {
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        }
                        glDisable(GL_POLYGON_OFFSET_FILL);
                    }
                    {
                        let mut waves = self.hb_waves.borrow_mut();
                        waves.retain(|w| time_sec < w.start_time + w.duration);
                        if !waves.is_empty() {
                            // ClientSpawnSpriteEffectAndSound (0x10017e20) sets nSprite_kind = 2,
                            // so ClientUpdateAndQueueSpriteEffects (0x10014010) projects HBExpWave
                            // via ClientProjectSurfaceMark rather than drawing an unclipped quad.
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                            glEnable(GL_POLYGON_OFFSET_FILL);
                            glPolygonOffset(-1.0, -1.0);
                            let mut last_tex = 0u32;
                            for w in waves.iter() {
                                let age = (time_sec - w.start_time).max(0.0);
                                let frac = (age / w.duration).clamp(0.0, 1.0);
                                let r = w.start_radius + age * w.grow_per_sec;
                                let alpha = w.color[3] * (1.0 - frac);
                                if alpha <= 0.004 || w.tex_id == 0 {
                                    continue;
                                }
                                let polys = self.clip_surface_mark_polys(w.origin, w.normal, r, w.rot_angle);
                                if polys.is_empty() {
                                    continue;
                                }
                                if w.tex_id != last_tex {
                                    glBindTexture(GL_TEXTURE_2D, w.tex_id);
                                    last_tex = w.tex_id;
                                }
                                glColor4f(w.color[0], w.color[1], w.color[2], alpha);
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
                    }
                    if has_shadow && opts.show_shadows {
                        // Effectors/MARK.ses: ShadowMark uses Blend 'ZERO ONE_MINUS_SRC_COLOR'.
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
                            let start = [cam_pos[0], cam_pos[1], cam_pos[2]];
                            let end = [cam_pos[0], cam_pos[1], cam_pos[2] - 183.0];
                            if let Ok(hit) = self.trace_world_box(start, end, [-15.0, -15.0, 0.0], [15.0, 15.0, 2.0])
                                && hit.fraction < 1.0
                            {
                                let z = start[2] + (end[2] - start[2]) * hit.fraction + 1.0;
                                let f = (1.0 - hit.fraction).clamp(0.0, 1.0);
                                let yaw = opts.third_person_player.map_or(0.0, |(_, y, _, _)| y);
                                draw_shadow(cam_pos[0], cam_pos[1], z, f, yaw);
                            }
                        }
                        for bot in &self.bots {
                            if bot.health <= 0
                                || (!opts.no_vis && !self.clusters_visible_with_portals(pvs_cam_pos, bot.feet, opts.portals))
                            {
                                continue;
                            }
                            let start = [bot.feet[0], bot.feet[1], bot.feet[2] + 2.0];
                            let end = [bot.feet[0], bot.feet[1], bot.feet[2] - 128.0];
                            if let Ok(hit) = self.trace_world_box(start, end, [-15.0, -15.0, 0.0], [15.0, 15.0, 2.0])
                                && hit.fraction < 1.0
                            {
                                let z = start[2] + (end[2] - start[2]) * hit.fraction + 1.0;
                                let f = (1.0 - hit.fraction).clamp(0.0, 1.0);
                                draw_shadow(bot.feet[0], bot.feet[1], z, f, bot.yaw);
                            }
                        }
                    }
                    if has_wake && opts.water_splashes {
                        // Effectors/MARK.ses: WakeMark uses blend 'ONE ONE'.
                        glBlendFunc(GL_ONE, GL_ONE);
                        glBindTexture(GL_TEXTURE_2D, self.impact_anims.mark_wake);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        let player_feet = [cam_pos[0], cam_pos[1], cam_pos[2] - 50.0];
                        let actor_positions = std::iter::once(player_feet)
                            .chain(self.bots.iter().filter(|b| b.health > 0).map(|b| b.feet));
                        for feet in actor_positions {
                            if (self.point_contents([feet[0], feet[1], feet[2] + 4.0]) & 0x38) != 0
                                && (self.point_contents([feet[0], feet[1], feet[2] + 55.0]) & 0x38) == 0
                                && let Ok(hit) = self.collision.trace_world_brushes(
                                    [feet[0], feet[1], feet[2] + 55.0],
                                    [feet[0], feet[1], feet[2] + 4.0],
                                    [0.0; 3],
                                    [0.0; 3],
                                    self.first_node,
                                    0x38,
                                )
                                && hit.fraction < 1.0
                            {
                                let z = (feet[2] + 55.0) - 51.0 * hit.fraction + 0.5;
                                glBegin(GL_QUADS);
                                glTexCoord2f(0.0, 0.0);
                                glVertex3f(feet[0] - 32.0, feet[1] - 32.0, z);
                                glTexCoord2f(0.0, 1.0);
                                glVertex3f(feet[0] - 32.0, feet[1] + 32.0, z);
                                glTexCoord2f(1.0, 1.0);
                                glVertex3f(feet[0] + 32.0, feet[1] + 32.0, z);
                                glTexCoord2f(1.0, 0.0);
                                glVertex3f(feet[0] + 32.0, feet[1] - 32.0, z);
                                glEnd();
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
            if opts.particles {
                let mut effects = self.world_effects.borrow_mut();
                effects.retain(|e| {
                    let life = if e.vel.is_some() {
                        1.0
                    } else {
                        (e.inst.spec.frame_seconds * e.inst.frames.len().max(1) as f32).max(0.45)
                    };
                    time_sec < e.inst.start_time + life
                });
            }
            self.draw_projectiles_and_effects(
                projectiles,
                impacts,
                cam_pos,
                cam_right,
                cam_up,
                time_sec,
                &opts,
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
                    for (c_idx, c) in curved.iter().enumerate() {
                        let age = (time_sec - c.start_time).clamp(0.0, c.duration);
                        let frac = (age / c.duration).clamp(0.0, 1.0);
                        let disp = age + 0.5 * age * age;
                        let c1 = [c.p1[0] + c.v1[0] * disp, c.p1[1] + c.v1[1] * disp, c.p1[2] + c.v1[2] * disp];
                        let c2 = [c.p2[0] + c.v2[0] * disp, c.p2[1] + c.v2[1] * disp, c.p2[2] + c.v2[2] * disp];
                        let half_w = (c.radius + c.radius_rate * age) * 0.5;
                        let mut fade_mix = 1.0 - frac;
                        if (c.flags & 0x2) != 0 {
                            fade_mix = (fade_mix + fade_mix * 0.5 * (age * std::f32::consts::TAU).sin()).clamp(0.0, 1.0);
                        }
                        if (c.flags & 0x4) != 0 {
                            let h = time_sec.to_bits().wrapping_mul(1_664_525).wrapping_add((c_idx as u32).wrapping_mul(1_013_904_223));
                            let r = ((h >> 16) & 0x7fff) as f32 / 32767.0;
                            fade_mix *= r;
                        }
                        let (rgb_scale, alpha) = if (c.flags & 0x8) != 0 {
                            // ClientUpdateCurvedSpriteEffect (0x10013670): flags & 0x8 skips fade_mix.
                            (1.0, c.color[3])
                        } else {
                            (fade_mix, c.color[3] * fade_mix)
                        };
                        if alpha <= 0.001 || half_w <= 0.001 {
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
                        glColor4f(c.color[0] * rgb_scale, c.color[1] * rgb_scale, c.color[2] * rgb_scale, alpha);
                        let eval = |t: f32| -> [f32; 3] {
                            let u = 1.0 - t;
                            let w0 = u * u * u;
                            let w1 = 3.0 * u * u * t;
                            let w2 = 3.0 * u * t * t;
                            let w3 = t * t * t;
                            [
                                w0 * c.p0[0] + w1 * c1[0] + w2 * c2[0] + w3 * c.p3[0],
                                w0 * c.p0[1] + w1 * c1[1] + w2 * c2[1] + w3 * c.p3[1],
                                w0 * c.p0[2] + w1 * c1[2] + w2 * c2[2] + w3 * c.p3[2],
                            ]
                        };
                        let mut prev = c.p0;
                        let mut prev_top = prev;
                        let mut prev_bot = prev;
                        let mut has_prev = false;
                        glBegin(GL_TRIANGLES);
                        for step in 1..=16 {
                            let t = step as f32 * 0.0625;
                            let curr = eval(t);
                            let view_to_b = [curr[0] - cam_pos[0], curr[1] - cam_pos[1], curr[2] - cam_pos[2]];
                            let seg = [curr[0] - prev[0], curr[1] - prev[1], curr[2] - prev[2]];
                            let sx = view_to_b[2] * seg[1] - view_to_b[1] * seg[2];
                            let sy = view_to_b[0] * seg[2] - view_to_b[2] * seg[0];
                            let sz = view_to_b[1] * seg[0] - view_to_b[0] * seg[1];
                            let slen = (sx * sx + sy * sy + sz * sz).sqrt();
                            let side = if slen > 1e-4 {
                                [sx / slen * half_w, sy / slen * half_w, sz / slen * half_w]
                            } else {
                                [cam_right[0] * half_w, cam_right[1] * half_w, cam_right[2] * half_w]
                            };
                            if !has_prev {
                                prev_bot = [prev[0] - side[0], prev[1] - side[1], prev[2] - side[2]];
                                prev_top = [prev[0] + side[0], prev[1] + side[1], prev[2] + side[2]];
                                has_prev = true;
                            }
                            let curr_top = [curr[0] + side[0], curr[1] + side[1], curr[2] + side[2]];
                            let curr_bot = [curr[0] - side[0], curr[1] - side[1], curr[2] - side[2]];
                            let (v0, v1) = if (c.flags & 0x1000) != 0 {
                                ((step - 1) as f32 * 0.0625 * c.u_scale, t * c.u_scale)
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
            {
                let cam_contents = self.point_contents(cam_pos);
                let mut env_rgba: Option<[f32; 4]> = None;
                if (cam_contents & CONTENTS_LIQUID_MASK) != 0 {
                    let fallback = if (cam_contents & CONTENTS_LAVA) != 0 {
                        [0.6, 0.15, 0.05]
                    } else if (cam_contents & CONTENTS_SLIME) != 0 {
                        [0.1, 0.4, 0.1]
                    } else {
                        [0.1, 0.25, 0.45]
                    };
                    let end_z = [cam_pos[0], cam_pos[1], cam_pos[2] + 500.0];
                    let surface_rgb = self
                        .collision
                        .trace_world_brush_texture_info(
                            cam_pos,
                            end_z,
                            [0.0; 3],
                            [0.0; 3],
                            self.first_node,
                            CONTENTS_LIQUID_MASK,
                        )
                        .ok()
                        .and_then(|(tr, texinfo)| {
                            if tr.fraction < 1.0 {
                                texinfo
                                    .and_then(|ti| usize::try_from(ti).ok())
                                    .and_then(|ti| self.surfaces.iter().find(|s| s.texture_info == ti))
                                    .map(|s| [s.tint[0], s.tint[1], s.tint[2]])
                            } else {
                                None
                            }
                        })
                        .unwrap_or(fallback);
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
            }

            // Stencil shadow volumes + fullscreen darkening overlay
            // (BuildAndRenderStencilShadowVolume 0x200762a0 + DrawStencilShadowFullscreenOverlay 0x20076670)
            if opts.enhanced_shadows && !stencil_shadow_volumes.is_empty() {
                glColorMask(0, 0, 0, 0);
                glDepthMask(0);
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_STENCIL_TEST);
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
                    for (feet, yaw, ldir, edges) in &stencil_shadow_volumes {
                        let ex = -ldir[0] * 512.0;
                        let ey = -ldir[1] * 512.0;
                        let ez = -ldir[2] * 512.0;
                        glPushMatrix();
                        glTranslatef(feet[0], feet[1], feet[2]);
                        glRotatef(*yaw, 0.0, 0.0, 1.0);
                        glBegin(GL_QUADS);
                        for (a, b) in edges {
                            glVertex3f(a[0], a[1], a[2]);
                            glVertex3f(b[0], b[1], b[2]);
                            glVertex3f(b[0] + ex, b[1] + ey, b[2] + ez);
                            glVertex3f(a[0] + ex, a[1] + ey, a[2] + ez);
                        }
                        glEnd();
                        glPopMatrix();
                    }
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

            // Pass 5b: Recorded demo playback entities (before Pass 6 depth clear)
            if !self.demo_entities.is_empty() && !opts.no_mesh_model {
                glDisable(GL_BLEND);
                glEnable(GL_DEPTH_TEST);
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glMatrixMode(GL_MODELVIEW);
                for ent in &self.demo_entities {
                    let key = ent.model_name.to_ascii_lowercase();
                    let (amb, dir, _) = self.sample_light_grid_and_dlights_scaled(
                        ent.origin,
                        &dlights,
                        opts.ambient_light_scale,
                        opts.direct_light_scale,
                    );
                    let lit = [
                        (amb[0] + dir[0] * 0.55).clamp(0.22, 1.0),
                        (amb[1] + dir[1] * 0.55).clamp(0.22, 1.0),
                        (amb[2] + dir[2] * 0.55).clamp(0.22, 1.0),
                    ];
                    glPushMatrix();
                    glTranslatef(ent.origin[0], ent.origin[1], ent.origin[2]);
                    glRotatef(ent.yaw, 0.0, 0.0, 1.0);
                    if let Some(Some(model)) = self.demo_smd_models.get(&key) {
                        if model.texture_id != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, model.texture_id);
                            glColor4f(lit[0], lit[1], lit[2], 1.0);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            glColor4f(0.75 * lit[0], 0.78 * lit[1], 0.82 * lit[2], 1.0);
                        }
                        draw_smd_triangles(&model.mesh.vertices, &model.mesh);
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
            }

            // Pass 6: First-person weapon viewmodel
            if !opts.no_mesh_model && opts.show_weapon && let Some(Some(hand)) = self.hand_models.get(active_weapon) {
                glClear(GL_DEPTH_BUFFER_BIT);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
                glRotatef(-90.0, 1.0, 0.0, 0.0);
                let (bob_x, bob_z) = viewmodel_bob(time_sec, horizontal_speed, on_ground);
                let bob_ang = viewmodel_bob_angles(time_sec, horizontal_speed, on_ground, active_weapon);
                let dedicated_view = hand.view.is_some();
                if dedicated_view {
                    glTranslatef(
                        bob_x + v_gun_offset[1],
                        v_gun_offset[0] - recoil_kick * 2.0,
                        bob_z + view_weapon_fov_drop(fov, aspect as f32) + v_gun_offset[2],
                    );
                } else {
                    glTranslatef(
                        2.5 + bob_x + v_gun_offset[1],
                        16.0 + v_gun_offset[0] - recoil_kick * 3.5,
                        -7.5 + bob_z + v_gun_offset[2],
                    );
                }
                let x_scale = if weapon_hand == 1 { -1.0 } else { 1.0 };
                if weapon_hand == 1 {
                    glDisable(0x0B44);
                }
                glRotatef(bob_ang[0] + recoil_kick * if dedicated_view { 2.0 } else { 10.0 }, 1.0, 0.0, 0.0);
                glRotatef(bob_ang[1], 0.0, 0.0, 1.0);
                glRotatef(bob_ang[2], 0.0, 1.0, 0.0);
                if let Some(view) = &hand.view {
                    let posed = weapon_switch
                        .and_then(|(is_draw, elapsed)| switch_weapon_pose(view, active_weapon, is_draw, elapsed))
                        .or_else(|| if matches!(active_weapon, 1 | 6 | 7) {
                            weapon_release_elapsed.and_then(|elapsed| release_weapon_pose(view, active_weapon, elapsed))
                                .or_else(|| view_weapon_pose(view, active_weapon, weapon_fire_elapsed, shotgun_reload))
                        } else {
                            view_weapon_pose(view, active_weapon, weapon_fire_elapsed, shotgun_reload)
                        });
                    let vertices = posed.as_deref().unwrap_or(&view.mesh.vertices);
                    let (vm_amb, vm_dir, _) = self.sample_light_grid_and_dlights_scaled(cam_pos, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                    let vm_rgb = [
                        (vm_amb[0] + vm_dir[0] * 0.5).clamp(0.2, 1.0),
                        (vm_amb[1] + vm_dir[1] * 0.5).clamp(0.2, 1.0),
                        (vm_amb[2] + vm_dir[2] * 0.5).clamp(0.2, 1.0),
                    ];
                    for group in &view.groups {
                        if group.texture != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, group.texture);
                            glColor4f(vm_rgb[0], vm_rgb[1], vm_rgb[2], 1.0);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            glColor4f(0.65 * vm_rgb[0], 0.68 * vm_rgb[1], 0.72 * vm_rgb[2], 1.0);
                        }
                        glBegin(GL_TRIANGLES);
                        for &(index, uv_index) in &group.corners {
                            let [x, y, z] = vertices[index as usize];
                            let uv = view.mesh.texcoords[uv_index as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(-y * x_scale, x, z);
                        }
                        glEnd();
                        if group.chrome_texture != 0 {
                            #[cfg(target_os = "emscripten")]
                            let view_offset = [bob_x, 0.0, bob_z + view_weapon_fov_drop(fov, aspect as f32)];
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, group.chrome_texture);
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                            glDepthMask(0);
                            glDepthFunc(GL_EQUAL);
                            #[cfg(not(target_os = "emscripten"))]
                            {
                                glTexGeni(GL_S, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                                glTexGeni(GL_T, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                                glEnable(GL_TEXTURE_GEN_S);
                                glEnable(GL_TEXTURE_GEN_T);
                            }
                            glColor4f(1.0, 1.0, 1.0, 0.2);
                            glBegin(GL_TRIANGLES);
                            for triangle in group.corners.chunks_exact(3) {
                                let point = |corner: (u16, u16)| {
                                    let [x, y, z] = vertices[corner.0 as usize];
                                    [-y, x, z]
                                };
                                let [a, b, c] = [point(triangle[0]), point(triangle[1]), point(triangle[2])];
                                let u = [b[0]-a[0], b[1]-a[1], b[2]-a[2]];
                                let v = [c[0]-a[0], c[1]-a[1], c[2]-a[2]];
                                let n = [u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0]];
                                let length = (n[0]*n[0] + n[1]*n[1] + n[2]*n[2]).sqrt();
                                let normal = if length > 1e-8 { [n[0]/length, n[1]/length, n[2]/length] } else { [0.0, 0.0, 1.0] };
                                if length > 1e-8 { glNormal3f(normal[0], normal[1], normal[2]); }
                                for p in [a, b, c] {
                                    #[cfg(target_os = "emscripten")]
                                    {
                                        let [s, t] = viewmodel_sphere_map_uv(p, normal, view_offset);
                                        glTexCoord2f(s, t);
                                    }
                                    glVertex3f(p[0], p[1], p[2]);
                                }
                            }
                            glEnd();
                            #[cfg(not(target_os = "emscripten"))]
                            {
                                glDisable(GL_TEXTURE_GEN_S);
                                glDisable(GL_TEXTURE_GEN_T);
                            }
                            glDepthFunc(GL_LEQUAL);
                            glDepthMask(1);
                            glDisable(GL_BLEND);
                        }
                    }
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
                        let inst = PolyBlendInstance {
                            origin,
                            end_origin: None,
                            spec: grown_spec,
                            frames: frames.clone(),
                            start_time: start_t,
                            is_sky: false,
                            sky_sun_dir: false,
                            attached_lift: None,
                            attached_rotator: None,
                            targetname: None,
                            enabled: true,
                            fade_alpha: std::cell::Cell::new(fade),
                        };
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
        }
    }
}

pub(super) unsafe fn draw_sky_preview(sky: &SkyPreview, time: f32, sky_rend_type: bool) {
    // Archive faces and a scrolling cloud ceiling. Face orientation and
    // cloud projection are approximations pending renderer parity.
    let d = 1024.0;
    let low = -256.0;
    let high = 768.0;
    let faces = [
        [[-d,-d,low], [d,-d,low], [d,-d,high], [-d,-d,high]],
        [[d,d,low], [-d,d,low], [-d,d,high], [d,d,high]],
        [[-d,d,low], [-d,-d,low], [-d,-d,high], [-d,d,high]],
        [[d,-d,low], [d,d,low], [d,d,high], [d,-d,high]],
        [[-d,d,low], [d,d,low], [d,-d,low], [-d,-d,low]],
        [[-d,-d,high], [d,-d,high], [d,d,high], [-d,d,high]],
    ];
    let active_lightning = sky.lightning.as_ref().and_then(|cell| {
        let mut rt = cell.borrow_mut();
        rt.update(time).map(|(dir, dist)| (rt.texture, rt.depth, rt.size, dir, dist))
    });
    let cloud_boost = if active_lightning.is_some() { 1.5 } else { 1.0 };
    unsafe {
        glDisable(GL_CULL_FACE);
        // Match DrawSkyAndCloudLayers (0x20070250) r_SkyRendType state:
        // nonzero -> 0x40000100 (opaque + GL_ALPHA_TEST GL_GEQUAL 0.5)
        // zero    -> 0x165      (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA + alpha test off)
        if sky_rend_type {
            glDisable(GL_BLEND);
            glEnable(GL_ALPHA_TEST);
            glAlphaFunc(GL_GEQUAL, 0.5);
        } else {
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDisable(GL_ALPHA_TEST);
        }
        for (texture, vertices) in sky.faces.iter().zip(faces) {
            if *texture == 0 { continue; }
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, *texture);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            glBegin(GL_QUADS);
            for (p, uv) in vertices.iter().zip([[0.0,1.0], [1.0,1.0], [1.0,0.0], [0.0,0.0]]) {
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(p[0], p[1], p[2]);
            }
            glEnd();
        }
        if sky.cloud != 0 {
            glDisable(GL_ALPHA_TEST);
            glDisable(GL_BLEND);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, sky.cloud);
            let quad = cloud_preview_quad(sky.depth, sky.size, sky.speed, time);
            let n = 32;
            glBegin(GL_QUADS);
            for y in 0..n {
                for x in 0..n {
                    for (dx, dy) in [(0, 0), (0, 1), (1, 1), (1, 0)] {
                        let u = (x + dx) as f32 / n as f32;
                        let v = (y + dy) as f32 / n as f32;
                        let px = -1024.0 + u * 2048.0;
                        let py = -1024.0 + v * 2048.0;
                        let color = sky_gradient_color(sky.gradient, px * 16.0, py * 16.0);
                        glColor4f(
                            (color[0] * cloud_boost).min(1.0),
                            (color[1] * cloud_boost).min(1.0),
                            (color[2] * cloud_boost).min(1.0),
                            1.0,
                        );
                        glTexCoord2f(quad[0].1[0] + u * sky.size * 2.0,
                            quad[0].1[1] + v * sky.size * 2.0);
                        glVertex3f(px, py, sky.depth / 16.0);
                    }
                }
            }
            glEnd();
        }
        if let Some((bolt_tex, bolt_depth, _bolt_size, dir, dist)) = active_lightning {
            if bolt_tex != 0 {
                let r = (dist / 16.0).clamp(200.0, 850.0);
                let cx = dir[0] * r;
                let cy = dir[1] * r;
                let cz = dir[2] * r;
                let horiz = dir[0].hypot(dir[1]).max(1e-4);
                let right = [-dir[1] / horiz, dir[0] / horiz, 0.0];
                let half_w = (bolt_depth / 16.0).clamp(64.0, 256.0);
                let half_h = half_w * 1.5;
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE, GL_ONE);
                glDepthMask(0);
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, bolt_tex);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(cx - right[0] * half_w, cy - right[1] * half_w, cz - half_h);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(cx + right[0] * half_w, cy + right[1] * half_w, cz - half_h);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(cx + right[0] * half_w, cy + right[1] * half_w, cz + half_h);
                glTexCoord2f(0.0, 0.0);
                glVertex3f(cx - right[0] * half_w, cy - right[1] * half_w, cz + half_h);
                glEnd();
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
        glDisable(GL_ALPHA_TEST);
        glDisable(GL_BLEND);
        glColor4f(1.0, 1.0, 1.0, 1.0);
    }
}

pub(super) unsafe fn apply_cull_mode(cull_mode: u8) { unsafe {
    match cull_mode {
        0 => {
            glEnable(GL_CULL_FACE);
            glCullFace(GL_FRONT);
        }
        1 => {
            glEnable(GL_CULL_FACE);
            glCullFace(GL_BACK);
        }
        _ => {
            glDisable(GL_CULL_FACE);
        }
    }
}}

pub(super) fn surface_lod_indices<'a>(
    surf: &'a LoadedSurface,
    cam_pos: [f32; 3],
    cam_forward: [f32; 3],
    lod_bias: f32,
) -> std::borrow::Cow<'a, [u32]> {
    let Some(src) = &surf.patch_source else {
        return std::borrow::Cow::Borrowed(&surf.indices);
    };
    let dot = (surf.center[0] - cam_pos[0]) * cam_forward[0]
        + (surf.center[1] - cam_pos[1]) * cam_forward[1]
        + (surf.center[2] - cam_pos[2]) * cam_forward[2];
    let depth = (dot.abs() - src.radius).max(1.0);
    match crate::renderer::formats::slv_geometry::Geometry::filter_patch_lod_indices(
        src.grid_width,
        src.grid_height,
        &src.row_lod_errors,
        &src.col_lod_errors,
        lod_bias,
        depth,
    ) {
        Some(filtered) => std::borrow::Cow::Owned(filtered),
        None => std::borrow::Cow::Borrowed(&surf.indices),
    }
}

pub(super) unsafe fn draw_surface_fog_pass(
    surf: &LoadedSurface,
    fog: BspFogVolume,
    lod_indices: &[u32],
    cam_pos: [f32; 3],
    two_part_fog: bool,
    fog_quality_high: bool,
    time_sec: f32,
) {
    unsafe {
        if two_part_fog {
            // BeginEffectorRenderBuffersWithLightmap (0x2006fbc0):
            // r_TwoPartFog != 0 splits into 0x13 (GL_DST_COLOR, GL_ZERO) + 0x22 (GL_ONE, GL_ONE).
            glBlendFunc(GL_DST_COLOR, GL_ZERO);
            glBegin(GL_TRIANGLES);
            for &idx in lod_indices {
                let p = surf.vertices[idx as usize].position;
                let inv_a = 1.0 - fog.alpha(cam_pos, p, fog_quality_high, time_sec);
                glColor4f(inv_a, inv_a, inv_a, 1.0);
                glVertex3f(p[0], p[1], p[2]);
            }
            glEnd();
            glBlendFunc(GL_ONE, GL_ONE);
            glBegin(GL_TRIANGLES);
            for &idx in lod_indices {
                let p = surf.vertices[idx as usize].position;
                let a = fog.alpha(cam_pos, p, fog_quality_high, time_sec);
                glColor4f(fog.color[0] * a, fog.color[1] * a, fog.color[2] * a, 1.0);
                glVertex3f(p[0], p[1], p[2]);
            }
            glEnd();
        } else {
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glBegin(GL_TRIANGLES);
            for &idx in lod_indices {
                let p = surf.vertices[idx as usize].position;
                glColor4f(
                    fog.color[0],
                    fog.color[1],
                    fog.color[2],
                    fog.alpha(cam_pos, p, fog_quality_high, time_sec),
                );
                glVertex3f(p[0], p[1], p[2]);
            }
            glEnd();
        }
    }
}

pub(super) unsafe fn draw_surface_base(surf: &LoadedSurface, indices: &[u32]) { unsafe {
    glBegin(GL_TRIANGLES);
    for &idx in indices {
        let v = &surf.vertices[idx as usize];
        glTexCoord2f(v.texture_uv[0], v.texture_uv[1]);
        glVertex3f(v.position[0], v.position[1], v.position[2]);
    }
    glEnd();
}}

#[inline]
pub(super) fn wave_deformed_position_scaled(
    v: &Vertex,
    wave: Option<WaveDeformSpec>,
    time: f32,
    wave_scale: f32,
) -> [f32; 3] {
    use crate::renderer::formats::resource::DeformKind;
    let Some(w) = wave else { return v.position };
    let div = if w.div.abs() > 1e-4 { w.div } else { 150.0 };
    let amp = w.amp * wave_scale;
    match w.kind {
        DeformKind::Bulge => {
            let phase = time * w.freq + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            [
                v.position[0] + v.normal[0] * disp,
                v.position[1] + v.normal[1] * disp,
                v.position[2] + v.normal[2] * disp,
            ]
        }
        DeformKind::Wave => {
            let phase = time * w.freq + (v.position[0] + v.position[1] + v.position[2]) / div + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            [
                v.position[0] + v.normal[0] * disp,
                v.position[1] + v.normal[1] * disp,
                v.position[2] + v.normal[2] * disp,
            ]
        }
        DeformKind::Squeeze => {
            let phase = time * w.freq
                + (v.position[0] + v.position[1] + v.position[2] + v.texture_uv[0] + v.texture_uv[1]) / div
                + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            [
                v.position[0] + v.normal[0] * disp,
                v.position[1] + v.normal[1] * disp,
                v.position[2] + v.normal[2] * disp,
            ]
        }
        DeformKind::FromCenter => {
            let phase = time * w.freq + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            let len = (v.position[0] * v.position[0] + v.position[1] * v.position[1] + v.position[2] * v.position[2]).sqrt();
            if len > 1e-4 {
                [
                    v.position[0] + (v.position[0] / len) * disp,
                    v.position[1] + (v.position[1] / len) * disp,
                    v.position[2] + (v.position[2] / len) * disp,
                ]
            } else {
                v.position
            }
        }
    }
}

pub(super) unsafe fn draw_surface_animated_base(
    surf: &LoadedSurface,
    indices: &[u32],
    cam_pos: [f32; 3],
    rot: Option<&RotatingBrush>,
    time: f32,
    wave_scale: f32,
) {
    if !surf.lava_animation
        && surf.wave_deform.is_none()
        && surf.base_tc_mod.is_none()
        && surf.tc_mods.is_empty()
        && surf.tex_gen == TexGenMode::Base
        && surf.rgb_wave.is_none()
        && surf.alpha_wave.is_none()
        && surf.rgb_mode == ShaderColorMode::Identity
        && surf.alpha_mode == ShaderColorMode::Identity
    {
        unsafe { draw_surface_base(surf, indices) };
        return;
    }
    unsafe {
        let mut mv = [0.0f32; 16];
        if surf.tex_gen == TexGenMode::SphereMap {
            glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
        }
        let per_vertex_color = matches!(
            surf.rgb_mode,
            ShaderColorMode::Vertex | ShaderColorMode::OneMinusVertex | ShaderColorMode::LightingDiffuse
        ) || matches!(
            surf.alpha_mode,
            ShaderColorMode::Vertex | ShaderColorMode::OneMinusVertex
        );
        let base_rgb = match surf.rgb_mode {
            ShaderColorMode::Wave(w) => {
                let c = w.eval(time).clamp(0.0, 1.0);
                [c, c, c]
            }
            ShaderColorMode::Fixed | ShaderColorMode::Entity => [surf.tint[0], surf.tint[1], surf.tint[2]],
            ShaderColorMode::OneMinusEntity => [1.0 - surf.tint[0], 1.0 - surf.tint[1], 1.0 - surf.tint[2]],
            _ => [1.0, 1.0, 1.0],
        };
        let base_alpha = match surf.alpha_mode {
            ShaderColorMode::Wave(w) => w.eval(time).clamp(0.0, 1.0),
            ShaderColorMode::Fixed | ShaderColorMode::Entity => surf.tint[3],
            ShaderColorMode::OneMinusEntity => 1.0 - surf.tint[3],
            _ => surf.tint[3],
        };
        if !per_vertex_color {
            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
        }
        glBegin(GL_TRIANGLES);
        for &idx in indices {
            let v = &surf.vertices[idx as usize];
            if per_vertex_color {
                let vc = [
                    f32::from(v.color[0]) / 255.0,
                    f32::from(v.color[1]) / 255.0,
                    f32::from(v.color[2]) / 255.0,
                    f32::from(v.color[3]) / 255.0,
                ];
                let rgb = match surf.rgb_mode {
                    ShaderColorMode::Vertex | ShaderColorMode::LightingDiffuse => [vc[0], vc[1], vc[2]],
                    ShaderColorMode::OneMinusVertex => [1.0 - vc[0], 1.0 - vc[1], 1.0 - vc[2]],
                    _ => base_rgb,
                };
                let a = match surf.alpha_mode {
                    ShaderColorMode::Vertex => vc[3],
                    ShaderColorMode::OneMinusVertex => 1.0 - vc[3],
                    _ => base_alpha,
                };
                glColor4f(rgb[0], rgb[1], rgb[2], a);
            }
            let mut uv = match surf.tex_gen {
                TexGenMode::Base => {
                    if surf.lava_animation {
                        lava_preview_uv(v.texture_uv, v.position, time)
                    } else {
                        v.texture_uv
                    }
                }
                TexGenMode::Environment => crate::renderer::formats::slv_geometry::environment_texture_uv(
                    v.position,
                    v.normal,
                    cam_pos,
                    [1.0, 1.0],
                )
                .unwrap_or(v.texture_uv),
                TexGenMode::SphereMap => [
                    (v.normal[0] * mv[0] + v.normal[1] * mv[4] + v.normal[2] * mv[8] + 1.0) * 0.5,
                    (1.0 - (v.normal[0] * mv[1] + v.normal[1] * mv[5] + v.normal[2] * mv[9])) * 0.5,
                ],
                TexGenMode::SphereMapEnvironment => {
                    let n = if let Some(r) = rot {
                        r.rotate_vector(v.normal, time, false)
                    } else {
                        v.normal
                    };
                    [(n[0] + 1.0) * 0.5, (n[1] + 1.0) * 0.5]
                }
            };
            if let Some((scale, rotate_deg_per_sec)) = surf.base_tc_mod {
                let r = crate::renderer::formats::slv_geometry::rotate_uv(
                    uv,
                    rotate_deg_per_sec,
                    time,
                );
                uv = [
                    (r[0] - 0.5) * scale[0] + 0.5,
                    (r[1] - 0.5) * scale[1] + 0.5,
                ];
            }
            if !surf.tc_mods.is_empty() {
                uv = apply_texcoord_mods(uv, v.position, time, &surf.tc_mods);
            }
            let pos = wave_deformed_position_scaled(v, surf.wave_deform, time, wave_scale);
            glTexCoord2f(uv[0], uv[1]);
            glVertex3f(pos[0], pos[1], pos[2]);
        }
        glEnd();
    }
}

pub(super) unsafe fn draw_extra_wall_layers(
    surf: &LoadedSurface,
    cam_pos: [f32; 3],
    rot: Option<&RotatingBrush>,
    time: f32,
    wave_scale: f32,
) {
    use crate::renderer::formats::resource::WallEffectBlend;
    unsafe {
        let mut mv = [0.0f32; 16];
        for layer in &surf.extra_wall_layers {
            let tex_id = if let Some((ref frames, sec)) = layer.animation
                && !frames.is_empty()
                && sec > 0.0
            {
                let idx = ((time.max(0.0) / sec) as usize) % frames.len();
                frames[idx]
            } else {
                layer.texture_id
            };
            if tex_id == 0 {
                continue;
            }
            match layer.blend {
                WallEffectBlend::Additive => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE);
                }
                WallEffectBlend::AdditiveAlpha => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                }
                WallEffectBlend::Alpha(_) | WallEffectBlend::VertDecay(_) => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                }
                WallEffectBlend::Opaque => {
                    glDisable(GL_BLEND);
                }
            }
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, tex_id);
            if layer.tex_gen == TexGenMode::SphereMap {
                glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
            }
            let base_rgb = match layer.rgb_mode {
                ShaderColorMode::Wave(w) => {
                    let c = w.eval(time).clamp(0.0, 1.0);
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
                ShaderColorMode::Wave(w) => w.eval(time).clamp(0.0, 1.0),
                ShaderColorMode::Fixed | ShaderColorMode::Entity => layer.tint[3],
                ShaderColorMode::OneMinusEntity => 1.0 - layer.tint[3],
                _ => layer.tint[3],
            };
            let vert_decay = match layer.blend {
                WallEffectBlend::VertDecay(decay) => Some(decay),
                _ => None,
            };
            let decay_max_z = if vert_decay.is_some() {
                surf.indices
                    .iter()
                    .map(|&idx| surf.vertices[idx as usize].position[2])
                    .fold(-99999.0f32, f32::max)
            } else {
                0.0
            };
            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
            glBegin(GL_TRIANGLES);
            for &idx in &surf.indices {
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
                        (v.normal[0] * mv[0] + v.normal[1] * mv[4] + v.normal[2] * mv[8] + 1.0)
                            * 0.5,
                        (1.0 - (v.normal[0] * mv[1] + v.normal[1] * mv[5] + v.normal[2] * mv[9]))
                            * 0.5,
                    ],
                    TexGenMode::SphereMapEnvironment => {
                        let n = if let Some(r) = rot {
                            r.rotate_vector(v.normal, time, false)
                        } else {
                            v.normal
                        };
                        [(n[0] + 1.0) * 0.5, (n[1] + 1.0) * 0.5]
                    }
                };
                if !layer.tc_mods.is_empty() {
                    uv = apply_texcoord_mods(uv, v.position, time, &layer.tc_mods);
                }
                let pos = wave_deformed_position_scaled(v, surf.wave_deform, time, wave_scale);
                if let Some(decay) = vert_decay {
                    let a = crate::renderer::formats::resource::vert_decay_alpha(decay, decay_max_z, pos[2])
                        .map_or(base_alpha, |u| f32::from(u) / 255.0);
                    glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], a);
                }
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(pos[0], pos[1], pos[2]);
            }
            glEnd();
        }
    }
}

pub(super) unsafe fn draw_glow_box(c: [f32; 3], r: f32, cr: f32, cg: f32, cb: f32, ca: f32) {
    unsafe {
        glColor4f(cr, cg, cb, ca);
        glBegin(GL_TRIANGLES);
        let pts = [
            [c[0] - r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] + r, c[2] - r],
            [c[0] - r, c[1] + r, c[2] - r],
            [c[0] - r, c[1] - r, c[2] + r],
            [c[0] + r, c[1] - r, c[2] + r],
            [c[0] + r, c[1] + r, c[2] + r],
            [c[0] - r, c[1] + r, c[2] + r],
        ];
        let tris = [
            [0, 1, 2], [0, 2, 3],
            [4, 5, 6], [4, 6, 7],
            [0, 1, 5], [0, 5, 4],
            [2, 3, 7], [2, 7, 6],
            [0, 3, 7], [0, 7, 4],
            [1, 2, 6], [1, 6, 5],
        ];
        for t in tris {
            for idx in t {
                let p = pts[idx];
                glVertex3f(p[0], p[1], p[2]);
            }
        }
        glEnd();
    }
}

fn build_perp_basis(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let ref_axis = if n[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = [
        ref_axis[1] * n[2] - ref_axis[2] * n[1],
        ref_axis[2] * n[0] - ref_axis[0] * n[2],
        ref_axis[0] * n[1] - ref_axis[1] * n[0],
    ];
    let u_len = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-6);
    let u = [u[0] / u_len, u[1] / u_len, u[2] / u_len];
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];
    (u, v)
}

fn portal_angles_to_basis(angles: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let (sp, cp) = angles[0].to_radians().sin_cos();
    let (sy, cy) = angles[1].to_radians().sin_cos();
    let (sr, cr) = angles[2].to_radians().sin_cos();
    let forward = [cp * cy, cp * sy, -sp];
    let right = [
        -sr * sp * cy + cr * sy,
        -sr * sp * sy - cr * cy,
        -sr * cp,
    ];
    let up = [
        cr * sp * cy + sr * sy,
        cr * sp * sy - sr * cy,
        cr * cp,
    ];
    (forward, right, up)
}

/// Returns `true` when `center` is inside the frustum and not occluded by >= 24 units in the depth buffer.
unsafe fn is_point_depth_visible(
    center: [f32; 3],
    view: &[f32; 16],
    proj: &[f32; 16],
    viewport: &[c_int; 4],
) -> bool {
    let ex = view[0] * center[0] + view[4] * center[1] + view[8] * center[2] + view[12];
    let ey = view[1] * center[0] + view[5] * center[1] + view[9] * center[2] + view[13];
    let ez = view[2] * center[0] + view[6] * center[1] + view[10] * center[2] + view[14];
    let ew = view[3] * center[0] + view[7] * center[1] + view[11] * center[2] + view[15];
    let cx = proj[0] * ex + proj[4] * ey + proj[8] * ez + proj[12] * ew;
    let cy = proj[1] * ex + proj[5] * ey + proj[9] * ez + proj[13] * ew;
    let cz = proj[2] * ex + proj[6] * ey + proj[10] * ez + proj[14] * ew;
    let cw = proj[3] * ex + proj[7] * ey + proj[11] * ez + proj[15] * ew;
    if cw <= 0.0 {
        return false;
    }
    let ndc_x = cx / cw;
    let ndc_y = cy / cw;
    let ndc_z = cz / cw;
    if ndc_x.abs() >= 1.0 || ndc_y.abs() >= 1.0 || ndc_z <= -1.0 || ndc_z >= 1.0 {
        return false;
    }
    let sx = viewport[0] + ((ndc_x * 0.5 + 0.5) * viewport[2] as f32) as c_int;
    let sy = viewport[1] + ((ndc_y * 0.5 + 0.5) * viewport[3] as f32) as c_int;
    let mut depth_sample = 1.0f32;
    unsafe {
        glReadPixels(
            sx,
            sy,
            1,
            1,
            GL_DEPTH_COMPONENT,
            GL_FLOAT,
            (&mut depth_sample as *mut f32).cast(),
        );
    }
    if depth_sample < 0.999_999 {
        let denom = (2.0 * depth_sample - 1.0) * proj[11] - proj[10];
        if denom.abs() > 1e-6 {
            let z_buf = proj[14] / denom;
            if z_buf - ez >= 24.0 {
                return false;
            }
        }
    }
    true
}

fn step_fade_alpha(cell: &std::cell::Cell<f32>, visible: bool, fade_step: f32) -> f32 {
    let target_alpha = if visible { 1.0 } else { 0.0 };
    let prev_alpha = cell.get();
    let next_alpha = if target_alpha > prev_alpha {
        (prev_alpha + fade_step).min(1.0)
    } else {
        (prev_alpha - fade_step).max(0.0)
    };
    cell.set(next_alpha);
    next_alpha
}
