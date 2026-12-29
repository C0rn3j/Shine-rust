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

impl RenderFrame<'_> {
    pub(super) fn procedure_planes(&self) -> [[f32; 4]; 4] {
        // 20048dd0 truncates the rotation of each side plane to whole degrees.
        let rounded = |angle: f32| 180.0 - 2.0 * ((180.0 - angle) * 0.5).trunc();
        let vfov = rounded(self.fov);
        let hfov = rounded(2.0 * ((self.fov * 0.5).to_radians().tan() * self.aspect as f32).atan().to_degrees());
        let ratio = (hfov * 0.5).to_radians().tan() / (vfov * 0.5).to_radians().tan();
        super::math::frustum_planes_world(self.eff_cam_pos, self.camera.yaw_deg,
            self.eff_pitch_deg, self.eff_roll_deg, vfov, ratio)
    }
}

fn curve_outside_view(planes: &[[f32; 4]; 4], lo: [f32; 3], hi: [f32; 3], radius: f32) -> bool {
    // QueueCurveRenderElement (20029d00) tests a sphere, then the box.
    // 20048fd0 keeps its "any corner inside" flag across planes, so only
    // the first OG plane (Native's second horizontal plane) can reject it.
    if planes.iter().any(|p| {
        (0..3).map(|j| p[j] * (lo[j] + hi[j]) * 0.5).sum::<f32>() + radius < p[3]
    }) {
        return true;
    }
    let p = planes[1];
    (0..3).map(|j| p[j] * if p[j] >= 0.0 { hi[j] } else { lo[j] }).sum::<f32>() <= p[3]
}

#[test]
fn curve_box_rejection_preserves_original_plane_order() {
    let mut planes = [[0.0, 1.0, 0.0, 0.0]; 4];
    planes[0] = [1.0, 0.0, 0.0, 0.0];
    let outside = |p: &[[f32; 4]; 4]| curve_outside_view(p, [-2., 1., -2.], [-1., 2., 2.], 2.13);
    assert!(!outside(&planes));
    planes.swap(0, 1);
    assert!(outside(&planes));
}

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
        if !opts.tex_procedures || opts.no_bind_textures || surf.shared_lava_source || !self.is_procedural_texture(texture_id) {
            return;
        }
        if self.demo_procedures && self.inline_procedures.iter().any(|p| p.id == texture_id) { return; }
        if self.demo_procedures && self.world_procedure_ids.binary_search(&texture_id).is_ok() {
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
                let is_lava = procedure.name.eq_ignore_ascii_case("water::lava01");
                if let Some(pixels) = procedure.advance(time_sec) {
                    if is_lava {
                        self.lava_source_updated.set(true);
                    }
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

    pub(crate) fn begin_demo_procedures(&mut self) {
        // Only world faces are scheduled by BSP traversal. Inline models
        // can occur in a zero-volume placeholder leaf and bind on draw.
        self.world_procedure_ids = self.procedure_leaves.iter().filter(|(i,_)| {
            let leaf = &self.collision.leaves[*i];
            leaf.bounds_min != leaf.bounds_max
        }).flat_map(|(_,ids)| ids.iter().copied()).collect();
        self.world_procedure_ids.sort_unstable();
        self.world_procedure_ids.dedup();
        self.begin_live_procedures();
        self.demo_procedures = true;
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
        self.deferred_water_binds.borrow_mut().take();
        if self.live_spark_rng.borrow().is_none() || !frame.opts.tex_procedures || frame.opts.no_bind_textures { return; }
        let planes = frame.procedure_planes();
        if self.live_spark_start.replace(false) {
            if self.demo_procedures {
                // The loading views share a material timestamp, so they consume
                // one simulation step at the unresolved map spawn.
                let load_planes = super::math::frustum_planes_world(self.load_view,
                    self.spawn_yaw - 90., 0., 0., frame.fov, frame.aspect as f32);
                self.bind_visible_procedures(frame, self.pvs_source_leaf(self.load_view), &load_planes,
                    &[(frame.time_sec, crate::engine::demo::LOAD_MATERIAL_TIME as f32)], self.load_view, false);
            } else {
                // Two level-start renders each saturate the schedule on the main view
                // before any portal pre-bind executes (OG Render frame 1..28).
                self.bind_visible_procedures(frame, frame.pvs_src, &planes,
                    &[(frame.time_sec - 0.1, frame.material_time - 0.8),
                      (frame.time_sec - 0.05, frame.material_time - 0.4)],
                    frame.eff_cam_pos, false);
            }
        }
        let step = [(frame.time_sec, frame.material_time)];
        let mut handled_portal = false;
        if self.demo_procedures && frame.opts.portals {
            for &idx in &self.portal_surfaces {
                let mirror = &self.surfaces[idx];
                let Some(rot) = mirror.rotator.and_then(|i| self.rotators.get(i)) else { continue };
                if !self.demo_brush_models.contains(&rot.submodel) { continue; }
                let Some(v) = mirror.vertices.first() else {continue};
                let n = rot.rotate_vector(v.normal, frame.time_sec, false);
                let p = rot.transform_point(v.position, frame.time_sec);
                let eye = frame.eff_cam_pos;
                let d = dot3(n, eye) - dot3(n, p);
                if d <= 0.1 { continue; }
                let Some(&radius) = self.brush_radii.get(rot.submodel) else { continue };
                // The renderer queues the entire rotating brush before testing
                // individual faces. Its child view binds before the main view.
                if !frame.opts.no_cull && aabb_outside_frustum(&planes,
                    rot.origin.map(|x| x - radius), rot.origin.map(|x| x + radius)) { continue; }
                let reflected = std::array::from_fn(|j| eye[j] - 2. * d * n[j]);
                let vis = std::array::from_fn(|j| eye[j] - 0.998 * d * n[j]);
                let child = super::math::reflect_frustum_planes(&planes,n,reflected);
                // PVS is sampled just on the viewer's side of the mirror.
                let pvs = if frame.opts.no_vis { None } else { self.pvs_source_leaf(vis) };
                self.bind_visible_procedures(frame, pvs, &child, &step, reflected, false);
                self.bind_inline_procedures(frame,&child);
                if !frame.opts.no_mesh_model && frame.opts.third_person_player_damage_levels != [0; 8]
                    && let Some((origin,yaw,_,_)) = frame.opts.mirror_player
                    && let Some(model) = self.mirror_model()
                    && model.is_robotic
                    && let Some(skin) = &model.model.mesh.skeleton
                    && let Some((_,matrices)) = super::pose_bot_model_stateful(model, &self.local_player_anim.borrow())
                    && let Some(entity) = crate::frontend::map_view::view_weapon::weapon_entity_matrix(origin,[0.,yaw+90.,0.])
                {
                    let levels = frame.opts.third_person_player_damage_levels;
                    if matrices.iter().zip(&skin.bone_bounds).any(|(m,bounds)| {
                        let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(&entity,m);
                        super::math::bone_visible(&child,&world,bounds)
                    }) {
                        for level in [1,2] {
                            if levels.contains(&level) {
                                self.advance_procedural_texture_by_id(self.impact_anims.robot_damage_overlay[level as usize-1],frame.material_time);
                            }
                        }
                    }
                }
                handled_portal = true;
                break;
            }
        }
        if !handled_portal && frame.opts.portals {
            let eye = frame.eff_cam_pos;
            for &idx in &self.portal_surfaces {
                let mirror = &self.surfaces[idx];
                if mirror.rotator.is_some() { continue; }
                let Some(pc) = mirror.portal_camera.as_ref() else { continue };
                let Some(v) = mirror.vertices.first() else { continue };
                let n = v.normal;
                let d = dot3(n, eye) - dot3(n, v.position);
                if d <= 0.1 { continue; }
                let pvs_probe = [mirror.center[0] + n[0], mirror.center[1] + n[1], mirror.center[2] + n[2]];
                if !frame.opts.no_vis
                    && !self.point_visible_from_raw_leaf(frame.pvs_src, pvs_probe, frame.opts.portals)
                {
                    continue;
                }
                if !frame.opts.no_cull && aabb_outside_frustum(&planes, mirror.bounds_min, mirror.bounds_max) {
                    continue;
                }
                // SpawnMiscPortalEntity (0x1011e500) schedules ResolveTargetPortalDestination
                // (0x1011e430) at level.time + 0.1 (1.10s); before then origin/angles remain zero.
                let (target_origin, target_angles, rotate_speed) =
                    if !self.demo_procedures && frame.time_sec < 1.125 {
                        ([0.0; 3], [0.0; 3], 0.0)
                    } else {
                        (pc.target_origin, pc.target_angles, pc.rotate_speed)
                    };
                let (fwd, mut right, mut up) =
                    super::super::render_surfaces::portal_angles_to_basis(target_angles);
                if rotate_speed != 0.0 {
                    let ang = (rotate_speed * frame.time_sec).to_radians();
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
                let (src_u, src_v) = super::super::render_surfaces::build_perp_basis(n);
                let dst_z = [-fwd[0], -fwd[1], -fwd[2]];
                let map_vec = |vec: [f32; 3]| -> [f32; 3] {
                    let u = dot3(vec, src_u);
                    let v = dot3(vec, src_v);
                    let w = dot3(vec, n);
                    std::array::from_fn(|k| u * right[k] + v * up[k] + w * dst_z[k])
                };
                let rel = std::array::from_fn(|k| eye[k] - mirror.center[k]);
                let mapped_rel = map_vec(rel);
                let child_eye = std::array::from_fn(|k| target_origin[k] + mapped_rel[k]);
                let child_planes = std::array::from_fn(|pi| {
                    let cn = map_vec([planes[pi][0], planes[pi][1], planes[pi][2]]);
                    [cn[0], cn[1], cn[2], dot3(cn, child_eye)]
                });
                let child_pvs = if frame.opts.no_vis { None } else { self.pvs_source_leaf(target_origin) };
                self.bind_visible_procedures(frame, child_pvs, &child_planes, &step, child_eye, false);
                break;
            }
        }
        self.bind_visible_procedures(frame, frame.pvs_src, &planes, &step, frame.eff_cam_pos, true);
        self.bind_inline_procedures(frame,&planes);
    }

    /// Runs deferred main-view `water::lava01` procedure binds after `Sort = 6`
    /// `shared_lava_source` surfaces (e.g. `ScrollN02`) so they sample the prior
    /// frame's texture (`RendOGL` `0x20074ca0`). Non-`lava01` water procedures run
    /// immediately in `bind_visible_procedures` so opaque `PoolN01` and mirror
    /// passes see the current frame's textures.
    pub(super) fn bind_deferred_water(&self, frame: &RenderFrame<'_>, lava_only: bool) {
        let Some((water_entries, clock)) = self.deferred_water_binds.borrow_mut().take() else { return; };
        if !frame.opts.tex_procedures || frame.opts.no_bind_textures { return; }
        let mut rng = self.live_spark_rng.borrow_mut();
        let Some(rng) = rng.as_mut() else { return; };
        self.bind_water_procedures_filtered(&water_entries, clock, rng, false, Some(lava_only));
    }

    fn bind_water_procedures(
        &self,
        water_entries: &[(u32, u32)],
        clock: f32,
        rng: &mut crate::renderer::fire::ProcedureRandom,
        opaque: bool,
    ) {
        self.bind_water_procedures_filtered(water_entries, clock, rng, opaque, None);
    }

    pub(super) fn bind_water_procedures_filtered(
        &self,
        water_entries: &[(u32, u32)],
        clock: f32,
        rng: &mut crate::renderer::fire::ProcedureRandom,
        opaque: bool,
        lava_filter: Option<bool>,
    ) {
        if water_entries.is_empty() { return; }
        let mut waters = self.water_procedures.borrow_mut();
        let mut group_order: Vec<(u32, std::ops::Range<usize>)> = Vec::new();
        let mut start = 0usize;
        while start < waters.len() {
            let mut end = start + 1;
            while end < waters.len() && waters[end].1.name == waters[start].1.name {
                end += 1;
            }
            let is_lava = waters[start].1.name.eq_ignore_ascii_case("water::lava01");
            if waters[start].1.name.ends_with("pattern01") == opaque
                && lava_filter.is_none_or(|want| want == is_lava)
            {
                let min_rank = water_entries
                    .iter()
                    .find(|(_, tid)| waters[start..end].iter().any(|(id, _)| id == tid))
                    .map(|(r, _)| *r);
                if let Some(min_rank) = min_rank {
                    group_order.push((min_rank, start..end));
                }
            }
            start = end;
        }
        group_order.sort_by_key(|(r, _)| *r);
        for (_, range) in group_order {
            let group = &mut waters[range];
            let ((primary_id, primary), rest) = group.split_first_mut().unwrap();
            let (w, h) = (primary.width() as c_int, primary.height() as c_int);
            let is_lava = primary.name.eq_ignore_ascii_case("water::lava01");
            let upload = |tex, pixels: &[[u8; 4]]| unsafe {
                glBindTexture(GL_TEXTURE_2D, tex);
                glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
            };
            // Persist last_tex_id across passes on the procedure (0x200032f0 + 0x200034a0)
            // so binding the same texture handle at the same clock is a no-op.
            for &(_, tex_id) in water_entries {
                let which = if tex_id == *primary_id {
                    None
                } else if let Some(idx) = rest.iter().position(|(id, _)| *id == tex_id) {
                    Some(idx)
                } else {
                    continue;
                };
                if !primary.bind_live_for_texture(clock, tex_id, rng) {
                    continue;
                }
                if is_lava {
                    self.lava_source_updated.set(true);
                }
                match which {
                    None => upload(*primary_id, primary.warp_live(None)),
                    Some(idx) => {
                        let (id, source) = &mut rest[idx];
                        upload(*id, primary.warp_live(Some(source)));
                    }
                }
            }
        }
    }

    fn bind_inline_procedures(&self, frame: &RenderFrame<'_>, planes: &[[f32;4];4]) {
        if self.demo_procedures {
            for p in &self.inline_procedures {
                if let Some(t) = p.translation {
                    let lo = std::array::from_fn(|i| p.lo[i] + t[i]);
                    let hi = std::array::from_fn(|i| p.hi[i] + t[i]);
                    if frame.opts.no_cull || !aabb_outside_frustum(planes, lo, hi) {
                        self.advance_procedural_texture_by_id(p.id, frame.material_time);
                    }
                }
            }
        }
    }

    fn bind_visible_procedures(&self, frame: &RenderFrame<'_>, pvs: Option<(i32,i32)>, planes: &[[f32;4];4], steps: &[(f32, f32)], eye: [f32;3], defer_water: bool) {

        // A visible leaf may submit a spark face outside the view. Its RNG
        // draws still affect the next face. Use the first registered variant.
        let mut ids = Vec::new();
        let mut ranks = HashMap::new();
        let mut water_entries: Vec<(u32, u32)> = Vec::new();
        for (i, textures) in &self.procedure_leaves {
            let leaf = &self.collision.leaves[*i];
            if leaf.bounds_min == leaf.bounds_max { continue; }
            if let (Some((cluster, area)), Some(vis)) = (pvs, self.visibility.as_ref())
                && (!vis.is_visible(cluster, leaf.cluster)
                    || frame.opts.portals && !self.area_portals.areas_connected(area, leaf.area)) {
                continue;
            }
            if !frame.opts.no_cull && aabb_outside_frustum(planes,
                leaf.bounds_min.map(|x| x as f32), leaf.bounds_max.map(|x| x as f32)) { continue; }
            let start = leaf.first_leaf_face as usize;
            for &(idx, rank, _, _) in &self.queue_faces[start..start + leaf.leaf_face_count as usize] {
                if let Some(s) = self.surfaces.get(idx) && textures.contains(&s.texture_id) {
                    let Some(v) = s.vertices.first() else {continue};
                    let d: f32 = (0..3).map(|j|(eye[j]-v.position[j])*v.normal[j]).sum();
                    if let Some(patch) = &s.patch_source {
                        if !frame.opts.no_cull && curve_outside_view(planes, s.bounds_min, s.bounds_max, patch.radius) {
                            continue;
                        }
                    } else if (s.cull_mode == 0 && d < -8.) || (s.cull_mode == 1 && d > 8.) {continue}
                    ids.push(s.texture_id);
                    ranks.entry(s.texture_id).and_modify(|r: &mut u32| *r = (*r).min(rank)).or_insert(rank);
                    water_entries.push((rank, s.texture_id));
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        water_entries.sort_unstable();
        water_entries.dedup();
        if !ids.is_empty() {
            let mut fires = self.spark_procedures.borrow_mut();
            let mut visible: Vec<_> = fires.iter_mut().filter(|(id, _)| ids.contains(id)).collect();
            visible.sort_by_key(|(id, _)| ranks.get(id).copied().unwrap_or(u32::MAX));
            let mut rng = self.live_spark_rng.borrow_mut();
            let rng = rng.as_mut().unwrap();
            for (step_idx, &(t, clock)) in steps.iter().enumerate() {
                let t = if self.demo_procedures {clock} else {t};
                self.bind_water_procedures(&water_entries, clock, rng, true);
                let mut owners: HashMap<usize, usize> = HashMap::new();
                for i in 0..visible.len() {
                    let script_order = visible[i].1.script_order;
                    if let Some(&owner_idx) = owners.get(&script_order) {
                        let (left, right) = visible.split_at_mut(i);
                        let (tex, other) = &mut right[0];
                        let w = other.width() as c_int;
                        let h = other.height() as c_int;
                        if let Some(pixels) = other.apply_shared_indices(&left[owner_idx].1) {
                            unsafe {
                                glBindTexture(GL_TEXTURE_2D, *tex);
                                glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                                    GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                            }
                        }
                    } else {
                        owners.insert(script_order, i);
                        let (id, fire) = &mut visible[i];
                        let w = fire.width() as c_int;
                        let h = fire.height() as c_int;
                        if let Some(pixels) = fire.advance_live(t, rng) {
                            unsafe {
                                glBindTexture(GL_TEXTURE_2D, *id);
                                glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                                    GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                            }
                        }
                    }
                }
                if defer_water && step_idx + 1 == steps.len() {
                    self.bind_water_procedures_filtered(&water_entries, clock, rng, false, Some(false));
                    *self.deferred_water_binds.borrow_mut() = Some((water_entries, clock));
                    break;
                }
                self.bind_water_procedures(&water_entries, clock, rng, false);
            }
        }
    }
}
