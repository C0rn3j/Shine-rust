//! Procedural texture updates and animated lightmap atlas compositing.

use std::collections::HashMap;
use std::os::raw::c_int;

use crate::renderer::formats::lightmap::{self, SIDE as LIGHTMAP_SIDE};

use super::super::gl::*;
use super::super::loader::light_style_rgb;
use super::super::types::*;
use super::super::*;
use super::math::aabb_outside_frustum;
use super::RenderFrame;

impl LoadedMap {
    pub(super) fn is_procedural_texture(&self, tex_id: u32) -> bool {
        tex_id != 0 && self.procedural_texture_ids.binary_search(&tex_id).is_ok()
    }

    pub(super) fn advance_surface_procedural_texture(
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
    pub(super) fn advance_procedural_texture_by_id(&self, tex_id: u32, time_sec: f32) {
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


    pub(super) fn update_animated_lightmaps(
        &self,
        time_sec: f32,
        opts: &RenderOptions,
        frustum_planes: &[[f32; 4]; 4],
        lightstyle_tick: i64,
    ) {
        let style_enabled = [opts.light_styles, opts.flare_light_styles];
        if style_enabled != self.last_light_styles_opt.replace(style_enabled) {
            self.lightmaps_dirty.set(true);
        }
        if style_enabled.contains(&true) && lightstyle_tick != self.last_lightstyle_tick.get() {
            self.last_lightstyle_tick.set(lightstyle_tick);
            if self.style_atlases.is_some() {
                let has_fading_flare = opts.flare_light_styles && self.flare_surfaces.iter().any(|&idx| {
                    self.surfaces[idx].flare.as_ref().is_some_and(|flare| {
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
        // Environment coordinates can sample other faces' rectangles in the
        // same atlas. Keep an unseen animated rectangle at its base pixels
        // and retain its last submitted style when it leaves the view.
        for &(face, placement) in &self.animated_style_faces {
            let surf = &self.surfaces[face];
            if !opts.no_cull && surf.mover.is_none() && surf.rotator.is_none()
                && surf.wave_deform.is_none()
                && aabb_outside_frustum(frustum_planes, surf.bounds_min, surf.bounds_max) {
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
                for &idx in &self.flare_surfaces {
                    if let Some(flare) = &self.surfaces[idx].flare {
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
    }

    pub(super) fn advance_live_procedures(&self, frame: &RenderFrame<'_>) {

    // A visible leaf may submit a spark face outside the view. Its RNG
    // draws still affect the next face. Approximate renderer registration
    // order by reverse declaration order within the shared script.
    if self.live_spark_rng.borrow().is_some() && frame.opts.tex_procedures && !frame.opts.no_bind_textures {
        let mut ids = Vec::new();
        for (i, textures) in &self.procedure_leaves {
            let leaf = &self.collision.leaves[*i];
            if let (Some((cluster, area)), Some(vis)) = (frame.pvs_src, self.visibility.as_ref())
                && (!vis.is_visible(cluster, leaf.cluster)
                    || frame.opts.portals && !self.area_portals.areas_connected(area, leaf.area)) {
                continue;
            }
            if !frame.opts.no_cull && aabb_outside_frustum(&frame.frustum_planes,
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
            for (t, clock) in [(frame.time_sec - 0.1, frame.material_time - 0.8),
                (frame.time_sec - 0.05, frame.material_time - 0.4), (frame.time_sec, frame.material_time)]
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
    }
}
