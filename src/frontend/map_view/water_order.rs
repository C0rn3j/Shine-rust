use super::*;
use crate::renderer::formats::skeleton::smd_pose;

impl LoadedMap {
    // Reconstruct relative keys. Only comparisons matter to 2004c860.
    // Non-water entries participate in partition swaps, but keep their
    // existing draw passes. Dynamic world entities still need individual keys.
    pub(super) fn water_order(
        &self,
        planes: &[[f32; 4]; 4],
        pvs: Option<(i32, i32)>,
        camera: RenderCamera,
        weapon: ViewWeaponFrame,
        time: f32,
        opts: &RenderOptions,
        wave_order: &mut Vec<usize>,
        wave_normals: &mut Vec<[f32; 3]>,
    ) -> HashMap<*const LoadedSurface, usize> {
        let mut queue = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut waters = self.water_procedures.borrow_mut();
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
                } else if water {
                    8
                } else if matches!(s.blend, SurfaceBlend::FogOnly) {
                    12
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
        if !waves && !queue.iter().any(|(k, _)| k >> 28 == 8) {
            return HashMap::new();
        }
        // A spawn spray precedes the first-person model. Snapshot replay
        // approximates its lifetime from emission time and particle ticks.
        if waves {
            for spray in self.particle_sprays.borrow().iter() {
                if spray.player_spawn && spray.particles.iter().any(|p| p.life_remaining > 0) {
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
            let mut off = weapon.gun_offset;
            off[0] -= weapon.recoil_kick * 2.0;
            off[2] += view_weapon_fov_drop(camera.fov, camera.width as f32 / camera.height as f32);
            let origin = std::array::from_fn(|i| {
                camera.pos[i] + (off[0] * forward[i] + off[1] * right[i] + off[2] * up[i])
            });
            let bob = viewmodel_bob_angles(
                time,
                weapon.horizontal_speed,
                weapon.signed_stride,
                weapon.active_weapon,
            );
            if let Some(e) = weapon_entity_matrix(
                origin,
                [
                    camera.pitch_deg + bob[0] - weapon.recoil_kick * 2.0,
                    camera.yaw_deg + 90.0 + bob[1],
                    bob[2],
                ],
            ) {
                let mut visible = Vec::new();
                for g in &view.groups {
                    let Some(b) = bones.get(g.bone) else { continue };
                    let Some([lo, hi]) = skeleton.bone_bounds.get(g.bone) else {
                        continue;
                    };
                    let m = smd_pose::mul::<true>(&e, b);
                    if planes.iter().all(|plane| {
                        (0..8).any(|k| {
                            let v: [f32; 3] =
                                std::array::from_fn(
                                    |i| if k & (1 << i) == 0 { lo[i] } else { hi[i] },
                                );
                            (0..3)
                                .map(|i| {
                                    plane[i]
                                        * (m[12 + i]
                                            + v[0] * m[i]
                                            + v[1] * m[4 + i]
                                            + v[2] * m[8 + i])
                                })
                                .sum::<f32>()
                                >= plane[3]
                        })
                    }) {
                        queue.push((0x38000000 + g.bone as u32, usize::MAX));
                        if waves {
                            visible.push(g.bone);
                        }
                    }
                }
                if waves {
                    *wave_normals = view.build_batch_normals(Some(&visible)).unwrap_or_default();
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
            wave_order.extend(queue.iter().filter_map(|&(_, i)| {
                i.checked_sub(self.surfaces.len())
                    .filter(|&idx| idx < effects.len())
            }));
        }
        // A reflected view has already bound the liquid sources. Switching
        // back to the main view at the same clock rewarps a shared procedure
        // in place, without a new simulation step (200032f0, 200058b0).
        if reflected && opts.tex_procedures && !opts.no_bind_textures {
            let mut ids = Vec::new();
            for &(key, index) in &queue {
                if key >> 28 == 8 {
                    let id = self.surfaces[index].texture_id;
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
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
                    let pixels = procedure.rebind_source(source);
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
        queue
            .into_iter()
            .enumerate()
            .filter(|(_, (k, _))| k >> 28 == 8)
            .map(|(rank, (_, i))| (std::ptr::from_ref(&self.surfaces[i]), rank))
            .collect()
    }
}
