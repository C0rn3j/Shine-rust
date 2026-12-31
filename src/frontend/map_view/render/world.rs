//! World geometry render passes: sky, opaque/batched surfaces, overlays, detail, fog, dlights, and translucents.

use crate::renderer::formats::resource::vert_decay_alpha;

use super::super::gl::*;
use super::super::render_surfaces::*;
use super::super::types::*;
use super::super::*;
use super::math::{aabb_outside_frustum, overlay_uv};
use super::RenderFrame;
use super::water_order::WorldOrder;

impl LoadedMap {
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

    pub(super) unsafe fn render_sky(&self, frame: &RenderFrame<'_>) { unsafe {
    if frame.opts.sky_texture && let Some(sky) = self.sky.as_ref().filter(|_|
        frame.opts.sky_always || self.has_sky_surface) {
        glDisable(GL_DEPTH_TEST);
        glDepthMask(0);
        draw_sky_preview(sky, frame.time_sec, frame.opts.sky_rend_type, frame.camera.pos,
            (!frame.opts.no_cull && frame.opts.sky_cull).then_some(&frame.frustum_planes));
        if !self.sky_planets.is_empty() {
            glEnable(GL_BLEND);
            for planet in &self.sky_planets {
                draw_poly_blend_instance(planet, frame.camera.pos, frame.cam_right, frame.cam_up, self.sun_dir, frame.time_sec);
            }
            glDisable(GL_BLEND);
        }
        glEnable(GL_DEPTH_TEST);
        glDepthMask(1);
        // Sky is a far background. A sky face inside the BSP must
        // still allow opaque geometry behind the face to draw.
    }
    }}

    pub(super) fn surface_order(&self, frame: &RenderFrame<'_>) -> WorldOrder {
        let planes = frame.procedure_planes();
        self.world_order(&planes, frame.pvs_src, RenderCamera {
            pos: frame.eff_cam_pos, pitch_deg: frame.eff_pitch_deg, ..frame.camera
        }, frame.weapon, frame.time_sec, frame.opts)
    }

    pub(super) unsafe fn render_opaque_surfaces(&self, frame: &RenderFrame<'_>, order: &WorldOrder) { unsafe {
    // Pass 1+1a+1b+2: Opaque/cutout surfaces rendered atomically per surface
    // (base, additive/extra wall layers, fog, decal, static lightmap).
    // Keeping the lightmap multiply inside the same per-surface loop ensures
    // coplanar overlapping BSP faces (e.g. dem.slv surfaces 3447 & 3482 on
    // y=-1344) overwrite each other as base*lm rather than double-multiplying
    // the framebuffer lightmap into black moire artifacts.
    let modern_single_pass_lm = frame.modern_single_pass_lm;
    let mut batched_opaque: Vec<(u8, u32, u32, usize)> = if modern_single_pass_lm {
        Vec::with_capacity(self.opaque_surfaces.len())
    } else {
        Vec::new()
    };
    // (cull_mode, env_tex_id, lightmap_id, surf_idx, layer_idx)
    let mut batched_env: Vec<(u8, u32, u32, usize, usize)> = if modern_single_pass_lm {
        Vec::with_capacity(64)
    } else {
        Vec::new()
    };
    // (cull_mode, blend_kind, wall_tex_id, lightmap_id, surf_idx, layer_idx)
    let mut batched_add_wall: Vec<(u8, u8, u32, u32, usize, usize)> = if frame.modern_single_pass_lm {
        Vec::with_capacity(64)
    } else {
        Vec::new()
    };
    for &surf_idx in &self.opaque_surfaces {
        let surf = &self.surfaces[surf_idx];
        if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
            continue;
        }
        if !frame.opts.draw_curves && surf.patch_source.is_some() {
            continue;
        }
        if !frame.is_pvs_visible(surf_idx, surf) {
            continue;
        }
        if !frame.opts.no_cull
            && surf.mover.is_none()
            && surf.rotator.is_none()
            && aabb_outside_frustum(&frame.frustum_planes, surf.bounds_min, surf.bounds_max)
        {
            continue;
        }
        let texture_id = surf.texture_at(frame.material_time);
        self.advance_surface_procedural_texture(surf, texture_id, frame.pvs_src, frame.time_sec, frame.opts);
        if frame.is_hidden(surf) {
            continue;
        }
        let has_extra = !surf.additive_env_layers.is_empty() || !surf.extra_wall_layers.is_empty();
        let has_decal = surf.decal_texture_id != 0;
        let has_lightmap = frame.lightmaps && surf.lightmap_id != 0;
        // A leading $lightmap modulates the diffuse base. Subsequent
        // alpha overlays blend into that result with their own colors.
        let late_alpha = has_lightmap && !surf.extra_wall_layers.is_empty()
            && surf.extra_wall_layers.iter().all(|l| l.after_lightmap && matches!(
                l.blend, crate::renderer::formats::resource::WallEffectBlend::Alpha(_)));
        let extra_batchable = !has_extra || !(frame.opts.show_fog && surf.fog.is_some());
        // Alpha-tested grates need the separate depth-equal lightmap
        // pass. Inline modulation changes RGB rounding in shaded texels.
        let use_inline_lm = frame.modern_single_pass_lm
            && !frame.opts.lightmap_only
            && surf.blend == SurfaceBlend::Opaque
            && has_lightmap
            && !has_decal
            && !surf.shared_lava_source
            && texture_id != 0
            && !frame.opts.no_bind_textures;
        if use_inline_lm
            && surf.overlay.is_none()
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
                let tex_id = layer.texture_at(frame.material_time);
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
        apply_cull_mode(if frame.opts.face_plane_cull { surf.cull_mode } else { 2 });
        let is_cutout = matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0;
        if is_cutout {
            glEnable(GL_ALPHA_TEST);
            // GE128 splits byte values 127 and 128. Comparing at the
            // midpoint keeps interpolated alpha 128 from rounding out.
            glAlphaFunc(GL_GEQUAL, 0.5);
        } else {
            glDisable(GL_ALPHA_TEST);
        }
        if frame.opts.lightmap_only {
            glDisable(GL_TEXTURE_2D);
            glColor4f(1.0, 1.0, 1.0, 1.0);
        } else if surf.shared_lava_source && !self.lava_source_updated.get() {
            glDisable(GL_TEXTURE_2D);
            glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
        } else if texture_id != 0 && !frame.opts.no_bind_textures {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, texture_id);
            glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
        } else {
            glDisable(GL_TEXTURE_2D);
            glColor4f(0.45, 0.45, 0.50, 1.0);
        }
        if frame.modern_single_pass_lm {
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
            glRotatef(rot.angle(frame.time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
        }
        let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
        draw_surface_animated_base(surf, &lod_indices, frame.camera.pos, surf_rot, frame.time_sec, frame.opts, None);

        if !use_inline_lm && (has_extra || has_decal || has_lightmap) {
            glEnable(GL_BLEND);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            if !surf.additive_env_layers.is_empty() {
                self.draw_additive_env_layers(surf, &lod_indices, frame.camera.pos, frame.time_sec, frame.material_time);
            }
            let draw_layers_and_fog = || {
                if !surf.extra_wall_layers.is_empty() {
                    draw_extra_wall_layers(
                        surf,
                        &lod_indices,
                        frame.camera.pos,
                        surf_rot,
                        frame.time_sec,
                        frame.opts,
                    );
                }
                if frame.opts.show_fog
                    && let Some(fog) = surf.fog
                    && surf.mover.is_none()
                    && surf.rotator.is_none()
                {
                    glDisable(GL_TEXTURE_2D);
                    draw_surface_fog_pass(
                        surf,
                        fog,
                        &lod_indices,
                        frame.camera.pos,
                        frame.cam_forward,
                        self.fog_texture,
                        frame.opts.two_part_fog,
                        frame.opts.fog_quality_high,
                        frame.material_time,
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
                draw_surface_animated_base(surf, &lod_indices, frame.camera.pos, surf_rot, frame.time_sec, frame.opts, None);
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
                    let pos = wave_deformed_position_scaled(v, surf.wave_deform, frame.time_sec, frame.opts);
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
        // A later coplanar base must overwrite the entire material,
        // including its reflection. GL_EQUAL alone cannot distinguish them.
        if surf.blend == SurfaceBlend::Opaque && surf.overlay.is_some() {
            if frame.modern_single_pass_lm { set_lightmap_texture(0); }
            self.draw_overlays(frame, &[surf_idx]);
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
    }
    if !batched_opaque.is_empty() {
        // GL_LEQUAL gives the last batch equal-depth pixels. RendOGL submits
        // these in effector registration order, including lightmap variants.
        // Within one effector, partition swaps in the full view queue
        // determine which face wins. Keep registration order as a fallback
        // for surfaces absent from the reconstructed queue.
        batched_opaque.sort_by_cached_key(|&(_, _, _, i)| {
            (self.surfaces[i].effector_rank, order.opaque.get(&i).copied())
        });
        glDisable(GL_ALPHA_TEST);
        glEnable(GL_TEXTURE_2D);
        for &(cull, texture_id, lightmap_id, surf_idx) in &batched_opaque {
            let surf = &self.surfaces[surf_idx];
            apply_cull_mode(if frame.opts.face_plane_cull { cull } else { 2 });
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            draw_surface_animated_base(surf, &lod_indices, frame.camera.pos, None, frame.time_sec, frame.opts, Some((texture_id, lightmap_id)));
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
            let su = layer.scroll[0] * frame.material_time;
            let sv = layer.scroll[1] * frame.material_time;
            let du = su - su.ceil();
            let dv = sv - sv.ceil();
            glColor4f(layer.alpha, layer.alpha, layer.alpha, 1.0);
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            glBegin(GL_TRIANGLES);
            for triangle in lod_indices.chunks_exact(3) {
                let vertices = [
                    &surf.vertices[triangle[0] as usize],
                    &surf.vertices[triangle[1] as usize],
                    &surf.vertices[triangle[2] as usize],
                ];
                let coords = vertices.map(|v| {
                    let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                        v.position, v.normal, frame.camera.pos, layer.scale)?;
                    let uv = crate::renderer::formats::slv_geometry::rotate_uv(
                        uv, layer.rotate_deg_per_sec, frame.material_time);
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
                    let c = w.eval(frame.material_time).clamp(0.0, 1.0);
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
                ShaderColorMode::Wave(w) => w.eval(frame.material_time).clamp(0.0, 1.0),
                ShaderColorMode::Fixed | ShaderColorMode::Entity => layer.tint[3],
                ShaderColorMode::OneMinusEntity => 1.0 - layer.tint[3],
                _ => layer.tint[3],
            };
            let vert_decay = match layer.blend {
                WallEffectBlend::VertDecay(decay) => Some(decay),
                _ => None,
            };
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            let decay_max_z = if vert_decay.is_some() {
                lod_indices
                    .iter()
                    .map(|&idx| surf.vertices[idx as usize].position[2])
                    .fold(-99999.0f32, f32::max)
            } else {
                0.0
            };
            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
            let tc = LayerUv::prepare(&layer.tc_mods, frame.material_time);
            glBegin(GL_TRIANGLES);
            for &idx in lod_indices.iter() {
                let v = &surf.vertices[idx as usize];
                let mut uv = match layer.tex_gen {
                    TexGenMode::Base => v.texture_uv,
                    TexGenMode::Environment => {
                        crate::renderer::formats::slv_geometry::environment_texture_uv(
                            v.position,
                            v.normal,
                            frame.camera.pos,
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
                let pos = wave_deformed_position_scaled(v, surf.wave_deform, frame.time_sec, frame.opts);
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
    if frame.modern_single_pass_lm {
        set_lightmap_texture(0);
    }
    glDisable(GL_CULL_FACE);
    glDisable(GL_ALPHA_TEST);
    glDepthFunc(GL_LEQUAL);
    glDepthMask(1);
    glDisable(GL_BLEND);
    }}

    pub(super) unsafe fn render_overlay_surfaces(&self, frame: &RenderFrame<'_>) { unsafe {
        self.draw_overlays(frame, &self.overlay_surfaces);
    }}

    unsafe fn draw_overlays(&self, frame: &RenderFrame<'_>, indices: &[usize]) { unsafe {
    // Camera-dependent environment layers are drawn after the base
    // lightmap. Equal depth keeps them on their opaque base surfaces.
    glEnable(GL_TEXTURE_2D);
    glEnable(GL_BLEND);
    glDepthMask(0);
    glDepthFunc(GL_EQUAL);
    for &index in indices {
        let surf = &self.surfaces[index];
        if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
            continue;
        }
        if !frame.opts.draw_curves && surf.patch_source.is_some() {
            continue;
        }
        if !frame.is_pvs_visible(index, surf) { continue; }
        let Some(overlay) = surf.overlay else { continue };
        if frame.is_hidden_layer(surf) { continue; }
        let lift = surf.mover.and_then(|i| self.lifts.get(i));
        let rot = surf.rotator.and_then(|i| self.rotators.get(i));
        let mut eye = frame.camera.pos;
        if let Some(lift) = lift {
            for i in 0..3 {
                eye[i] -= lift.displacement()[i];
            }
        }
        if let Some(rot) = rot {
            eye = rot.local_point(eye, frame.time_sec);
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
            glRotatef(rot.angle(frame.time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
        }
        glBegin(GL_TRIANGLES);
        for triangle in surf.indices.chunks_exact(3) {
            let vertices = [ &surf.vertices[triangle[0] as usize],
                &surf.vertices[triangle[1] as usize], &surf.vertices[triangle[2] as usize] ];
            let positions = vertices.map(|v|
                wave_deformed_position_scaled(v, surf.wave_deform, frame.time_sec, frame.opts));
            let coords = [0, 1, 2].map(|i|
                overlay_uv(overlay, positions[i], vertices[i].normal, eye, frame.time_sec));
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

    }}

    pub(super) unsafe fn render_debug_wireframe_and_normals(&self, frame: &RenderFrame<'_>) { unsafe {
    // Debug render overlays: r_ShowLines (DrawMeshUntexturedWhite 0x200723b0) and
    // r_ShowNormals (DrawMeshNormalLines 0x20072510).
    if frame.opts.show_lines || frame.opts.show_normals {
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
                glRotatef(rot.angle(frame.time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
            }
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            if frame.opts.show_lines {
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
            if frame.opts.show_normals {
                let len = frame.opts.normals_length;
                glBegin(GL_LINES);
                for v in &surf.vertices {
                    glVertex3f(v.position[0], v.position[1], v.position[2]);
                    glVertex3f(
                        v.position[0] + v.normal[0] * len,
                        v.position[1] + v.normal[1] * len,
                        v.position[2] + v.normal[2] * len,
                    );
                }
                glEnd();
            }
            glPopMatrix();
        }
        glEnable(GL_TEXTURE_2D);
        glEnable(GL_BLEND);
    }
    }}

    pub(super) unsafe fn render_detail_textures(&self, frame: &RenderFrame<'_>, surfaces: &[usize]) { unsafe {
    // Detail microtextures matching RendOGL RenderDynamicLightPassesForCurrentMesh (0x20073628)
    // + SetTextureEnvironmentModeCached(5, 0) (0x20080c80, GL_COMBINE4_NV 0x8503):
    // Primary color 0x007f7f7f, detail UV on unit 0 and Lens/dot_r on unit 1.
    // Each layer scales radius by 0.25x and UV scale by 4.0x.
    if frame.opts.detail_textures && frame.opts.detail_nums > 0 && frame.opts.detail_distance > 0.0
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
            // Masked grates finish with a separate depth-equal $lightmap
            // stage, leaving its coordinates in UV set 0.
            if surf.blend == SurfaceBlend::Cutout && frame.lightmaps && surf.lightmap_id != 0
                && surf.overlay.is_none() && !surf.extra_wall_layers.iter().any(|l| l.after_lightmap)
            {
                return v.lightmap_uv;
            }
            surf.overlay.and_then(|o| overlay_uv(o, pos, v.normal, eye, frame.time_sec))
                .unwrap_or(v.texture_uv)
        };
        let mut layer_dist = frame.opts.detail_distance;
        let mut layer_scale = frame.opts.detail_scale;
        let mut detail_batch: Vec<(u32, usize)> = Vec::new();
        for _layer in 0..frame.opts.detail_nums.min(8) {
            let inv_dist = 1.0 / layer_dist;
            detail_batch.clear();
            for &surf_idx in surfaces {
                let surf = &self.surfaces[surf_idx];
                if !frame.is_pvs_visible(surf_idx, surf)
                    || frame.is_hidden(surf)
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                {
                    continue;
                }
                let lift = surf.mover.and_then(|i| self.lifts.get(i));
                let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                if lift.is_none() && rot.is_none() {
                    if !frame.opts.no_cull
                        && aabb_outside_frustum(&frame.frustum_planes, surf.bounds_min, surf.bounds_max)
                    {
                        continue;
                    }
                    if surf.bounds_max[0] < frame.camera.pos[0] - layer_dist * 0.5
                        || surf.bounds_min[0] > frame.camera.pos[0] + layer_dist * 0.5
                        || surf.bounds_max[1] < frame.camera.pos[1] - layer_dist * 0.5
                        || surf.bounds_min[1] > frame.camera.pos[1] + layer_dist * 0.5
                    {
                        continue;
                    }
                    detail_batch.push((surf.detail_texture_id, surf_idx));
                    continue;
                }
                let mut local_cam = frame.camera.pos;
                if let Some(lift) = lift {
                    for i in 0..3 { local_cam[i] -= lift.displacement()[i]; }
                }
                if let Some(rot) = rot {
                    local_cam = rot.local_point(local_cam, frame.time_sec);
                }
                let outcode = |p: [f32; 3]| -> u8 {
                    let s = (local_cam[0] - p[0]).mul_add(inv_dist, 0.5);
                    let t = (local_cam[1] - p[1]).mul_add(inv_dist, 0.5);
                    let mut code = 0u8;
                    if s < 0.0 { code |= 1; } else if s > 1.0 { code |= 2; }
                    if t < 0.0 { code |= 4; } else if t > 1.0 { code |= 8; }
                    code
                };
                let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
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
                    glRotatef(rot.angle(frame.time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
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
                        let pos = wave_deformed_position_scaled(v, surf.wave_deform, frame.time_sec, frame.opts);
                        let dx = local_cam[0] - pos[0];
                        let dy = local_cam[1] - pos[1];
                        detail_mask_uv(dx.mul_add(inv_dist, 0.5), dy.mul_add(inv_dist, 0.5));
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
                    let s = (frame.camera.pos[0] - p[0]).mul_add(inv_dist, 0.5);
                    let t = (frame.camera.pos[1] - p[1]).mul_add(inv_dist, 0.5);
                    let mut code = 0u8;
                    if s < 0.0 { code |= 1; } else if s > 1.0 { code |= 2; }
                    if t < 0.0 { code |= 4; } else if t > 1.0 { code |= 8; }
                    code
                };
                for &(detail_tex, surf_idx) in &detail_batch {
                    let surf = &self.surfaces[surf_idx];
                    let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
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
                            let pos = wave_deformed_position_scaled(v, surf.wave_deform, frame.time_sec, frame.opts);
                            let dx = frame.camera.pos[0] - pos[0];
                            let dy = frame.camera.pos[1] - pos[1];
                            detail_mask_uv(dx.mul_add(inv_dist, 0.5), dy.mul_add(inv_dist, 0.5));
                            let uv = detail_uv(surf, v, pos, frame.camera.pos);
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
    }}

    pub(super) unsafe fn render_fog_volumes(&self, frame: &RenderFrame<'_>) { unsafe {
    // BSP SFog volume overlay pass (FogN52, FogN02, FogLavaGreen01, etc.).
    if frame.opts.show_fog {
        glDisable(GL_TEXTURE_2D);
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        glDepthFunc(GL_EQUAL);
        glDepthMask(0);
        for &index in &self.fog_equal {
            let surf = &self.surfaces[index];
            if frame.is_hidden_layer(surf) { continue; }
            if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                continue;
            }
            let Some(fog) = surf.fog else { continue };
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            draw_surface_fog_pass(
                surf,
                fog,
                &lod_indices,
                frame.camera.pos,
                frame.cam_forward,
                self.fog_texture,
                frame.opts.two_part_fog,
                frame.opts.fog_quality_high,
                frame.material_time,
            );
        }
        glEnable(GL_TEXTURE_2D);
        glDepthFunc(GL_LEQUAL);
        glDepthMask(1);
        glDisable(GL_BLEND);
    }

    }}

    pub(super) unsafe fn render_fog_only_volumes(&self, frame: &RenderFrame<'_>) { unsafe {
    // Standalone FogOnly brush faces (Sort = 12, after opaque pickups/actors/dlights):
    // in RendOGL LoadBspSurfaces (0x20010d30) + BeginEffectorRenderBuffersWithLightmap
    // (0x2006fbc0) these have 0 base layers and render only the appended fog pass.
    if frame.opts.show_fog && !self.fog_only.is_empty() {
        glDisable(GL_TEXTURE_2D);
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        glDepthFunc(GL_LEQUAL);
        glDepthMask(0);
        for &index in &self.fog_only {
            let surf = &self.surfaces[index];
            if frame.is_hidden_layer(surf) { continue; }
            let Some(fog) = surf.fog else { continue };
            apply_cull_mode(surf.cull_mode);
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            draw_surface_fog_pass(
                surf,
                fog,
                &lod_indices,
                frame.camera.pos,
                frame.cam_forward,
                self.fog_texture,
                frame.opts.two_part_fog,
                frame.opts.fog_quality_high,
                frame.material_time,
            );
        }
        glEnable(GL_TEXTURE_2D);
        glDepthFunc(GL_LEQUAL);
        glDepthMask(1);
        glDisable(GL_BLEND);
    }

    }}

    pub(super) unsafe fn render_dynamic_lights(&self, frame: &RenderFrame<'_>, dlights: &[([f32; 3], f32, [f32; 3])]) { unsafe {
    // Dynamic lights attached to active effect objects (`dwEffects & 0x100` in ShineEng 0x1000ec40)
    // and carried CTF flags (`ClientEmitPlayerFlagTrailEffects` 0x1000efe0), matching
    // RenderDynamicLightPassesForCurrentMesh (0x20073200) 0x100023: GL_DST_COLOR, GL_ONE + dlight spot texture.
    if frame.opts.dynamic_lights && !dlights.is_empty() && self.dlight_spot_texture != 0 {
        {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, self.dlight_spot_texture);
            glEnable(GL_BLEND);
            glBlendFunc(GL_DST_COLOR, GL_ONE);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            for &(lpos, lrad, lcol) in dlights {
                if lrad <= 0.0 {
                    continue;
                }
                let inv_rad = (1.0_f64 / f64::from(lrad)) as f32;
                let col255 = [lcol[0] * 255.0, lcol[1] * 255.0, lcol[2] * 255.0];
                let lpos_leaf = self.raw_point_leaf(lpos);
                for &surf_idx in &self.opaque_surfaces {
                    let surf = &self.surfaces[surf_idx];
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        || frame.is_hidden_layer(surf)
                    {
                        continue;
                    }
                    if lpos[0] + lrad < surf.bounds_min[0] || lpos[0] - lrad > surf.bounds_max[0]
                        || lpos[1] + lrad < surf.bounds_min[1] || lpos[1] - lrad > surf.bounds_max[1]
                        || lpos[2] + lrad < surf.bounds_min[2] || lpos[2] - lrad > surf.bounds_max[2]
                        || (lpos_leaf.is_some()
                            && !self.point_visible_from_raw_leaf(lpos_leaf, frame.camera.pos, frame.opts.portals)
                            && !self.point_visible_from_raw_leaf(lpos_leaf, surf.center, frame.opts.portals))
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
                        local_lpos = rot.local_point(local_lpos, frame.time_sec);
                    }
                    let has_xform = lift.is_some() || rot.is_some();
                    if has_xform {
                        glPushMatrix();
                        if let Some(lift) = lift {
                            let [x, y, z] = lift.displacement();
                            glTranslatef(x, y, z);
                        }
                        if let Some(rot) = rot {
                            glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                            glRotatef(rot.angle(frame.time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                        }
                    }
                    let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
                    glBegin(GL_TRIANGLES);
                    for tri in lod_indices.chunks_exact(3) {
                        let vs = [
                            &surf.vertices[tri[0] as usize],
                            &surf.vertices[tri[1] as usize],
                            &surf.vertices[tri[2] as usize],
                        ];
                        let mut out_mask = 0x0fu8;
                        let mut uvs = [[0.0f32; 2]; 3];
                        let mut z_attens = [0.0f64; 3];
                        for (i, v) in vs.iter().enumerate() {
                            // RenderDynamicLightPassesForCurrentMesh (0x20073200):
                            // keep dx on x87 f64, spill dy to f32 before scaling, and keep z_atten in f64.
                            let u = ((f64::from(local_lpos[0]) - f64::from(v.position[0]))
                                * f64::from(inv_rad)
                                + 0.5_f64) as f32;
                            let dy = local_lpos[1] - v.position[1];
                            let vt = (f64::from(dy) * f64::from(inv_rad) + 0.5_f64) as f32;
                            uvs[i] = [u, vt];
                            let mut mask = 0u8;
                            if u < 0.0 { mask |= 1; } else if u > 1.0 { mask |= 2; }
                            if vt < 0.0 { mask |= 4; } else if vt > 1.0 { mask |= 8; }
                            out_mask &= mask;
                            let dz = (local_lpos[2] - v.position[2]).abs();
                            z_attens[i] = if dz > lrad {
                                0.0
                            } else if f64::from(dz) >= f64::from(lrad) * 0.5 {
                                let t = (f64::from(lrad) - f64::from(dz)) * f64::from(inv_rad);
                                t + t
                            } else {
                                1.0
                            };
                        }
                        if out_mask != 0 {
                            continue;
                        }
                        for ((v, uv), a) in vs.into_iter().zip(uvs).zip(z_attens) {
                            // RenderDynamicLightPassesForCurrentMesh (0x20073200): IEEE round-to-nearest-even (+ 4.5036e15).
                            let r = (f64::from(col255[0]) * a).round_ties_even().clamp(0.0, 255.0) as f32 * (1.0 / 255.0);
                            let g = (f64::from(col255[1]) * a).round_ties_even().clamp(0.0, 255.0) as f32 * (1.0 / 255.0);
                            let b = (f64::from(col255[2]) * a).round_ties_even().clamp(0.0, 255.0) as f32 * (1.0 / 255.0);
                            glColor4f(r, g, b, 1.0);
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                        }
                    }
                    glEnd();
                    if has_xform {
                        glPopMatrix();
                    }
                }
            }
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
    }

    if frame.opts.smooth_dlights && frame.opts.dynamic_lights && !dlights.is_empty() {
        // DrawDynamicLightDebugMarker (0x20056280) / RenderViewAndCollectVisibleScene (0x20057135):
        // 16-segment additive GL_TRIANGLE_FAN glow facing camera.
        let (fwd, right, up) = (frame.cam_forward, frame.cam_right, frame.cam_up);
        glDisable(GL_TEXTURE_2D);
        glEnable(GL_BLEND);
        glBlendFunc(GL_ONE, GL_ONE);
        glDepthMask(0);
        for &(lpos, lrad, lcol) in dlights {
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

    }}

    pub(super) unsafe fn render_translucent_surfaces(&self, frame: &RenderFrame<'_>, view: &[f32; 16], order: WorldOrder) -> (bool, Vec<usize>, Vec<[f32; 3]>) { unsafe {
    // Pass 4: Sort translucent and additive surfaces by their
    // transformed center in eye space. Intersections remain approximate.
    let mut translucent = Vec::with_capacity(self.translucent_surfaces.len());
    let mut late_detail = Vec::new();
    for &surf_idx in &self.translucent_surfaces {
        let surf = &self.surfaces[surf_idx];
        if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
            continue;
        }
        if !frame.opts.draw_curves && surf.patch_source.is_some() {
            continue;
        }
        if !frame.is_pvs_visible(surf_idx, surf) {
            continue;
        }
        // Keep procedural updates in depth order. Legacy liquid layers
        // depend on fixed-function state from the preceding draws.
        let skip_draw = frame.is_hidden_layer(surf);
        let texture_id = surf.texture_at(frame.material_time);
        if skip_draw && !self.is_procedural_texture(texture_id) {
            continue;
        }
        let depth = surface_eye_depth(surf.center,
            surf.rotator.and_then(|i| self.rotators.get(i)),
            surf.mover.and_then(|i| self.lifts.get(i)), frame.time_sec, view);
        if !skip_draw && frame.opts.detail_textures && surf.detail_texture_id != 0
            && surf.tesla_layers.is_some_and(|layers| layers.base_opaque.is_some())
        {
            late_detail.push(surf_idx);
        }
        translucent.push((depth, (surf, texture_id, skip_draw && frame.modern_single_pass_lm)));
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
    // Draw Sort = 6 shared_lava_source surfaces (e.g. ScrollN02) before
    // running deferred water::lava01 binds so they sample the prior frame's
    // texture (RendOGL 0x20074ca0). Non-lava01 water procedures already ran in
    // bind_visible_procedures before opaque PoolN01 and mirror passes.
    let defer_after_lava = self.deferred_water_binds.borrow().is_some()
        && translucent.iter().any(|(_, (s, _, _))| s.shared_lava_source);
    if !defer_after_lava {
        self.bind_deferred_water(frame, true);
    }
    sort_back_to_front(&mut translucent);
    let waves = self.world_effects.borrow().iter().any(|e| matches!(e, MovingWorldEffect::ShockWave(_)));
    if waves || self.live_spark_rng.borrow().is_some() && self.water_procedures.borrow().iter()
        .any(|(id,_)| translucent.iter().any(|(_, (s,t,_))| t == id && !frame.is_hidden_layer(s))) {
        let ranks = self.water_order(&order, frame.opts);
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
    glDisable(GL_ALPHA_TEST);
    glEnable(GL_BLEND);
    glDepthMask(0);
    let mut deferred_ran = !defer_after_lava;
    if defer_after_lava {
        let mut lava_first = Vec::new();
        let mut rest = Vec::with_capacity(translucent.len());
        for item in translucent {
            if item.1.0.shared_lava_source {
                lava_first.push(item);
            } else {
                rest.push(item);
            }
        }
        lava_first.extend(rest);
        translucent = lava_first;
    }
    for (_, (surf, texture_id, skip_draw)) in translucent {
        if defer_after_lava && !deferred_ran && !surf.shared_lava_source {
            self.bind_deferred_water(frame, true);
            deferred_ran = true;
        }
        if skip_draw {
            self.advance_surface_procedural_texture(surf, texture_id, frame.pvs_src, frame.time_sec, frame.opts);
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
        if surf.shared_lava_source && !self.lava_source_updated.get() {
            glDisable(GL_TEXTURE_2D);
        } else if texture_id != 0 && !frame.opts.no_bind_textures {
            self.advance_surface_procedural_texture(surf, texture_id, frame.pvs_src, frame.time_sec, frame.opts);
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
            glRotatef(rot.angle(frame.time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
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
            } else if layers.use_lightmap_env && frame.lightmaps && surf.lightmap_id != 0 {
                // tesla0's first layer modulates the scene behind this
                // additive plane using an environment-mapped lightmap.
                let mut eye = frame.camera.pos;
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    for i in 0..3 { eye[i] -= lift.displacement()[i]; }
                }
                if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                    eye = rot.local_point(eye, frame.time_sec);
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
                let brightness = tesla_brightness(layer, frame.material_time);
                glColor4f(brightness, brightness, brightness, 1.0);
                glBegin(GL_TRIANGLES);
                for &idx in &surf.indices {
                    let v = &surf.vertices[idx as usize];
                    let uv = tesla_uv(v.texture_uv, v.position, layer, frame.material_time);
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
            let tc = LayerUv::prepare(&surf.tc_mods, frame.material_time);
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
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            self.draw_additive_env_layers(surf, &lod_indices, frame.camera.pos, frame.time_sec, frame.material_time);
        } else {
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            draw_surface_animated_base(surf, &lod_indices, frame.camera.pos, surf.rotator.and_then(|i| self.rotators.get(i)), frame.time_sec, frame.opts, None);
        }
        if surf.depth_write && surf.tesla_layers.is_none() {
            glDepthMask(0);
        }
        if !surf.extra_wall_layers.is_empty() {
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            draw_extra_wall_layers(
                surf,
                &lod_indices,
                frame.camera.pos,
                surf.rotator.and_then(|i| self.rotators.get(i)),
                frame.time_sec,
                frame.opts,
            );
        }
        if frame.opts.show_fog
            // Textured fog is not appended to the additive Tesla batch.
            // Its depth-writing base replaces the fogged wall behind it.
            && (frame.opts.fog_quality_high || surf.tesla_layers.is_none())
            && let Some(fog) = surf.fog
            && surf.mover.is_none()
            && surf.rotator.is_none()
        {
            let lod_indices = surface_lod_indices(surf, frame.camera.pos, frame.cam_forward, frame.curve_lod_bias);
            glDisable(GL_TEXTURE_2D);
            draw_surface_fog_pass(
                surf,
                fog,
                &lod_indices,
                frame.camera.pos,
                frame.cam_forward,
                self.fog_texture,
                frame.opts.two_part_fog,
                frame.opts.fog_quality_high,
                frame.material_time,
            );
            glEnable(GL_TEXTURE_2D);
        }
        glPopMatrix();
    }
        if defer_after_lava && !deferred_ran {
            self.bind_deferred_water(frame, true);
        }
        if !late_detail.is_empty() {
            self.render_detail_textures(frame, &late_detail);
            glEnable(GL_BLEND);
            glDepthMask(0);
        }
        (waves, order.wave_order, order.wave_normals)
    }}
}

#[cfg(test)]
mod dlight_math_tests {
    #[test]
    fn dlight_uv_matches_x87_precision() {
        let lrad = 200.0_f32;
        let inv_rad = (1.0_f64 / f64::from(lrad)) as f32;
        let lx = -3306.3046875_f32;
        let vx = -3432.0_f32;
        let u_x87 = ((f64::from(lx) - f64::from(vx)) * f64::from(inv_rad) + 0.5_f64) as f32;
        let u_f32 = (lx - vx) * inv_rad + 0.5_f32;
        assert_eq!(u_x87, 1.128_476_5_f32);
        assert_eq!(u_f32, 1.128_476_6_f32);
    }
}
