//! First-person weapon viewmodel pass (Pass 6).

use super::super::gl::*;
use super::super::render_surfaces::*;
use super::super::types::*;
use super::super::*;
use super::{RenderFrame, Z_UP_TO_Y_UP};

impl LoadedMap {
    pub(super) unsafe fn render_viewmodel(
        &self,
        frame: &RenderFrame<'_>,
        dlights: &[([f32; 3], f32, [f32; 3])],
        submerged: bool,
    ) -> bool { unsafe {
        let mut drew = false;
        let ViewWeaponFrame {
            demo_time,
            view_axes,
            active_weapon,
            recoil_kick,
            fire_elapsed: weapon_fire_elapsed,
            release_elapsed: weapon_release_elapsed,
            switch: weapon_switch,
            hand: weapon_hand,
            gun_offset: v_gun_offset,
            shotgun_reload,
            horizontal_speed,
            signed_stride,
            muzzle_flash,
            demo_muzzle_dlight: _,
        } = frame.weapon;
    if !frame.opts.no_mesh_model && frame.opts.show_weapon && let Some(Some(hand)) = self.hand_models.get(active_weapon) {
        // RendOGL maps the first-person weapon to depth range [0, 0.3] without clearing depth,
        // and leaves that range active for the stencil shadow overlay unless a later world
        // effector (such as a Sort >= 9 spray) restores [0, 1].
        drew = true;
        crate::frontend::gl_backend::glDepthRange(0.0, 0.3);
        glMatrixMode(GL_MODELVIEW);
        glLoadIdentity();
        glMultMatrixf(Z_UP_TO_Y_UP.as_ptr());
        let weapon_time = demo_time.unwrap_or(frame.time_sec);
        let bob_ang = viewmodel_bob_angles(weapon_time, horizontal_speed, signed_stride, active_weapon);
        let dedicated_view = hand.view.is_some();
        if dedicated_view {
            glTranslatef(
                v_gun_offset[1],
                v_gun_offset[0] - recoil_kick * 2.0,
                view_weapon_fov_drop(frame.fov, frame.aspect as f32) + v_gun_offset[2],
            );
        } else {
            glTranslatef(
                2.5 + v_gun_offset[1],
                16.0 + v_gun_offset[0] - recoil_kick * 3.5,
                -7.5 + v_gun_offset[2],
            );
        }
        let x_scale = if weapon_hand == 1 { -1.0 } else { 1.0 };
        if weapon_hand == 1 {
            glDisable(0x0B44);
        }
        glRotatef(bob_ang[1], 0.0, 0.0, 1.0);
        // Engine pitch is positive down; rotating +Y about +X points up.
        glRotatef(-bob_ang[0] + recoil_kick * if dedicated_view { 2.0 } else { 10.0 }, 1.0, 0.0, 0.0);
        glRotatef(bob_ang[2], 0.0, 1.0, 0.0);
        // Hand and weapon meshes use a separate camera-local modelview.
        // Apply the volume pass after chrome, before the screen tint.
        let weapon_fog = (submerged && frame.opts.show_fog).then(|| {
            self.view_fogs.iter().find(|f| (0..3).all(|i|
                f.min[i] <= frame.camera.pos[i] && frame.camera.pos[i] <= f.max[i])).copied()
        }).flatten();
        let fog_weapon = |positions: &mut dyn Iterator<Item = [f32; 3]>| {
            let Some(fog) = weapon_fog else { return };
            let fog_view = fog.prepare(frame.camera.pos, frame.material_time);
            let mut mv = [0.0; 16];
            glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
            let textured = !frame.opts.fog_quality_high && self.fog_texture != 0;
            if textured {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, self.fog_texture);
                glColor4f(fog.color[0], fog.color[1], fog.color[2], 1.0);
            } else {
                glDisable(GL_TEXTURE_2D);
            }
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            glBegin(GL_TRIANGLES);
            for [x, y, z] in positions {
                let coord = |i: usize| mv[i]*x + mv[i+4]*y + mv[i+8]*z + mv[i+12];
                let (right, up, depth) = (coord(0), coord(1), -coord(2));
                let world = std::array::from_fn(|i| frame.camera.pos[i] + right*frame.cam_right[i]
                    + up*frame.cam_up[i] + depth*frame.cam_forward[i]);
                if textured {
                    let [s, t] = fog_view.uv(frame.cam_forward, world);
                    glTexCoord2f(s, t);
                } else {
                    glColor4f(fog.color[0], fog.color[1], fog.color[2],
                        fog_view.alpha(world, frame.opts.fog_quality_high));
                }
                glVertex3f(x, y, z);
            }
            glEnd();
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);
            glEnable(GL_TEXTURE_2D);
        };
        if let Some(view) = &hand.view {
            let bone_local = view.mesh.rigid_source_normals.is_some();
            let posed = view.action.as_ref().and_then(|a| a.frame_time).and_then(|dt| {
                let (frame, next, fraction) = weapon_switch
                    .and_then(|(draw, elapsed)| switch_pose_at(active_weapon, draw, elapsed, dt, frame.time_sec))
                    .or_else(|| weapon_release_elapsed
                        .filter(|_| matches!(active_weapon, 1 | 6 | 7))
                        .and_then(|elapsed| release_weapon_frame(active_weapon, elapsed, dt)))
                    .or_else(|| view_weapon_frame(active_weapon, weapon_fire_elapsed, dt, shotgun_reload))?;
                posed_weapon_geometry(view, frame, next, fraction, bone_local)
            });
            let (vertices, normals) = posed
                .as_ref()
                .map_or((view.mesh.vertices.as_slice(), view.mesh.normals.as_slice()), |(v, n, _)| {
                    (v.as_slice(), n.as_slice())
                });
            let (vm_amb, vm_dir, vm_ldir) = if frame.opts.model_lighting {
                self.sample_light_grid_and_dlights_255(frame.camera.pos, &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale)
            } else {
                ([255.0, 255.0, 255.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            };
            // Transform world light direction into Z-up camera/viewmodel coordinates
            // where viewmodel vertices are emitted as (-y * x_scale, x, z).
            // RendOGL 20043de0 uses the entity axes, including the
            // weapon's sway and recoil, for sphere-map coordinates.
            let mut weapon_mv = [0.0; 16];
            glGetFloatv(GL_MODELVIEW_MATRIX, weapon_mv.as_mut_ptr());
            let axis = |col: usize| std::array::from_fn(|i| {
                weapon_mv[col] * frame.cam_right[i] + weapon_mv[col + 1] * frame.cam_up[i]
                    - weapon_mv[col + 2] * frame.cam_forward[i]
            });
            let (forward, right, up, camera_basis) = if demo_time.is_some() {
                let (right, up) = weapon_axes(frame.cam_right, frame.cam_up, frame.eff_roll_deg);
                (frame.cam_forward, right, up, [right, up, frame.model_basis[2]])
            } else if frame.eff_roll_deg == 0.0 && frame.eff_pitch_deg == frame.camera.pitch_deg {
                (frame.cam_forward, frame.cam_right, frame.cam_up, frame.model_basis)
            } else {
                let basis = view_basis(frame.camera.yaw_deg + 90.0, frame.eff_pitch_deg, frame.eff_roll_deg);
                (basis[2].map(|v| -v), basis[0], basis[1], basis)
            };
            let model_pitch = view_axes.map(|[f,_]| {
                let [x,y,z] = f.map(f64::from);
                (-z).atan2(x.hypot(y)).to_degrees() as f32
            }).unwrap_or(frame.eff_pitch_deg);
            use crate::renderer::formats::skeleton::smd_pose;
            let offset = [v_gun_offset[0] - recoil_kick * 2.0, v_gun_offset[1],
                view_weapon_fov_drop(frame.fov, frame.aspect as f32) + v_gun_offset[2]];
            let origin = std::array::from_fn(|i| frame.eff_cam_pos[i] +
                (offset[0] * forward[i] + offset[1] * right[i] + offset[2] * up[i]));
            let entity = (bone_local && x_scale > 0.0).then(|| {
                let mut angles = viewmodel_angles([model_pitch, frame.camera.yaw_deg + 90., frame.eff_roll_deg],
                    weapon_time, horizontal_speed, signed_stride, active_weapon);
                angles[0] -= recoil_kick * 2.;
                weapon_entity_matrix(origin, angles)
            }).flatten();
            let (cam_right, cam_fwd, cam_up) = (axis(0), axis(4), axis(8));
            let local_ldir = [
                vm_ldir[0] * cam_right[0] + vm_ldir[1] * cam_right[1] + vm_ldir[2] * cam_right[2],
                vm_ldir[0] * cam_fwd[0] + vm_ldir[1] * cam_fwd[1] + vm_ldir[2] * cam_fwd[2],
                vm_ldir[0] * cam_up[0] + vm_ldir[1] * cam_up[1] + vm_ldir[2] * cam_up[2],
            ];
            let use_smooth = normals.len() == vertices.len();
            for group in &view.groups {
                let bone = posed.as_ref().filter(|_| bone_local).and_then(|p| p.2.get(group.bone));
                let world_bone = entity.as_ref().zip(bone).map(|(e, m)| smd_pose::mul::<true>(e, m));
                if let Some(m) = bone {
                    let mv = match world_bone {
                        Some(world) => match frame.captured_view {
                            Some(view) => smd_pose::mul::<true>(&view, &world),
                            None => weapon_world_to_eye(world, camera_basis, frame.eff_cam_pos),
                        },
                        None => weapon_bone_modelview(&weapon_mv, *m, x_scale, camera_basis, frame.eff_cam_pos),
                    };
                    glLoadIdentity();
                    glMultMatrixf(mv.as_ptr());
                }
                let position = |vi: usize| {
                    let [x, y, z] = vertices[vi];
                    if bone.is_some() { [x, y, z] } else { [-y * x_scale, x, z] }
                };
                let cull = match (group.cull, weapon_hand) {
                    (0 | 1, 1) => 1 - group.cull,
                    _ => group.cull,
                };
                apply_cull_mode(cull);
                let base_tint = if group.texture != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, group.texture);
                    [1.0f32, 1.0, 1.0]
                } else {
                    glDisable(GL_TEXTURE_2D);
                    [0.65, 0.68, 0.72]
                };
                if frame.opts.model_lighting && group.lighting_diffuse {
                    // SetObjectTransformAndLocalView projects the light into each
                    // rigid bone's space, where the original normals are stored.
                    let bone_light = world_bone.as_ref().zip(view.mesh.rigid_source_normals.as_ref())
                        .map(|(m, normals)| (super::math::bone_light(m, vm_ldir), normals));
                    glBegin(GL_TRIANGLES);
                    for tri in group.corners.chunks_exact(3) {
                        let face_dot = if use_smooth {
                            0.0
                        } else {
                            let pt = |c: (u16, u16)| {
                                let [x, y, z] = vertices[c.0 as usize];
                                [-y * x_scale, x, z]
                            };
                            let [p0, p1, p2] = [pt(tri[0]), pt(tri[1]), pt(tri[2])];
                            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                            let mut nx = e1[1] * e2[2] - e1[2] * e2[1];
                            let mut ny = e1[2] * e2[0] - e1[0] * e2[2];
                            let mut nz = e1[0] * e2[1] - e1[1] * e2[0];
                            if x_scale < 0.0 {
                                nx = -nx;
                                ny = -ny;
                                nz = -nz;
                            }
                            let len = (nx * nx + ny * ny + nz * nz).sqrt();
                            if len > 1e-6 {
                                ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                            } else {
                                0.0
                            }
                        };
                        for &(vert_idx, uv_idx) in tri {
                            let vi = vert_idx as usize;
                            let dot = if let Some((dir, normals)) = bone_light {
                                super::math::normal_light_dot(normals[vi], dir)
                            } else if use_smooth {
                                let n = normals[vi];
                                let vn = [-n[1] * x_scale, n[0], n[2]];
                                super::math::normal_light_dot(vn, local_ldir)
                            } else {
                                f64::from(face_dot)
                            };
                            // RendOGL 20042c70 packs vertex lighting into
                            // bytes before interpolation across the face.
                            let lit = |i: usize| {
                                super::math::packed_light_255(vm_amb[i] * base_tint[i], vm_dir[i] * base_tint[i], dot)
                            };
                            glColor4f(lit(0), lit(1), lit(2), 1.0);
                            let [x, y, z] = position(vi);
                            let uv = view.mesh.texcoords[uv_idx as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(x, y, z);
                        }
                    }
                    glEnd();
                } else {
                    glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
                    glBegin(GL_TRIANGLES);
                    for &(vert_idx, uv_idx) in &group.corners {
                        let [x, y, z] = position(vert_idx as usize);
                        let uv = view.mesh.texcoords[uv_idx as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(x, y, z);
                    }
                    glEnd();
                }
                if group.chrome_texture != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, group.chrome_texture);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    glDepthFunc(GL_EQUAL);
                    glColor4f(1.0, 1.0, 1.0, 0.2);
                    glBegin(GL_TRIANGLES);
                    for &(vert_idx, _) in &group.corners {
                        let vi = vert_idx as usize;
                        let n = normals.get(vi).copied().unwrap_or([0.0, 0.0, 1.0]);
                        let uv = if let (Some(m), Some(src)) = (world_bone.as_ref(),
                            view.mesh.rigid_source_normals.as_ref().and_then(|v| v.get(vi))) {
                            weapon_chrome_uv(m, *src)
                        } else {
                            view_weapon_sphere_map_env_uv(n, frame.cam_right, cam_fwd, frame.cam_up, x_scale)
                        };
                        let [x, y, z] = position(vi);
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(x, y, z);
                    }
                    glEnd();
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
                // The GL_EQUAL fog pass needs the same bone transform
                // and triangle culling as the base and chrome layers.
                fog_weapon(&mut group.corners.iter().map(|&(idx, _)| position(idx as usize)));
            }
            glDisable(GL_CULL_FACE);
            if muzzle_flash && let Some(flash) = &view.flash {
                let bone = posed.as_ref().filter(|_| bone_local).and_then(|p| p.2.get(flash.bone));
                if let Some(m) = bone {
                    let world_bone = entity.as_ref().map(|e| smd_pose::mul::<true>(e, m));
                    let mv = match world_bone {
                        Some(world) => match frame.captured_view {
                            Some(v) => smd_pose::mul::<true>(&v, &world),
                            None => weapon_world_to_eye(world, camera_basis, frame.eff_cam_pos),
                        },
                        None => weapon_bone_modelview(&weapon_mv, *m, x_scale, camera_basis, frame.eff_cam_pos),
                    };
                    let origin = [mv[12], mv[13], mv[14]];
                    let inst = PolyBlendInstance::simple(origin, flash.spec.clone(), vec![flash.texture], frame.time_sec);
                    glLoadIdentity();
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    draw_poly_blend_instance(&inst, [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], self.sun_dir, frame.time_sec);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }
            glLoadIdentity();
            glMultMatrixf(weapon_mv.as_ptr());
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
        fog_weapon(&mut hand.triangles.iter().map(|(v, _)| *v));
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
        if frame.opts.particles
            && let Some(start_t) = self.sonic_preshot_start.get()
        {
            if active_weapon != 8 || frame.time_sec >= start_t + 1.5 {
                self.sonic_preshot_start.set(None);
            } else if frame.time_sec >= start_t
                && let Some((spec, frames)) = &self.impact_anims.sonic_preshot
            {
                // ClientDispatchSnapshotEvent (0x53): flags 0x8110, duration 1.5,
                // initial radius 2.0, growth nibble 1 (+radius per frame), RGB fade 0x0100.
                let age = (frame.time_sec - start_t).max(0.0);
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
                        fov: frame.fov,
                        aspect: frame.aspect as f32,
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
                    barrel_view[2] - view_weapon_fov_drop(frame.fov, frame.aspect as f32),
                ];
                let inst = PolyBlendInstance::simple(origin, grown_spec, frames.clone(), start_t);
                inst.fade_alpha.set(fade);
                // Keep the active view-weapon GL_MODELVIEW so the flash tracks
                // bob, sway, v_gun_offset, recoil kick, and frame.fov drop exactly.
                glDisable(GL_CULL_FACE);
                glEnable(GL_BLEND);
                glDepthMask(0);
                draw_poly_blend_instance(
                    &inst,
                    [0.0; 3],
                    [1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0],
                    self.sun_dir,
                    frame.time_sec,
                );
                glDisable(GL_TEXTURE_2D);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
    }
    drew
    }}
}
