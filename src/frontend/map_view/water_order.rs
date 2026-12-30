use super::*;
use crate::renderer::formats::skeleton::smd_pose;

#[derive(Default)]
pub(super) struct WorldOrder {
    pub(super) opaque: HashMap<usize, usize>,
    water: Vec<usize>,
    reflected: bool,
    pub(super) wave_order: Vec<usize>,
    pub(super) wave_normals: Vec<[f32; 3]>,
}

impl LoadedMap {
    // Reconstruct relative keys. Only comparisons matter to 2004c860.
    // All entries participate in partition swaps, including other passes.
    pub(super) fn world_order(
        &self,
        planes: &[[f32; 4]; 4],
        pvs: Option<(i32, i32)>,
        camera: RenderCamera,
        weapon: ViewWeaponFrame,
        time: f32,
        opts: &RenderOptions,
    ) -> WorldOrder {
        let mut order = WorldOrder::default();
        let mut queue = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut reflected = false;
        let mut stack = vec![0i32];
        let mut visited = vec![false; self.collision.nodes.len()];
        // 200483b0: child zero first, first reference to each leaf face wins.
        while let Some(n) = stack.pop() {
            if n >= 0 {
                let Some(mark) = visited.get_mut(n as usize) else {
                    continue;
                };
                if std::mem::replace(mark, true) {
                    continue;
                }
                stack.extend(self.collision.nodes[n as usize].children.into_iter().rev());
                continue;
            }
            let Some(leaf) = self.collision.leaves.get((!n) as usize) else {
                continue;
            };
            if let (Some((cluster, area)), Some(vis)) = (pvs, self.visibility.as_ref())
                && (!vis.is_visible(cluster, leaf.cluster)
                    || opts.portals && !self.area_portals.areas_connected(area, leaf.area))
            {
                continue;
            }
            if !opts.no_cull
                && aabb_outside_frustum(
                    planes,
                    leaf.bounds_min.map(|x| x as f32),
                    leaf.bounds_max.map(|x| x as f32),
                )
            {
                continue;
            }
            let start = leaf.first_leaf_face as usize;
            let Some(faces) = self
                .queue_faces
                .get(start..start.saturating_add(leaf.leaf_face_count as usize))
            else {
                continue;
            };
            for &(i, material, fog, water) in faces {
                if !seen.insert(i) {
                    continue;
                }
                let Some(s) = self.surfaces.get(i) else {
                    if i != usize::MAX {
                        queue.push((0xc0000000 | ((material & 0xffff) << 7), i));
                    }
                    continue;
                };
                let Some(v) = s.vertices.first() else {
                    continue;
                };
                let d: f32 = (0..3)
                    .map(|j| (camera.pos[j] - v.position[j]) * v.normal[j])
                    .sum();
                if (s.cull_mode == 0 && d < -8.0) || (s.cull_mode == 1 && d > 8.0) {
                    continue;
                }
                let fog_bits = (fog.wrapping_add(1) as u32 & 63) << 1;
                let sort = if s.is_portal_surface() && opts.portals {
                    reflected = true;
                    1
                } else if matches!(s.blend, SurfaceBlend::Sky) {
                    continue;
                } else if water {
                    8
                } else if matches!(s.blend, SurfaceBlend::FogOnly) {
                    12
                } else if matches!(s.blend, SurfaceBlend::Additive | SurfaceBlend::AdditiveAlpha) {
                    9
                } else if matches!(s.blend, SurfaceBlend::Alpha(_) | SurfaceBlend::VertDecay(_)) {
                    6
                } else {
                    3
                };
                let key = (sort << 28) | ((material & 0xffff) << 7);
                queue.push((key | fog_bits, i));
            }
        }
        let effects = self.world_effects.borrow();
        let waves = effects
            .iter()
            .any(|e| matches!(e, MovingWorldEffect::ShockWave(_)));
        // A spawn spray precedes map snapshot objects and the first-person model
        // (attached to local player entity #1). Snapshot replay approximates its
        // lifetime from emission time and particle ticks.
        if waves {
            for spray in self.particle_sprays.borrow().iter() {
                // step_with_time advances life_remaining before world_order runs, so
                // particles on their final rendered frame have life_remaining == 0.
                if spray.player_spawn && !spray.particles.is_empty() {
                    queue.push((0x90010000, usize::MAX));
                }
                if spray.client_effect.as_deref() == Some(b"SonicCloud") {
                    queue.push((0x90800000, usize::MAX));
                }
            }
        } else if let Some((cfg, _)) = &self.impact_anims.player_spawn {
            let duration = cfg.total_particles as f32 / cfg.emits.max(1) as f32
                + (cfg.life + cfg.var_life) as f32 * 0.05;
            if time < duration + 0.1 {
                queue.push((0x90000000, usize::MAX));
            }
        }
        // Snapshot scene objects (ClientProcessVisibleSnapshotObjects 0x1000a4d0)
        // are queued before the view weapon, with entity_index >= 1.
        let mut obj_slot: u32 = 1;
        if !opts.no_mesh_model && !opts.simple_items {
            for p in &self.pickups {
                if p.respawn_timer > 0.0 {
                    continue;
                }
                let Some(model) = self.pickup_models.get(p.model_index) else {
                    continue;
                };
                let (bmin, bmax) = model.mesh.render_bounds();
                if !opts.no_vis {
                    let mid_z = ((bmin[2] + bmax[2]) * 0.5).max(1.0);
                    let pvs_pos = [p.origin[0], p.origin[1], p.origin[2] + mid_z];
                    if !self.point_visible_from_raw_leaf(pvs, pvs_pos, opts.portals) {
                        continue;
                    }
                }
                let spin = pickup_visual_yaw(p.kind, p.yaw, time);
                if let Some((_, _, owners, worlds)) = super::actors::pickup_bone_pose(&model.mesh, p.origin, spin) {
                    let bone_bounds = model.mesh.skeleton.as_ref().map(|s| s.bone_bounds.as_slice());
                    let mut seen_bones = vec![false; worlds.len()];
                    for (verts, _) in &model.mesh.faces {
                        let bone = owners[verts[0] as usize];
                        if let Some(slot) = seen_bones.get_mut(bone) {
                            *slot = true;
                        }
                    }
                    for (bone, &used) in seen_bones.iter().enumerate() {
                        if !used {
                            continue;
                        }
                        let vis = opts.no_cull
                            || bone_bounds
                                .and_then(|bb| bb.get(bone))
                                .is_none_or(|bounds| super::render::bone_visible(planes, &worlds[bone], bounds));
                        if vis {
                            queue.push(((3u32 << 28) | (obj_slot << 18), usize::MAX));
                            obj_slot += 1;
                        }
                    }
                } else {
                    let lo = std::array::from_fn(|j| p.origin[j] + bmin[j]);
                    let hi = std::array::from_fn(|j| p.origin[j] + bmax[j]);
                    if opts.no_cull || !aabb_outside_frustum(planes, lo, hi) {
                        queue.push(((3u32 << 28) | (obj_slot << 18), usize::MAX));
                        obj_slot += 1;
                    }
                }
            }
        }
        if opts.particles {
            for spray in self.particle_sprays.borrow().iter() {
                if !spray.enabled || spray.player_spawn || spray.client_effect.is_none() {
                    continue;
                }
                if waves && spray.client_effect.as_deref() == Some(b"SonicCloud") {
                    continue;
                }
                if !opts.no_vis
                    && !self.point_visible_from_raw_leaf(pvs, spray.emitter_origin, opts.portals)
                {
                    continue;
                }
                if !opts.no_cull && !spray.particles.is_empty() {
                    let mut lo = [f32::INFINITY; 3];
                    let mut hi = [f32::NEG_INFINITY; 3];
                    let include_history = !matches!(
                        spray.config.mode,
                        ParticleSprayMode::Polygons | ParticleSprayMode::Points | ParticleSprayMode::Beam
                    );
                    for p in &spray.particles {
                        for j in 0..3 {
                            lo[j] = lo[j].min(p.origin[j]);
                            hi[j] = hi[j].max(p.origin[j]);
                            if include_history {
                                lo[j] = lo[j].min(p.history[0][j]);
                                hi[j] = hi[j].max(p.history[0][j]);
                            }
                        }
                    }
                    // RendOGL 0x2002d4a0 + 0x2002caa0: Beam spawns at aOrigin and
                    // UpdateAndCullParticleSpray adds aOrigin again for entity-local sprays.
                    let origin_scale = if spray.config.mode == ParticleSprayMode::Beam { 2.0 } else { 1.0 };
                    for j in 0..3 {
                        lo[j] += origin_scale * spray.emitter_origin[j];
                        hi[j] += origin_scale * spray.emitter_origin[j];
                    }
                    if aabb_outside_frustum(planes, lo, hi) {
                        continue;
                    }
                }
                queue.push((((spray.config.sort_order as u32).clamp(1, 15) << 28) | (obj_slot << 18), usize::MAX));
                obj_slot += 1;
            }
        }
        for pb in &self.poly_blends {
            if !pb.enabled || pb.is_sky {
                continue;
            }
            let live_origin = if pb.attached_lift.is_some() || pb.attached_rotator.is_some() {
                let mut origin = pb.origin;
                if let Some(lift) = pb.attached_lift.and_then(|i| self.lifts.get(i)) {
                    for k in 0..3 {
                        origin[k] += lift.displacement()[k];
                    }
                }
                if let Some(rot) = pb.attached_rotator.and_then(|i| self.rotators.get(i)) {
                    origin = rot.transform_point(origin, time);
                }
                origin
            } else {
                pb.origin
            };
            if !opts.no_vis
                && !self.point_visible_from_raw_leaf(pvs, live_origin, opts.portals)
            {
                continue;
            }
            // RendOGL 0x20030540 / 0x20048f50: AnimPolyBlend culls against a 100-unit sphere;
            // non-animated PolyBlend uses CountOccludingPolyBlendAndReturnZero (0x2002f6c0).
            if pb.spec.is_anim && !opts.no_cull {
                let outside = planes.iter().any(|p| {
                    p[0] * live_origin[0] + p[1] * live_origin[1] + p[2] * live_origin[2] - p[3]
                        < -100.0
                });
                if outside {
                    continue;
                }
            }
            queue.push((((pb.spec.sort_order as u32).clamp(1, 15) << 28) | (obj_slot << 18), usize::MAX));
            obj_slot += 1;
        }
        if opts.show_weapon
            && !opts.no_mesh_model
            && let Some(view) = self
                .hand_models
                .get(weapon.active_weapon)
                .and_then(Option::as_ref)
                .and_then(|h| h.view.as_ref())
            && let Some(skeleton) = &view.mesh.skeleton
            && let Some(dt) = view.action.as_ref().and_then(|a| a.frame_time)
            && let Some((frame, next, fraction)) = weapon
                .switch
                .and_then(|(draw, t)| switch_pose_at(weapon.active_weapon, draw, t, dt, time))
                .or_else(|| {
                    view_weapon_frame(
                        weapon.active_weapon,
                        weapon.fire_elapsed,
                        dt,
                        weapon.shotgun_reload,
                    )
                })
            && let Some(bones) =
                super::super::view_weapon::weapon_frame_matrices(view, frame, next, fraction)
        {
            let (forward, right, up) = camera_axes(camera.yaw_deg, camera.pitch_deg);
            let roll = opts.view_bob_pitch_roll_up[1] + opts.view_run_pitch_roll[1] + opts.damage_roll_deg;
            let (right, up) = weapon_axes(right, up, roll);
            let mut off = weapon.gun_offset;
            off[0] -= weapon.recoil_kick * 2.0;
            off[2] += view_weapon_fov_drop(weapon.base_fov_x.unwrap_or(camera.fov.x));
            let origin = std::array::from_fn(|i| {
                camera.pos[i] + (off[0] * forward[i] + off[1] * right[i] + off[2] * up[i])
            });
            let mut angles = viewmodel_angles(
                [camera.pitch_deg, camera.yaw_deg + 90., roll],
                weapon.demo_time.unwrap_or(time),
                weapon.horizontal_speed,
                weapon.signed_stride,
                weapon.active_weapon,
            );
            angles[0] -= weapon.recoil_kick * 2.;
            if let Some(e) = weapon_entity_matrix(origin, angles) {
                let mut visible = Vec::new();
                for g in &view.groups {
                    let Some(b) = bones.get(g.bone) else { continue };
                    let Some(bounds) = skeleton.bone_bounds.get(g.bone) else {
                        continue;
                    };
                    let m = smd_pose::mul::<true>(&e, b);
                    if super::render::bone_visible(planes, &m, bounds) {
                        queue.push((0x38000000 + g.bone as u32, usize::MAX));
                        if waves {
                            visible.push(g.bone);
                        }
                    }
                }
                if waves {
                    order.wave_normals = view.build_batch_normals(Some(&visible)).unwrap_or_default();
                }
            }
        }
        if waves {
            // 20048c6f tests the entire fan's bounding box. Keep fan indices
            // disjoint from BSP indices even for equal additive sort keys.
            for (i, e) in effects.iter().enumerate() {
                let MovingWorldEffect::ShockWave(wave) = e else {
                    continue;
                };
                let fan = wave.fan();
                let lo =
                    std::array::from_fn(|i| fan.iter().map(|v| v[i]).fold(f32::INFINITY, f32::min));
                let hi = std::array::from_fn(|i| {
                    fan.iter().map(|v| v[i]).fold(f32::NEG_INFINITY, f32::max)
                });
                if opts.no_cull || !aabb_outside_frustum(planes, lo, hi) {
                    queue.push((0x90000000, self.surfaces.len() + i));
                }
            }
        }
        crate::renderer::water::sort_render_key_pairs(&mut queue);
        if waves {
            order.wave_order.extend(queue.iter().filter_map(|&(_, i)| {
                i.checked_sub(self.surfaces.len())
                    .filter(|&idx| idx < effects.len())
            }));
        }
        order.reflected = reflected;
        for (rank, (key, i)) in queue.into_iter().enumerate() {
            if i >= self.surfaces.len() {
                continue;
            }
            match key >> 28 {
                3 => { order.opaque.insert(i, rank); }
                8 => order.water.push(i),
                _ => {}
            }
        }
        order
    }

    pub(super) fn water_order(&self, order: &WorldOrder, opts: &RenderOptions)
        -> HashMap<*const LoadedSurface, usize>
    {
        // A reflected view has already bound the liquid sources. Switching
        // back to the main view at the same clock rewarps a shared procedure
        // in place, without a new simulation step (200032f0, 200058b0).
        if order.reflected && !order.water.is_empty() && opts.tex_procedures && !opts.no_bind_textures {
            let mut waters = self.water_procedures.borrow_mut();
            let mut ids = Vec::new();
            for &index in &order.water {
                let id = self.surfaces[index].texture_id;
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            for group in waters.chunk_by_mut(|a, b| a.1.name == b.1.name) {
                if group.iter().filter(|(id, _)| ids.contains(id)).count() < 2 {
                    continue;
                }
                let ((owner, procedure), rest) = group.split_first_mut().unwrap();
                for &id in &ids {
                    let source = if id == *owner {
                        None
                    } else if let Some((_, source)) = rest.iter_mut().find(|(tex, _)| *tex == id) {
                        Some(source)
                    } else {
                        continue;
                    };
                    let (w, h) = (procedure.width(), procedure.height());
                    let is_lava = procedure.name.eq_ignore_ascii_case("water::lava01");
                    let pixels = procedure.rebind_source_for_texture(id, source);
                    if is_lava {
                        self.lava_source_updated.set(true);
                    }
                    unsafe {
                        glBindTexture(GL_TEXTURE_2D, id);
                        glTexSubImage2D(
                            GL_TEXTURE_2D,
                            0,
                            0,
                            0,
                            w as c_int,
                            h as c_int,
                            GL_RGBA,
                            GL_UNSIGNED_BYTE,
                            pixels.as_ptr().cast(),
                        );
                    }
                }
            }
        }
        order.water.iter()
            .enumerate()
            .map(|(rank, &i)| (std::ptr::from_ref(&self.surfaces[i]), rank))
            .collect()
    }
}
