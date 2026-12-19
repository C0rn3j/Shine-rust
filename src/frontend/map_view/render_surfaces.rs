//! Surface, sky, wave-deformation, fog, glow, and visibility OpenGL helpers.

use std::os::raw::c_int;

use crate::renderer::formats::resource::{
    apply_texcoord_mods, lava_preview_uv,
    ShaderColorMode, TexGenMode, WaveDeformSpec,
};
use crate::renderer::formats::slv_geometry::Vertex;

use super::gl::*;
use super::types::*;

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

pub(super) fn build_perp_basis(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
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

pub(super) fn portal_angles_to_basis(angles: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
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
pub(super) unsafe fn is_point_depth_visible(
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

pub(super) fn step_fade_alpha(cell: &std::cell::Cell<f32>, visible: bool, fade_step: f32) -> f32 {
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
