//! World renderer orchestrator and submodule re-exports.

use std::collections::HashMap;
use std::os::raw::c_int;

use super::gl::*;
use super::render_portals::PortalRenderCtx;
use super::types::*;
use super::*;

#[path = "wall_occlusion.rs"]
mod wall_occlusion;
#[path = "water_order.rs"]
mod water_order;

mod actors;
mod effects;
mod math;
mod procedures;
mod shadows;
mod viewmodel;
mod world;

pub(super) use wall_occlusion::WallOccluders;
#[cfg(test)]
pub(super) use shadows::{clamp_shadow_light_dir, collect_stencil_silhouette_edges};
pub(super) use shadows::{draw_stencil_shadow_volume_geometry, StencilShadowVolume};
pub(super) use math::{
    aabb_behind_clip_plane, aabb_outside_frustum, bone_visible, frustum_planes_world,
    reflect_frustum_planes,
};
#[cfg(test)]
pub(super) use math::sphere_map_entity_axis_uv;
pub(super) use actors::{draw_lit_mesh, draw_reflected_bones, draw_smd_triangles, pose_bot_model, pose_bot_model_stateful};

// Exact SLV Z-up to GL Y-up basis. A trig rotation leaves
// a residual cosine that perturbs interpolated texcoords.
pub(super) const Z_UP_TO_Y_UP: [f32; 16] = [
    1.0, 0.0,  0.0, 0.0,
    0.0, 0.0, -1.0, 0.0,
    0.0, 1.0,  0.0, 0.0,
    0.0, 0.0,  0.0, 1.0,
];

/// Precomputed per-frame state shared across all rendering passes.
pub(super) struct RenderFrame<'a> {
    pub(super) camera: RenderCamera,
    pub(super) weapon: ViewWeaponFrame,
    pub(super) opts: &'a RenderOptions,
    pub(super) eff_cam_pos: [f32; 3],
    pub(super) cam_forward: [f32; 3],
    pub(super) cam_right: [f32; 3],
    pub(super) cam_up: [f32; 3],
    pub(super) model_basis: [[f32; 3]; 3],
    pub(super) captured_view: Option<[f32; 16]>,
    pub(super) aspect: f64,
    pub(super) fov: f32,
    pub(super) eff_pitch_deg: f32,
    pub(super) eff_roll_deg: f32,
    pub(super) frustum_planes: [[f32; 4]; 4],
    pub(super) far_limit: f64,
    pub(super) far_plane: [f64; 4],
    pub(super) walls: Option<WallOccluders>,
    pub(super) pvs_src: Option<(i32, i32)>,
    pub(super) raw_pvs_cam_leaf: Option<(i32, i32)>,
    pub(super) visible_world_surfaces: Option<Vec<bool>>,
    pub(super) time_sec: f32,
    pub(super) material_time: f32,
    pub(super) lightmaps: bool,
    pub(super) lightstyle_tick: i64,
    pub(super) curve_lod_bias: f32,
    pub(super) modern_single_pass_lm: bool,
}

impl RenderFrame<'_> {
    #[inline]
    pub(super) fn is_pvs_visible(&self, surf_idx: usize, surf: &LoadedSurface) -> bool {
        if !surf.is_world_leaf_surface {
            return true;
        }
        self.visible_world_surfaces
            .as_ref()
            .is_none_or(|vis| vis.get(surf_idx).copied().unwrap_or(true))
    }

    #[inline]
    pub(super) fn is_hidden(&self, surf: &LoadedSurface) -> bool {
        !self.opts.no_cull
            && surf.mover.is_none()
            && surf.rotator.is_none()
            && surf.wave_deform.is_none()
            && (aabb_behind_clip_plane(self.far_plane, surf.bounds_min, surf.bounds_max)
                || self.walls.as_ref().is_some_and(|w| w.hides(surf.bounds_min, surf.bounds_max)))
    }

    #[inline]
    pub(super) fn is_hidden_layer(&self, surf: &LoadedSurface) -> bool {
        self.is_hidden(surf)
            || (!self.opts.no_cull
                && surf.mover.is_none()
                && surf.rotator.is_none()
                && surf.wave_deform.is_none()
                && aabb_outside_frustum(&self.frustum_planes, surf.bounds_min, surf.bounds_max))
    }
}

impl LoadedMap {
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
        let raw_pvs_cam_leaf = if opts.no_vis { None } else { self.raw_point_leaf(pvs_cam_pos) };
        let visible_world_surfaces = if !opts.no_vis
            && let (Some((src_cluster, src_area)), Some(vis)) = (pvs_src, self.visibility.as_ref())
        {
            let mut mask = vec![false; self.surfaces.len()];
            for leaf in &self.collision.leaves {
                if leaf.cluster >= 0
                    && vis.is_visible(src_cluster, leaf.cluster)
                    && (!opts.portals || self.area_portals.areas_connected(src_area, leaf.area))
                    && let Ok(start) = usize::try_from(leaf.first_leaf_face)
                    && let Ok(count) = usize::try_from(leaf.leaf_face_count)
                    && let Some(faces) = self.queue_faces.get(start..start.saturating_add(count))
                {
                    for &(surf_idx, _, _, _) in faces {
                        if let Some(slot) = mask.get_mut(surf_idx) {
                            *slot = true;
                        }
                    }
                }
            }
            Some(mask)
        } else {
            None
        };
        // RendOGL 2054287c drives material layers independently of scene motion.
        let material_time = opts.material_time.unwrap_or(time_sec);
        let lightmaps = opts.lightmaps && !opts.full_bright;
        // ClientUpdateAnimatedColorTable (0x1000a890) advances lightstyles at 10.0 Hz.
        let lightstyle_tick = (time_sec * 10.0).trunc() as i64;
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
        self.update_animated_lightmaps(time_sec, &opts, &frustum_planes, lightstyle_tick);

        if !opts.draw_world || opts.no_draw {
            unsafe {
                glClearColor(0.0, 0.0, 0.0, 1.0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            }
            return;
        }

        let near = f64::from(opts.z_near.max(0.1));
        let far = f64::from(opts.z_far.max(opts.z_near + 1.0));
        // A horizontal zoom of 22 degrees projects to about 12.5 vertical at 16:9.
        let top = near * (f64::from(fov) * 0.5).to_radians().tan();
        // The original stores the viewport ratio as a float before projection.
        let right = top * if weapon.demo_time.is_some() { f64::from(aspect as f32) } else { aspect };
        let forward = camera_axes(yaw_deg, eff_pitch_deg).0;
        let far_limit = math::far_clip_limit(near, far);
        let far_plane = math::far_clip_plane(eff_cam_pos, forward, far_limit);
        let walls = if opts.no_cull {
            None
        } else {
            WallOccluders::find_in_candidates(
                &self.surfaces,
                &self.wall_occluder_candidates,
                eff_cam_pos,
                forward,
                near as f32,
                (near * near + right * right + top * top).sqrt() as f32,
                &frustum_planes,
            )
        };
        let (cam_forward, cam_right, cam_up) = camera_axes(yaw_deg, pitch_deg);
        let basis = weapon.view_axes.map(|[fwd, up]|
            [cross3(fwd, up), up, fwd.map(|v| -v)])
            .or_else(|| weapon.demo_time.map(|_| view_basis(yaw_deg + 90., eff_pitch_deg, eff_roll_deg)));
        let model_basis = basis.unwrap_or([cam_right, cam_up, cam_forward.map(|v| -v)]);
        let captured_view = basis.map(|axes| stored_view_matrix(axes, eff_cam_pos));
        let curve_lod_bias = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_lod_bias(self.world_detail);
        let frame = RenderFrame {
            camera,
            weapon,
            opts: &opts,
            eff_cam_pos,
            cam_forward,
            cam_right,
            cam_up,
            model_basis,
            captured_view,
            aspect,
            fov,
            eff_pitch_deg,
            eff_roll_deg,
            frustum_planes,
            far_limit,
            far_plane,
            walls,
            pvs_src,
            raw_pvs_cam_leaf,
            visible_world_surfaces,
            time_sec,
            material_time,
            lightmaps,
            lightstyle_tick,
            curve_lod_bias,
            modern_single_pass_lm: supports_single_pass_lightmaps(),
        };

        // A visible leaf may submit a spark face outside the view. Its RNG
        // draws still affect the next face. Approximate renderer registration
        // order by reverse declaration order within the shared script.
        self.step_local_player_anim(time_sec, &opts);
        self.advance_live_procedures(&frame);

        unsafe {
            glClearColor(opts.sky_color[0], opts.sky_color[1], opts.sky_color[2], 1.0);
            if opts.enhanced_shadows {
                glClearStencil(0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            } else {
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
            }
            let mut stencil_shadow_volumes: Vec<StencilShadowVolume> = Vec::new();
            let mut batch_shadows = false;

            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            // Round once after computing the matrix. Legacy glFrustum can
            // round the input bounds to floats before dividing.
            let projection = crate::frontend::gl_backend::math::frustum(-right, right, -top, top, near, far);
            glMultMatrixf(projection.as_ptr());
            // BeginViewDepthAndClear (200563b0) reserves the upper half
            // for portal views. This affects nearly coplanar water edges.
            let split_depth = opts.portals && self.portal_surfaces.iter().any(|&idx| {
                let s = &self.surfaces[idx];
                s.mover.is_none() && s.rotator.is_none()
                    && !s.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                    && (opts.no_cull || !aabb_outside_frustum(&frame.frustum_planes, s.bounds_min, s.bounds_max))
                    && s.vertices.first().is_some_and(|v| opts.no_vis ||
                        self.surface_pvs_visible_from_leaf(pvs_src, s, v.normal, None, [0.; 3], time_sec, opts.portals))
            });
            if split_depth { crate::frontend::gl_backend::glDepthRange(0.0, 0.5); }

            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();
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

            self.render_sky(&frame);
            let order = self.surface_order(&frame);
            self.render_opaque_surfaces(&frame, &order);
            self.render_overlay_surfaces(&frame);
            self.render_debug_wireframe_and_normals(&frame);

            let prev_flare_time = self.last_flare_time.get();
            let flare_dt = if time_sec > prev_flare_time {
                (time_sec - prev_flare_time).clamp(0.0, 0.1)
            } else {
                0.016
            };
            self.last_flare_time.set(time_sec);
            // Step particle sprays before portal rendering so mirrors see the current frame's particles.
            self.step_particle_sprays(&frame, flare_dt);

            // Live mirror/portal reflection pass after Pass 1+2 so walls occlude mirror pixels.
            if opts.portals {
                let portal_ctx = PortalRenderCtx {
                    far_limit: frame.far_limit,
                    walls: frame.walls,
                    far_plane: frame.far_plane,
                    opts: &opts,
                    cam_pos,
                    cam_forward,
                    pvs_cam_pos,
                    time_sec,
                    material_time,
                    demo_time_active: weapon.demo_time.is_some(),
                    lightmaps,
                    curve_lod_bias,
                    projectiles,
                    impacts,
                };
                self.render_portal_surfaces_recursive(
                    &portal_ctx,
                    0,
                    None,
                    Some(&frame.frustum_planes),
                );
                if opts.enhanced_shadows {
                    glStencilMask(0xFF);
                    glClearStencil(0);
                    glClear(GL_STENCIL_BUFFER_BIT);
                }
            }
            glDepthMask(1);
            glDisable(GL_BLEND);
            glEnable(GL_TEXTURE_2D);

            self.render_detail_textures(&frame, &self.detail_surfaces);
            self.render_fog_volumes(&frame);

            let ctf_visuals = ctf.map(|c| self.ctf_flag_visuals(c, time_sec));
            let dlights = self.collect_dynamic_lights(&frame, ctf_visuals.as_ref(), projectiles);
            self.render_world_props(&frame, ctf_visuals.as_ref(), &dlights);
            self.render_pickups(&frame, &dlights, &mut batch_shadows);
            self.render_third_person_and_corpses(&frame, &dlights, &mut stencil_shadow_volumes);
            self.render_bots(&frame, ctf, &dlights, &mut stencil_shadow_volumes, &mut batch_shadows);

            if opts.enhanced_shadows {
                self.push_inline_brush_stencil_shadows(
                    &mut stencil_shadow_volumes, time_sec, &dlights, cam_pos, pvs_cam_pos, &opts,
                );
                glDisable(GL_STENCIL_TEST);
            }

            self.render_dynamic_lights(&frame, &dlights);
            self.render_fog_only_volumes(&frame);

            let mut view = [0.0f32; 16];
            glGetFloatv(GL_MODELVIEW_MATRIX, view.as_mut_ptr());
            let (waves, wave_order, wave_normals) = self.render_translucent_surfaces(&frame, &view, order);

            self.render_simple_items(&frame, &view);

            let right_axis = [view[0], view[4], view[8]];
            let up_axis = [view[1], view[5], view[9]];

            let drew_post_vm_poly = self.render_coronas_and_sprites(&frame, &view, flare_dt, right_axis, up_axis);
            let sun_flare_dot = self.render_sun_flares(&frame);
            self.render_break_flashes(&frame, right_axis, up_axis);
            self.render_debris_and_brass(&frame, &dlights, flare_dt, &mut batch_shadows);
            self.render_surface_marks_and_waves(&frame, &wave_order, &wave_normals);
            self.render_shadow_and_wake_marks(&frame);
            self.render_projectile_models(projectiles, time_sec, &opts, &dlights, captured_view, &mut batch_shadows);
            self.render_particle_sprays_range(&frame, right_axis, up_axis, i32::MIN, 9);
            self.render_smoke_puffs(&frame, flare_dt, right_axis, up_axis, batch_shadows);
            if opts.enhanced_shadows && batch_shadows {
                glEnable(GL_STENCIL_TEST);
                glStencilFunc(GL_ALWAYS, 1, 0xff);
                glStencilOp(GL_KEEP, GL_KEEP, GL_DECR);
            }
            let drew_post_vm_spray = self.render_particle_sprays_range(&frame, right_axis, up_axis, 9, i32::MAX);
            if opts.enhanced_shadows && batch_shadows {
                glDisable(GL_STENCIL_TEST);
            }

            // Pass 5: Projectiles and impact sparks
            self.draw_projectiles_and_effects_lit(
                projectiles,
                impacts,
                cam_pos,
                right_axis,
                up_axis,
                time_sec,
                &opts,
                &dlights,
                self.hand_models.get(weapon.active_weapon).and_then(Option::as_ref)
                    .and_then(|hand| hand.view.as_ref()).filter(|_| opts.show_weapon && !opts.no_mesh_model),
                waves,
            );

            self.render_curved_effects(&frame);
            self.render_screen_blood(&frame);

            let cam_contents = self.point_contents(cam_pos);
            let submerged = cam_contents & CONTENTS_LIQUID_MASK != 0;
            if !submerged {
                self.render_environment_overlay(cam_pos, cam_contents, submerged, sun_flare_dot);
            }
            if !stencil_shadow_volumes.is_empty() {
                shadows::draw_deferred_stencil_volumes(&stencil_shadow_volumes);
            }

            // Pass 5b: Recorded demo playback entities (before Pass 6 depth clear)
            self.render_demo_entities(&frame, &dlights, &mut batch_shadows);

            if batch_shadows {
                glEnable(GL_STENCIL_TEST);
                glStencilFunc(GL_ALWAYS, 1, 0xff);
                glStencilOp(GL_KEEP, GL_KEEP, GL_DECR);
            }
            // Pass 6: First-person weapon viewmodel
            if split_depth { crate::frontend::gl_backend::glDepthRange(0.0, 1.0); }
            let drew_vm = self.render_viewmodel(&frame, &dlights, submerged);
            let drew_post_vm_world = drew_post_vm_spray || drew_post_vm_poly;
            if drew_vm && drew_post_vm_world {
                // Match RendOGL cached glDepthRange: world effectors drawn after the
                // viewmodel (e.g. player_spawn, SonicProjectile) restore [0, 1] before
                // DrawStencilShadowFullscreenOverlay (z = -10.0), skipping the weapon.
                crate::frontend::gl_backend::glDepthRange(0.0, 1.0);
            }
            if opts.enhanced_shadows && (batch_shadows || !stencil_shadow_volumes.is_empty()) {
                shadows::finish_stencil_shadows();
            }
            if drew_vm && !drew_post_vm_world {
                crate::frontend::gl_backend::glDepthRange(0.0, 1.0);
            }
            // The liquid tint covers the weapon as well as the world.
            if submerged {
                self.render_environment_overlay(cam_pos, cam_contents, submerged, sun_flare_dot);
            }
        }
    }
}
