//! Dynamic light collection, projectiles, impacts, decals, flares, sprays, debris, and overlays.

use std::os::raw::c_int;

use super::super::gl::*;
use super::super::render_surfaces::*;
use super::super::types::*;
use super::super::*;
use super::actors::{draw_lit_mesh, draw_smd_triangles, draw_smd_triangles_lit};
use super::math::{aabb_behind_clip_plane, aabb_outside_frustum, billboard_corner, bone_light, normal_light_dot, packed_light, packed_light_255};
use super::shadows::stencil_batch;
use super::RenderFrame;

/// Matches `ClientUpdateAndQueueSpriteEffects` (`0x10014010`, `0x1001414d..0x10014195`)
/// when `flFrame_rate < 0.0`: `clamp(ftol(frac * count), 0, count - 1)`.
fn select_smoke_variant(textures: &[u32], frac: f32) -> u32 {
    if textures.is_empty() {
        return 0;
    }
    let idx = (frac * textures.len() as f32).trunc() as isize;
    let clamped = idx.clamp(0, textures.len() as isize - 1) as usize;
    textures[clamped]
}

/// Matches `ClientUpdateAndQueueSpriteEffects` (`0x10014010`, `0x10014295..0x1001436d`)
/// two-step `ftol` byte truncation with `flags & 0x200` (`SPRITE_FLAG_FADE_ALPHA`).
fn smoke_puff_rgba(alpha: f32, frac: f32) -> [u8; 4] {
    let a0 = (alpha * 255.0).trunc().clamp(0.0, 255.0) as u8;
    let a = (f32::from(a0) * (1.0 - frac)).trunc().clamp(0.0, 255.0) as u8;
    [255, 255, 255, a]
}

/// Matches OG default `g_cvar_maxFPS = 90` (`app_win32.cpp:540`, `cvar_defs.cpp:296`),
/// preventing per-frame smoke radius growth from ballooning on high-refresh or uncapped displays.
const MIN_SMOKE_GROW_INTERVAL: f32 = 1.0 / 90.0;

/// Matches `ClientUpdateAndQueueSpriteEffects` (`0x10014010`, `0x10014201`):
/// adds `grow_per_frame` once per client frame, rate-limited to OG's 90 FPS cap.
fn step_smoke_puff_radius(puff: &mut SmokeTrailPuff, now: f32) {
    match puff.last_step_time {
        None => {
            puff.radius += puff.grow_per_frame;
            puff.last_step_time = Some(now);
        }
        Some(prev) if now < prev => {
            // Clock rewind resync without growing.
            puff.last_step_time = Some(now);
        }
        Some(prev) if now - prev >= MIN_SMOKE_GROW_INTERVAL - 1e-5 => {
            puff.radius += puff.grow_per_frame;
            puff.last_step_time = Some(now);
        }
        Some(_) => {}
    }
}

#[cfg(test)]
mod smoke_tests {
    use super::super::types::{SmokePuffKind, SmokeTrailPuff};
    use super::{select_smoke_variant, smoke_puff_rgba, step_smoke_puff_radius, MIN_SMOKE_GROW_INTERVAL};

    #[test]
    fn smoke_variant_and_alpha_match_shine_eng() {
        let tex = [10, 11, 12, 13, 14, 15, 16, 17];
        assert_eq!(select_smoke_variant(&[], 0.5), 0);
        assert_eq!(select_smoke_variant(&tex, 0.0), 10);
        assert_eq!(select_smoke_variant(&tex, 0.124), 10);
        assert_eq!(select_smoke_variant(&tex, 0.125), 11);
        assert_eq!(select_smoke_variant(&tex, 0.999), 17);
        assert_eq!(select_smoke_variant(&tex, 1.0), 17);
        assert_eq!(select_smoke_variant(&tex, -0.5), 10);

        // Two-step truncation: 0.4 * 255.0 = 102.0; 102 * 0.5 = 51.0.
        assert_eq!(smoke_puff_rgba(0.4, 0.0), [255, 255, 255, 102]);
        assert_eq!(smoke_puff_rgba(0.4, 0.5), [255, 255, 255, 51]);
        assert_eq!(smoke_puff_rgba(1.0, 0.25), [255, 255, 255, 191]);
        assert_eq!(smoke_puff_rgba(1.0, 1.0), [255, 255, 255, 0]);
    }

    #[test]
    fn smoke_radius_growth_matches_og_90fps_cap() {
        let make_puff = || SmokeTrailPuff {
            pos: [0.0; 3],
            radius: 5.0,
            grow_per_frame: 1.0,
            angle_deg: 0.0,
            start_time: 0.0,
            end_time: 0.5,
            inv_duration: 2.0,
            alpha: 0.4,
            kind: SmokePuffKind::SmokeGrey,
            last_step_time: None,
        };

        // First render always grows, and duplicate timestamp is a no-op.
        let mut p = make_puff();
        step_smoke_puff_radius(&mut p, 1.0);
        assert_eq!(p.radius, 6.0);
        step_smoke_puff_radius(&mut p, 1.0);
        assert_eq!(p.radius, 6.0);

        // Clock rewind resyncs without growing.
        step_smoke_puff_radius(&mut p, 0.5);
        assert_eq!(p.radius, 6.0);
        assert_eq!(p.last_step_time, Some(0.5));
        step_smoke_puff_radius(&mut p, 0.5 + MIN_SMOKE_GROW_INTERVAL);
        assert_eq!(p.radius, 7.0);

        // 20 Hz, 60 Hz, and 90 Hz grow every frame.
        for fps in [20, 60, 90] {
            let mut q = make_puff();
            let frames = fps / 2;
            for i in 0..frames {
                step_smoke_puff_radius(&mut q, i as f32 / fps as f32);
            }
            assert_eq!(q.radius, 5.0 + frames as f32, "{fps} Hz should grow every frame");
        }

        // High refresh / uncapped rates are throttled to <= 90 steps/sec (<= 45 steps over 0.5s).
        for fps in [240, 1000] {
            let mut q = make_puff();
            let frames = fps / 2;
            for i in 0..frames {
                step_smoke_puff_radius(&mut q, i as f32 / fps as f32);
            }
            let growths = (q.radius - 5.0) as usize;
            assert!(
                growths <= 46,
                "{fps} Hz grew {growths} times in 0.5s (expected <= 46)"
            );
            assert!(
                growths >= 30,
                "{fps} Hz grew only {growths} times in 0.5s"
            );
        }
    }
}

fn projectile_angles(proj: &Projectile, time_sec: f32) -> [f32; 3] {
    if proj.weapon_idx == 3 {
        // InitializeGrenadeProjectile (0x1005e9e0) fixes pitch/yaw to rounded launch
        // velocity angles and spins roll at 300 deg/s from spawn time (UpdateAndQueueSmdModel 0x2001ac40).
        let (pitch, yaw) = if let Some([p, y]) = proj.launch_angles {
            (p, y)
        } else {
            let horiz = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1]).sqrt();
            ((-proj.vel[2]).atan2(horiz.max(1e-4)).to_degrees(), proj.vel[1].atan2(proj.vel[0]).to_degrees())
        };
        [pitch, yaw, (time_sec - proj.spawn_time).max(0.0) * 300.0]
    } else {
        let horiz = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1]).sqrt();
        [
            (-proj.vel[2]).atan2(horiz.max(1e-4)).to_degrees(),
            proj.vel[1].atan2(proj.vel[0]).to_degrees(),
            0.0,
        ]
    }
}

fn projectile_world_matrix(proj: &Projectile, time_sec: f32) -> [f32; 16] {
    super::super::view_weapon::weapon_entity_matrix(proj.pos, projectile_angles(proj, time_sec))
        .unwrap_or([
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            proj.pos[0], proj.pos[1], proj.pos[2], 1.0,
        ])
}

#[cfg(test)]
mod projectile_matrix_tests {
    use super::{Projectile, projectile_world_matrix};
    use crate::frontend::map_view::view_weapon::weapon_entity_matrix;

    #[test]
    fn grenade_world_matrix_matches_weapon_entity_matrix() {
        let proj = Projectile {
            id: Default::default(),
            clock: Default::default(),
            weapon_idx: 3,
            pos: [-1764.1005, 2740.0, 113.34583],
            vel: [180.0, 0.0, 359.9998],
            gravity: 800.0,
            bounce: true,
            color: [1.0, 1.0, 1.0],
            spawn_time: 1.749_999_3,
            launch_angles: Some([-34.0, 0.0]),
            ttl: 3.0,
            in_water: false,
            next_trail_time: 0.0,
            owner_actor: None,
            owner_bot: None,
        };
        let time_sec = 2.038_33;
        let expected_roll = (time_sec - proj.spawn_time).max(0.0) * 300.0;
        let expected = weapon_entity_matrix(proj.pos, [-34.0, 0.0, expected_roll]).unwrap();
        let actual = projectile_world_matrix(&proj, time_sec);
        assert_eq!(actual.map(f32::to_bits), expected.map(f32::to_bits));
    }
}

// ClientDrawViewFacingSpriteSegment (10013c40). The x87 stack retains the
// camera Z delta for X and keeps X wide throughout normalization. The other
// components are reloaded from float slots; Z's square uses both copies.
fn ribbon_side(start: [f32; 3], end: [f32; 3], eye: [f32; 3], half_width: f32) -> [f64; 3] {
    let [dx, dy, dz] = [0, 1, 2].map(|i| f64::from(end[i] - start[i]));
    let vx = f64::from(end[0] - eye[0]);
    let vy = f64::from(end[1] - eye[1]);
    let vz = f64::from(end[2]) - f64::from(eye[2]);
    let x = vz * dy - vy * dz;
    let y = f64::from((vx * dz - f64::from(vz as f32) * dx) as f32);
    let z = vy * dx - vx * dy;
    let stored_z = f64::from(z as f32);
    let length = (z * stored_z + y * y + x * x).sqrt();
    if length == 0.0 {
        return [0.; 3];
    }
    let inv = 1.0 / length;
    [x * inv, f64::from((y * inv) as f32), f64::from((stored_z * inv) as f32)]
        .map(|v| v * f64::from(half_width))
}

#[test]
fn ribbon_pinches_start_and_rounds_only_yz_after_normalizing() {
    let end = [1., 2., 3.];
    assert_eq!(ribbon_side(end, end, [0.; 3], 3.), [0.; 3]);
    let side = ribbon_side([0., 1., 2.], end, [0.; 3], 3.);
    let x = 1.0 / 6.0_f64.sqrt();
    let rounded = f64::from(x as f32);
    assert_eq!(side, [3. * x, -6. * rounded, 3. * rounded]);
}

impl LoadedMap {
    /// Draw opaque `rocket.smd` / `grenade.smd` projectile models before translucent smoke puffs
    /// and additive glows so smoke blends over the rocket body instead of being overwritten by depth.
    pub(in crate::frontend::map_view) unsafe fn render_projectile_models(
        &self,
        projectiles: &[Projectile],
        time_sec: f32,
        opts: &RenderOptions,
        dlights: &[([f32; 3], f32, [f32; 3])],
        captured_view: Option<[f32; 16]>,
        batch_shadows: &mut bool,
    ) { unsafe {
        for proj in projectiles {
            let model_opt = match proj.weapon_idx {
                3 => self.grenade_model.as_ref(),
                5 => self.rocket_model.as_ref(),
                _ => None,
            };
            let Some(model) = model_opt else { continue; };
            apply_cull_mode(model.cull_mode);
            if model.texture_id != 0 {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, model.texture_id);
            } else {
                glDisable(GL_TEXTURE_2D);
            }
            let world = projectile_world_matrix(proj, time_sec);
            let grenade_bones = (proj.weapon_idx == 3 && !(opts.model_lighting && model.lighting_diffuse))
                .then(|| {
                    use crate::renderer::formats::skeleton::smd_pose::{mul, pose_matrices};
                    let skel = model.mesh.skeleton.as_ref()?;
                    let bones = skel.pose_bones.as_deref()?;
                    let source = model.mesh.rigid_source_vertices.as_deref()?;
                    let bind = pose_matrices::<true>(bones, &vec![([0.; 3], [0.; 3]); bones.len()]).ok()?;
                    let mut owners = vec![usize::MAX; source.len()];
                    for (bone, &(first, count)) in skel.vertex_ranges.iter().enumerate() {
                        owners.get_mut(first..first.checked_add(count)?)?.fill(bone);
                    }
                    for (face, _) in &model.mesh.faces {
                        let [a, b, c] = face.map(|i| owners.get(i as usize).copied().unwrap_or(usize::MAX));
                        if a >= bind.len() || a != b || a != c {
                            return None;
                        }
                    }
                    let worlds: Vec<[f32; 16]> = bind.iter().map(|m| mul::<true>(&world, m)).collect();
                    Some((source, owners, worlds))
                })
                .flatten();
            let is_lit = opts.model_lighting && model.lighting_diffuse;
            let (amb, dir, ldir) = if is_lit {
                self.sample_light_grid_and_dlights_255(
                    proj.pos,
                    dlights,
                    opts.ambient_light_scale,
                    opts.direct_light_scale,
                )
            } else {
                ([255.0, 255.0, 255.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            };
            let shadow_light = if opts.enhanced_shadows {
                if opts.model_lighting && !model.lighting_diffuse {
                    self.sample_light_grid_and_dlights_255(
                        proj.pos,
                        dlights,
                        opts.ambient_light_scale,
                        opts.direct_light_scale,
                    )
                    .2
                } else {
                    ldir
                }
            } else {
                ldir
            };
            glPushMatrix();
            if let Some((source, owners, worlds)) = grenade_bones {
                glColor4f(1.0, 1.0, 1.0, 1.0);
                for (bone, bone_world) in worlds.iter().enumerate() {
                    if !model.mesh.faces.iter().any(|(v, _)| owners[v[0] as usize] == bone) {
                        continue;
                    }
                    glPushMatrix();
                    if let Some(view) = captured_view {
                        let eye_m = crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, bone_world);
                        glLoadIdentity();
                        glMultMatrixf(eye_m.as_ptr());
                    } else {
                        glMultMatrixf(bone_world.as_ptr());
                    }
                    if opts.enhanced_shadows {
                        stencil_batch(
                            source,
                            model.mesh.faces.iter().copied().filter(|(v, _)| owners[v[0] as usize] == bone),
                            bone_light(bone_world, shadow_light),
                        );
                        *batch_shadows = true;
                        apply_cull_mode(model.cull_mode);
                    }
                    glBegin(GL_TRIANGLES);
                    for (verts, uvs) in model.mesh.faces.iter().filter(|(v, _)| owners[v[0] as usize] == bone) {
                        for k in 0..3 {
                            let [x, y, z] = source[verts[k] as usize];
                            let uv = model.mesh.texcoords[uvs[k] as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(x, y, z);
                        }
                    }
                    glEnd();
                    glPopMatrix();
                }
            } else {
                if let Some(view) = captured_view {
                    let eye_m = crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world);
                    glLoadIdentity();
                    glMultMatrixf(eye_m.as_ptr());
                } else {
                    glMultMatrixf(world.as_ptr());
                }
                if opts.enhanced_shadows {
                    stencil_batch(
                        &model.mesh.vertices,
                        model.mesh.faces.iter().copied(),
                        bone_light(&world, shadow_light),
                    );
                    *batch_shadows = true;
                    apply_cull_mode(model.cull_mode);
                }
                if is_lit {
                    let local_ldir = bone_light(&world, ldir);
                    if opts.hw_lights {
                        draw_smd_triangles_lit(
                            &model.mesh.vertices,
                            &model.mesh.normals,
                            &model.mesh,
                            amb.map(|v| v * (1.0 / 255.0)),
                            dir.map(|v| v * (1.0 / 255.0)),
                            local_ldir,
                            [1.0, 1.0, 1.0],
                            true,
                        );
                    } else if model.mesh.normals.len() == model.mesh.vertices.len() {
                        // ComputeDirectionalVertexColor (0x20042c70): 0..255 space x87 dot/mul/add.
                        glBegin(GL_TRIANGLES);
                        for (verts, uvs) in &model.mesh.faces {
                            for k in 0..3 {
                                let vi = verts[k] as usize;
                                let dot = normal_light_dot(model.mesh.normals[vi], local_ldir).max(0.0);
                                glColor4f(
                                    packed_light_255(amb[0], dir[0], dot),
                                    packed_light_255(amb[1], dir[1], dot),
                                    packed_light_255(amb[2], dir[2], dot),
                                    1.0,
                                );
                                let [x, y, z] = model.mesh.vertices[vi];
                                let uv = model.mesh.texcoords[uvs[k] as usize];
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(x, y, z);
                            }
                        }
                        glEnd();
                    } else {
                        draw_lit_mesh::<true>(
                            &model.mesh.vertices,
                            &model.mesh.normals,
                            &model.mesh,
                            amb.map(|v| v * (1.0 / 255.0)),
                            dir.map(|v| v * (1.0 / 255.0)),
                            local_ldir,
                            [1.0, 1.0, 1.0],
                            false,
                        );
                    }
                } else {
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                    draw_smd_triangles(&model.mesh.vertices, &model.mesh);
                }
            }
            glPopMatrix();
            glDisable(GL_CULL_FACE);
            if opts.enhanced_shadows {
                glDisable(GL_STENCIL_TEST);
            }
        }
    }}

    pub(in crate::frontend::map_view) unsafe fn draw_projectiles_and_effects(
        &self,
        projectiles: &[Projectile],
        impacts: &[ImpactEffect],
        cam_pos: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        time_sec: f32,
        opts: &RenderOptions,
    ) { unsafe {
        let mut portal_shadows = false;
        self.render_projectile_models(projectiles, time_sec, opts, &[], None, &mut portal_shadows);
        self.draw_projectiles_and_effects_lit(
            projectiles,
            impacts,
            cam_pos,
            cam_right,
            cam_up,
            time_sec,
            opts,
            &[],
            None,
            false,
        );
    }}

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) unsafe fn draw_projectiles_and_effects_lit(
        &self,
        projectiles: &[Projectile],
        impacts: &[ImpactEffect],
        cam_pos: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        time_sec: f32,
        opts: &RenderOptions,
        _dlights: &[([f32; 3], f32, [f32; 3])],
        hand_view: Option<&ViewWeaponModel>,
        waves_drawn: bool,
    ) { unsafe {
        // Both timed hit sprites and fragment trails use flags 0x612. Rotate once
        // around the view axis and keep that orientation throughout the fade.
        let draw_blood = |state: AirBloodSpriteState, texture: u32| {
            let (s, c) = axis_sin_cos(-state.angle_deg);
            let right = std::array::from_fn(|i| (cam_right[i] * c + cam_up[i] * s) * state.radius);
            let up = std::array::from_fn(|i| (cam_up[i] * c - cam_right[i] * s) * state.radius);
            glEnable(GL_TEXTURE_2D);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glBindTexture(GL_TEXTURE_2D, texture);
            let [r, g, b, a] = state.color;
            glColor4f(r, g, b, a);
            glBegin(GL_QUADS);
            for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                let [x, y, z] = billboard_corner(state.origin, right, up, u, v);
                glTexCoord2f(u, v);
                glVertex3f(x, y, z);
            }
            glEnd();
        };
        for proj in projectiles {
            if matches!(proj.weapon_idx, 3 | 5) && match proj.weapon_idx {
                3 => self.grenade_model.is_some(),
                5 => self.rocket_model.is_some(),
                _ => false,
            } {
                if proj.weapon_idx == 5
                    && let Some((spec, frames)) = self.impact_anims.rocket_glow.as_ref()
                {
                    let world = projectile_world_matrix(proj, time_sec);
                    let off = self.impact_anims.rocket_glow_offset;
                    let glow_pos = [
                        world[12] + world[0] * off[0] + world[4] * off[1] + world[8] * off[2],
                        world[13] + world[1] * off[0] + world[5] * off[1] + world[9] * off[2],
                        world[14] + world[2] * off[0] + world[6] * off[1] + world[10] * off[2],
                    ];
                    let inst = PolyBlendInstance::simple(glow_pos, spec.clone(), frames.clone(), 0.0);
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            } else if let Some((spec, frames)) = match proj.weapon_idx {
                6 => self.impact_anims.proj_blaster.as_ref(),
                8 => self.impact_anims.proj_sonic.as_ref(),
                _ => None,
            } {
                glEnable(GL_BLEND);
                glDepthMask(0);
                if proj.weapon_idx == 6 {
                    // HBFly precedes the additive trail. The sprite grows from
                    // radius 3 to 4 before its first draw (10017130, 0x1010).
                    if let Some(&tex) = frames.first() && tex != 0 {
                        // Zero angle uses the view's lateral (left) axis.
                        let bx = cam_right.map(|v| -v * 4.);
                        let by = cam_up.map(|v| v * 4.);
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, tex);
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        glColor4f(251.0 / 255.0, 251.0 / 255.0, 251.0 / 255.0, 1.0);
                        glBegin(GL_QUADS);
                        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                            let [x, y, z] = billboard_corner(proj.pos, bx, by, u, v);
                            glTexCoord2f(u, v);
                            glVertex3f(x, y, z);
                        }
                        glEnd();
                    }
                    if let Some((_, trail_frames, trail_mods)) = &self.impact_anims.hb_fly_trail
                        && let Some(&trail_tex) = trail_frames.first()
                        && trail_tex != 0
                    {
                        // ClientDrawProjectileRadialEffect (0x10018940): 16-vertex triangle fan cone
                        use super::sim_effects::RING;
                        let vlen = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2]).sqrt();
                        let fwd = if vlen > 1e-4 {
                            [proj.vel[0] / vlen, proj.vel[1] / vlen, proj.vel[2] / vlen]
                        } else {
                            [1.0, 0.0, 0.0]
                        };
                        // AnglesToForwardRightUpVectors basis for proj.vel (for (1,0,0): right=(0,-1,0), up=(0,0,1)).
                        let horiz = (fwd[0] * fwd[0] + fwd[1] * fwd[1]).sqrt();
                        let (p_right, p_up) = if horiz > 1e-4 {
                            let inv_h = 1.0 / horiz;
                            let sy = fwd[1] * inv_h;
                            let cy = fwd[0] * inv_h;
                            let sp = -fwd[2];
                            let cp = horiz;
                            ([sy, -cy, 0.0], [sp * cy, sp * sy, cp])
                        } else {
                            ([0.0, -1.0, 0.0], [if fwd[2] > 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0])
                        };
                        let scale = ((time_sec - proj.spawn_time) * 40.0 - 2.0).clamp(0.1, 15.0);
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, trail_tex);
                        glBegin(GL_TRIANGLES);
                        // AppendQueued3DFanToRenderBatch (20028f60) skips writing normals to
                        // g_pBatch_vertex_buffer_base, so ComputeEnvironmentMapTexcoords reads
                        // stale normals from the preceding weapon batch.
                        let normals = hand_view.map(ViewWeaponModel::fan_normals).unwrap_or_default();
                        let material_time = opts.material_time.unwrap_or(time_sec);
                        let env = |index: usize, pos, fallback| normals.get(index).and_then(|&normal|
                            crate::renderer::formats::slv_geometry::environment_texture_uv(
                                pos, normal, cam_pos, [1.; 2])).unwrap_or(fallback);
                        let center_uv = crate::renderer::formats::resource::apply_texcoord_mods(
                            env(0, proj.pos, [0.0, 0.0]),
                            proj.pos,
                            material_time,
                            trail_mods,
                        );
                        for i in 0..14 {
                            let [cx0, cy0] = RING[i];
                            let [cx1, cy1] = RING[(i + 1) % 14];
                            glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 1.0);
                            glTexCoord2f(center_uv[0], center_uv[1]);
                            glVertex3f(proj.pos[0], proj.pos[1], proj.pos[2]);
                            glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 0.0);
                            for (j, [cx, cy]) in [[cx0, cy0], [cx1, cy1]].into_iter().enumerate() {
                                let vx = (p_right[0] * cx + p_up[0] * cy - fwd[0] * 15.0) * scale + proj.pos[0];
                                let vy = (p_right[1] * cx + p_up[1] * cy - fwd[1] * 15.0) * scale + proj.pos[1];
                                let vz = (p_right[2] * cx + p_up[2] * cy - fwd[2] * 15.0) * scale + proj.pos[2];
                                let pos = [vx, vy, vz];
                                let uv = crate::renderer::formats::resource::apply_texcoord_mods(
                                    env(i + j + 1, pos, [cx, cy]),
                                    pos,
                                    material_time,
                                    trail_mods,
                                );
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(vx, vy, vz);
                            }
                        }
                        glEnd();
                    }
                } else {
                    let inst = PolyBlendInstance::simple(proj.pos, spec.clone(), frames.clone(), 0.0);
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                }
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
                    && (imp.smoke_variant.is_none() || imp.ttl > 0.65)
                {
                    let beam_anim = if imp.color[0] > 0.8 && imp.color[2] > 0.8 {
                        &self.impact_anims.beam_sonic
                    } else if imp.color[2] > imp.color[0] {
                        &self.impact_anims.beam_blaster
                    } else {
                        &self.impact_anims.beam_mgun
                    };
                    if let Some((spec, frames)) = beam_anim {
                        let mut inst = PolyBlendInstance::simple(start, spec.clone(), frames.clone(), time_sec);
                        inst.end_origin = Some(imp.pos);
                        draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                }
                if imp.oil || imp.blood {
                    let variants = if imp.oil { &self.impact_anims.oil } else { &self.impact_anims.blood };
                    if opts.show_blood
                        && let Some(state) = imp.sprite.evaluate(time_sec, imp.pos, imp.ttl, 1.0, variants.len(), seed as u32)
                    {
                        draw_blood(state, variants[state.variant_idx]);
                    }
                    continue;
                }
                if imp.weapon_idx == Some(8) {
                    // Event 0x52 already started the scripted SonicCloud spray.
                    continue;
                }
                if imp.weapon_idx == Some(7) {
                    // Elektra (0x10017ef0) renders only the PulserRibbon curved sprite and
                    // bullet-hole decal (no plasma burst on impact).
                    continue;
                }
                let (variants, max_ttl) = match imp.weapon_idx {
                    // Bullet hitscan weapons (Pistol, MachineGun, Shotgun, Rifle) all emit
                    // SNAP_EVENT_BULLET_MARK (0x18 -> 5 in 0x1011b060); do not let Rifle's
                    // cyan color [0.35, 0.85, 1.0] fall through into the plasma branch.
                    Some(0 | 1 | 2 | 4) => (&self.impact_anims.smoke, 0.35f32),
                    Some(6) if !self.impact_anims.hb_exp.is_empty() => (&self.impact_anims.hb_exp, 0.55f32),
                    Some(5) if !self.impact_anims.rocket_exp.is_empty() => (&self.impact_anims.rocket_exp, 0.65f32),
                    Some(3) if !self.impact_anims.grenade_exp.is_empty() => (&self.impact_anims.grenade_exp, 0.45f32),
                    _ if imp.size >= 8.0 => (&self.impact_anims.explode, 0.45f32),
                    _ if imp.color[2] > imp.color[0] => (&self.impact_anims.plasma, 0.45f32),
                    _ => (&self.impact_anims.smoke, 0.35f32),
                };
                if !variants.is_empty() {
                    let seed = imp.smoke_variant.map_or(seed, |v| v as usize);
                    let (spec, frames) = &variants[seed % variants.len()];
                    let max_ttl = if imp.smoke_variant.is_some() { 1.0 } else { max_ttl };
                    let age = (max_ttl - imp.ttl).max(0.0);
                    if imp.smoke_variant.is_some() && age >= spec.frame_seconds * frames.len() as f32 { continue; }
                    let inst = PolyBlendInstance::simple(imp.pos, spec.clone(), frames.clone(), time_sec - age);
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
                let mut fan_start = 0;
                let alpha = self.spray_alpha.borrow();
                for e in effects.iter() {
                    match e {
                        MovingWorldEffect::ShockWave(wave) => {
                            if waves_drawn { continue; }
                            if let Some(material) = &self.impact_anims.shock_wave {
                                let normals = hand_view.map(ViewWeaponModel::fan_normals).unwrap_or_default();
                                wave.draw(material, cam_pos, opts.material_time.unwrap_or(time_sec),
                                    normals.get(fan_start..).unwrap_or_default(),
                                    alpha.get(fan_start / 4..).unwrap_or_default());
                                fan_start += 16;
                            }
                        }
                        MovingWorldEffect::BloodTrail(trail) => {
                            if opts.show_blood
                                && let Some(state) = trail.state(time_sec)
                                && let Some(texture) = self.impact_anims.blood_trail[usize::from(trail.oil)]
                            {
                                draw_blood(state, texture);
                            }
                        }
                    }
                }
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
    }}


    unsafe fn draw_mark_polygons(&self, polygons: &[SurfaceMarkPoly], time_sec: f32) { unsafe {
        for poly in polygons {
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
            for tri in poly.verts[1..].windows(2) {
                for (p, uv) in [poly.verts[0], tri[0], tri[1]] {
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(p[0], p[1], p[2]);
                }
            }
            glEnd();
            if has_xform { glPopMatrix(); }
        }
    }}


    pub(super) fn collect_dynamic_lights(&self, frame: &RenderFrame<'_>, ctf_visuals: Option<&[CtfFlagVisual; 2]>, projectiles: &[Projectile]) -> Vec<([f32; 3], f32, [f32; 3])> {
    let dlights: Vec<([f32; 3], f32, [f32; 3])> = if frame.opts.dynamic_lights {
        let mut list: Vec<([f32; 3], f32, [f32; 3])> = {
            let sprays = self.particle_sprays.borrow();
            sprays.iter().filter_map(|s| {
                let start = s.dlight_start_time?;
                if s.finished() { return None; }
                let radius = (1.0 - (frame.time_sec - start).max(0.0) * 0.25) * 200.0;
                (radius > 0.0).then_some((s.emitter_origin, radius, [1.0, 1.0, 1.0]))
            }).collect()
        };
        if let Some(visuals) = ctf_visuals {
            for visual in visuals {
                if let Some(dl) = visual.dlight {
                    list.push(dl);
                }
            }
        }
        if frame.opts.domination_active {
            for pt in &self.dom_points {
                if pt.owner_team == 1 {
                    list.push((pt.origin, 300.0, [16.0 / 255.0, 16.0 / 255.0, 1.0]));
                } else if pt.owner_team == 2 {
                    list.push((pt.origin, 300.0, [1.0, 16.0 / 255.0, 16.0 / 255.0]));
                }
            }
        }
        for proj in projectiles {
            // ClientInitializeWeaponMediaEntry (0x10016c80): HyperBlaster (6) has
            // flProjectile_light_radius = 0.0.
            let dl = match proj.weapon_idx {
                3 => Some((proj.pos, 300.0, [1.0, 0.498_039, 0.0])),
                5 => Some((proj.pos, 200.0, [1.0, 0.75, 0.0])),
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
        let muzzle_dlight_on = if frame.weapon.demo_time.is_some() {
            // ClientQueueWeaponModelAndEffect (0x100149b0): dlight fires within 20 ms of flFire_time
            // even when ThinkWeaponMachineGun ignores the shot during Stop.
            frame.weapon.demo_muzzle_dlight
        } else {
            frame.weapon.muzzle_flash || frame.weapon.fire_elapsed.is_some_and(|e| e <= 0.02)
        };
        if frame.opts.show_weapon && muzzle_dlight_on {
            let muzzle_col = muzzle_flash_color(frame.weapon.active_weapon);
            let (fwd, right, up) = (frame.cam_forward, frame.cam_right, frame.cam_up);
            let hand_sign = match frame.weapon.hand { 1 => -1.0, 2 => 0.0, _ => 1.0 };
            let mpos = if frame.weapon.demo_time.is_some() {
                frame.eff_cam_pos
            } else {
                [
                    frame.camera.pos[0] + fwd[0] * 16.0 + right[0] * (6.0 * hand_sign) + up[0] * -4.0,
                    frame.camera.pos[1] + fwd[1] * 16.0 + right[1] * (6.0 * hand_sign) + up[1] * -4.0,
                    frame.camera.pos[2] + fwd[2] * 16.0 + right[2] * (6.0 * hand_sign) + up[2] * -4.0,
                ]
            };
            let pulse = ((frame.time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
            list.push((mpos, pulse, muzzle_col));
        }
        let local_carrying_flag = (frame.opts.player_powerup_bits & (0x4 | 0x8)) != 0
            || ctf_visuals.as_ref().is_some_and(|v| {
                v.iter().any(|f| f.dlight.is_some() && !f.visible_in_first_person)
            });
        if !local_carrying_flag && (frame.opts.player_powerup_bits & (0x40 | 0x80 | 0x100)) != 0 {
            // `ClientEmitPlayerFlagTrailEffects` (0x1000efe0): flags (0x8/0x4) take priority over
            // powerups (0x40 Fatality > 0x80 Boomer > 0x100 Protector) and return early.
            let col = if (frame.opts.player_powerup_bits & 0x40) != 0 {
                [0.4, 0.93, 0.91]
            } else if (frame.opts.player_powerup_bits & 0x80) != 0 {
                [0.95, 0.82, 0.35]
            } else {
                [0.3, 0.92, 0.45]
            };
            let radius = 200.0 + ((frame.time_sec * 1000.0) as u32 & 0x1f) as f32;
            let origin = [frame.camera.pos[0], frame.camera.pos[1], frame.camera.pos[2] - PLAYER_EYE_HEIGHT + 25.0];
            list.push((origin, radius, col));
        }
        // ClientQueueWeaponModelAndEffect (100149b0) adds a light for
        // the predicted player's view weapon. Remote players instead
        // toggle the flash faces on their attached weapon (10011650).
        // CClientGame::ClientAddDynamicLight (0x100078a0) caps active dlights at 32.
        list.extend_from_slice(&self.replay_dlights);
        list.truncate(32);
        list
    } else {
        Vec::new()
    };
        dlights
    }

    pub(super) unsafe fn render_coronas_and_sprites(
        &self,
        frame: &RenderFrame<'_>,
        view: &[f32; 16],
        flare_dt: f32,
        right: [f32; 3],
        up: [f32; 3],
    ) -> bool { unsafe {
        let mut drew_poly_blend = false;
        let opts = frame.opts;
        let cam_pos = frame.camera.pos;
        let time_sec = frame.time_sec;
        // Depth-occluded coronas matching RendOGL ComputeDepthOccludedSpriteColor:
        // project center, sample GL_DEPTH_COMPONENT at (sx, sy), linearize,
        // fade out when occluded by >= 24 units in front of sprite, and fade smoothly.
        glDisable(GL_CULL_FACE);
        let mut proj = [0.0f32; 16];
        let mut viewport = [0 as c_int; 4];
        glGetFloatv(GL_PROJECTION_MATRIX, proj.as_mut_ptr());
        glGetIntegerv(GL_VIEWPORT, viewport.as_mut_ptr());
        let corona_frame = self.corona_frame.get().wrapping_add(1);
        self.corona_frame.set(corona_frame);
        let fade_step = (flare_dt * opts.corona_fade.max(0.0)).clamp(0.02, 1.0);

        // Precompute all depth-buffer visibility queries BEFORE issuing any sprite draws.
        // Coronas, teleporter sprays, and poly blends all run with glDepthMask(0), so the
        // depth buffer is invariant across all three passes. Batching the reads here means
        // only the very first glReadPixels triggers execute_queue().
        let mut corona_draws: Vec<(&SurfaceFlare, [f32; 3], [f32; 3], f32, Option<bool>)> = Vec::new();
        if opts.coronas {
            let surf_flares = self.flare_surfaces.iter()
                .map(|&idx| &self.surfaces[idx])
                .filter(|surf| !surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)))
                .filter_map(|surf| surf.flare.as_ref().map(|flare| (flare, surf.mover, surf.rotator)));
            let entity_flares = self.map_effect_flares.iter().map(|flare| {
                (flare, flare.attached_lift, flare.attached_rotator)
            });
            for (flare, mover, rotator) in surf_flares.chain(entity_flares) {
                if !flare.enabled { continue; }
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
                    for i in 0..3 { center[i] += lift.displacement()[i]; }
                }
                for i in 0..3 { center[i] += normal[i] * flare.offset; }
                let to_camera = std::array::from_fn::<_, 3, _>(|i| cam_pos[i] - center[i]);
                let distance = to_camera.iter().map(|v| v * v).sum::<f32>().sqrt();
                if distance <= 1.0 || !distance.is_finite() { continue; }
                let visible = point_depth_visibility(center, cam_pos, view, &proj, &viewport, self);
                corona_draws.push((flare, center, normal, distance, visible));
            }
        }

        let mut poly_blend_vis: Vec<(usize, [f32; 3], bool, bool)> = Vec::new();
        if !self.poly_blends.is_empty() {
            poly_blend_vis.reserve(self.poly_blends.len());
            for (idx, pb) in self.poly_blends.iter().enumerate() {
                if !pb.enabled { continue; }
                let attached = pb.attached_lift.is_some() || pb.attached_rotator.is_some();
                let live_origin = if attached {
                    let mut origin = pb.origin;
                    if let Some(lift) = pb.attached_lift.and_then(|i| self.lifts.get(i)) {
                        for k in 0..3 {
                            origin[k] += lift.displacement()[k];
                        }
                    }
                    if let Some(rot) = pb.attached_rotator.and_then(|i| self.rotators.get(i)) {
                        origin = rot.transform_point(origin, time_sec);
                    }
                    origin
                } else {
                    pb.origin
                };
                let visible = if pb.spec.no_depth_test && !pb.is_sky {
                    point_depth_visibility(live_origin, cam_pos, view, &proj, &viewport, self).unwrap_or(false)
                } else {
                    true
                };
                poly_blend_vis.push((idx, live_origin, attached, visible));
            }
        }

        glEnable(GL_BLEND);
        glBlendFunc(GL_ONE, GL_ONE);
        glDepthMask(0);
        glDisable(GL_DEPTH_TEST);
        glEnable(GL_TEXTURE_2D);
        for (flare, center, normal, distance, visible_opt) in corona_draws {
            let Some(visible) = visible_opt else { continue };
            let mut state = flare.occlusion.get();
            let next_alpha = state.alpha(corona_frame, time_sec, visible, opts.corona_fade);
            flare.occlusion.set(state);
            if next_alpha <= 0.001 { continue; }

            let style_rgb = if opts.light_styles {
                flare.light_style.map_or([1.0, 1.0, 1.0], |style_idx| {
                    if let Some(frames) = self.animated_light_styles.get(&style_idx)
                        && !frames.is_empty()
                    {
                        frames[(frame.lightstyle_tick.rem_euclid(frames.len() as i64)) as usize]
                    } else {
                        let s = self
                            .light_styles
                            .iter()
                            .find(|s| s.style_index == style_idx)
                            .map_or(1.0, |s| if s.on { 1.0 } else { 0.0 });
                        [s, s, s]
                    }
                })
            } else {
                [1.0, 1.0, 1.0]
            };
            let to_camera = std::array::from_fn::<_, 3, _>(|i| cam_pos[i] - center[i]);
            let break_fade = flare_fade_factor(flare.fade_start_time, flare.fade_end_time, time_sec);
            let normal_scale = if flare.emit_point { 1.0 } else {
                (to_camera[0] * normal[0] + to_camera[1] * normal[1] + to_camera[2] * normal[2]) / distance
            };
            let rgb: [f32; 3] = std::array::from_fn(|i|
                (flare.color[i] * style_rgb[i] * break_fade * normal_scale).clamp(0.0, 1.0) * next_alpha);
            glBindTexture(GL_TEXTURE_2D, flare.texture_id);
            glColor4f(rgb[0], rgb[1], rgb[2], 1.0);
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
                // The top of a corona samples v=0, as on spray billboards.
                let y = (1.0 - v * 2.0) * half_size;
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

        // PolyBlend & AnimPolyBlend client_effect / map_effect sprites
        if !poly_blend_vis.is_empty() {
            glEnable(GL_BLEND);
            glDepthMask(0);
            for (idx, live_origin, attached, visible) in poly_blend_vis {
                let pb = &self.poly_blends[idx];
                if pb.spec.no_depth_test && !pb.is_sky
                    && step_fade_alpha(&pb.fade_alpha, visible, fade_step) <= 0.001
                {
                    continue;
                }
                let r = pb.spec.width.max(pb.spec.height).max(8.0);
                let lo = live_origin.map(|v| v - r);
                let hi = live_origin.map(|v| v + r);
                let pvs_ok = frame.opts.no_vis
                    || self.point_visible_from_raw_leaf(frame.pvs_src, live_origin, frame.opts.portals);
                if pvs_ok && (frame.opts.no_cull || !aabb_outside_frustum(&frame.frustum_planes, lo, hi)) {
                    drew_poly_blend = true;
                }
                if attached {
                    let mut live = pb.clone();
                    live.origin = live_origin;
                    draw_poly_blend_instance(&live, cam_pos, frame.cam_right, frame.cam_up, self.sun_dir, time_sec);
                } else {
                    draw_poly_blend_instance(pb, cam_pos, frame.cam_right, frame.cam_up, self.sun_dir, time_sec);
                }
            }
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
        drew_poly_blend
    }}

    pub(super) unsafe fn render_sun_flares(&self, frame: &RenderFrame<'_>) -> f32 { unsafe {
    // Global SunFlares lens-flare chain (RendOGL.dll RenderGlobalSunFlareElements 0x20071d40)
    let mut sun_flare_dot = 0.0f32;
    if frame.opts.lens_flares && !self.sun_flare.is_empty() {
        let forward = frame.cam_forward;
        let dot = self.sun_dir[0] * forward[0]
            + self.sun_dir[1] * forward[1]
            + self.sun_dir[2] * forward[2];
        if dot > 0.2 {
            let sun_end = [
                frame.camera.pos[0] + self.sun_dir[0] * 2000.0,
                frame.camera.pos[1] + self.sun_dir[1] * 2000.0,
                frame.camera.pos[2] + self.sun_dir[2] * 2000.0,
            ];
            let visible = match self.collision.trace_world_brush_texture_info(
                frame.camera.pos,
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
                    frame.camera.pos[0] + self.sun_dir[0] * inv_dot * 5.0,
                    frame.camera.pos[1] + self.sun_dir[1] * inv_dot * 5.0,
                    frame.camera.pos[2] + self.sun_dir[2] * inv_dot * 5.0,
                ];
                let center_pt = [
                    frame.camera.pos[0] + forward[0] * 5.0,
                    frame.camera.pos[1] + forward[1] * 5.0,
                    frame.camera.pos[2] + forward[2] * 5.0,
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
                    let rx = [frame.cam_right[0] * half, frame.cam_right[1] * half, frame.cam_right[2] * half];
                    let uy = [frame.cam_up[0] * half, frame.cam_up[1] * half, frame.cam_up[2] * half];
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

        sun_flare_dot
    }}

    pub(super) unsafe fn render_break_flashes(&self, frame: &RenderFrame<'_>, right: [f32; 3], up: [f32; 3]) { unsafe {
    // Lamp-break flash: a brief corona matching the lamp's flare size/color that vanishes after a moment.
    {
        let mut flashes = self.break_flashes.borrow_mut();
        flashes.retain(|f| frame.time_sec - f.start_time < BREAK_FLASH_SECONDS && frame.time_sec >= f.start_time);
        if frame.opts.coronas && !flashes.is_empty() {
            glDisable(GL_DEPTH_TEST);
            glEnable(GL_BLEND);
            glBlendFunc(GL_ONE, GL_ONE);
            glDepthMask(0);
            glEnable(GL_TEXTURE_2D);
            for f in flashes.iter() {
                let to_camera = std::array::from_fn::<_, 3, _>(|i| frame.camera.pos[i] - f.center[i]);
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

    }}

    pub(super) unsafe fn render_debris_and_brass(&self, frame: &RenderFrame<'_>, dlights: &[([f32; 3], f32, [f32; 3])], flare_dt: f32, batch_shadows: &mut bool) { unsafe {
    // The client has already integrated these tumbling casings.
    if !self.replay_brass.is_empty() && let Some(model) = &self.cartridge_model {
        glEnable(GL_TEXTURE_2D);
        glBindTexture(GL_TEXTURE_2D, model.texture_id);
        apply_cull_mode(model.cull_mode);
        glPushMatrix();
        for &[x,y,z,a,b,c,d,e,f,g,h,i] in &self.replay_brass {
            let world = [a,b,c,0., d,e,f,0., g,h,i,0., x,y,z,1.];
            let eye_m = if let Some(view) = frame.captured_view {
                crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world)
            } else {
                let basis = [frame.cam_right, frame.cam_up, frame.cam_forward.map(|v| -v)];
                weapon_world_to_eye(world, basis, frame.eff_cam_pos)
            };
            glLoadIdentity();
            glMultMatrixf(eye_m.as_ptr());
            let (amb, direct, light) = self.sample_light_grid_and_dlights_scaled(
                [x,y,z], &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale);
            if frame.opts.enhanced_shadows {
                stencil_batch(&model.mesh.vertices, model.mesh.faces.iter().copied(), bone_light(&world, light));
                apply_cull_mode(model.cull_mode);
                *batch_shadows = true;
            }
            draw_lit_mesh::<true>(&model.mesh.vertices, &model.mesh.normals, &model.mesh,
                amb, direct, bone_light(&world, light), [1.; 3], false);
        }
        glPopMatrix();
        glDisable(GL_CULL_FACE);
        if frame.opts.enhanced_shadows { glDisable(GL_STENCIL_TEST); }
        glColor4f(1., 1., 1., 1.);
    }
    // Breakable debris fragments (GrenadeDebris.smd, ClientSpawnType6ModelFragment 0x100176b0).
    // Drawn opaque before surface marks and translucent particle sprays so burn marks and
    // additive/nearest fireballs are not overwritten or darkened.
    {
        let mut frags = self.debris_fragments.borrow_mut();
        if !frags.is_empty() {
            let step_dt = flare_dt.min(0.05);
            let mut i = 0;
            while i < frags.len() {
                if matches!(frags[i].kind, DebrisKind::Cartridge { .. }) {
                    // Shell casings step via LoadedMap::step_shell_casings on their simulation/demo clock.
                    i += 1;
                    continue;
                }
                frags[i].ttl -= step_dt;
                if frags[i].ttl <= 0.0 {
                    frags.swap_remove(i);
                    continue;
                }
                if matches!(frags[i].kind, DebrisKind::Explosion { .. }) {
                    // The lab advances the engine at 20 Hz. Snapshot times
                    // are quantized and only drive trajectory evaluation.
                    self.step_explosion_fragment(&mut frags[i], frame.time_sec, 0.05);
                    i += 1;
                    continue;
                }
                let vel_sq = frags[i].vel[0] * frags[i].vel[0]
                    + frags[i].vel[1] * frags[i].vel[1]
                    + frags[i].vel[2] * frags[i].vel[2];
                if vel_sq > 0.0 {
                    let previous_pos = frags[i].pos;
                    frags[i].vel[2] -= 800.0 * step_dt;
                    for axis in 0..3 {
                        let mut next = frags[i].pos;
                        next[axis] += frags[i].vel[axis] * step_dt;
                        if !self.point_solid(frags[i].pos) && self.point_solid(next) {
                            let was_falling = axis == 2 && frags[i].vel[2] < 0.0;
                            if !frags[i].bounced_once {
                                if matches!(frags[i].kind, DebrisKind::Gib(_) | DebrisKind::RobotGib(_)) {
                                    frags[i].bounced_once = true;
                                    // `ClientSpawnMovingModelWithRandomLifetime` (0x10011cf0) sets
                                    // `nBounce_sound_media_id = 0x21` (`Misc/gib_sound.wav`);
                                    // `ClientPlayObjectCollisionSound` (0x100173d0) plays it once on first bounce.
                                    self.pending_gib_sounds.borrow_mut().push(frags[i].pos);
                                    if frame.opts.show_blood && frame.opts.bullet_marks {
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
                                        let rad = 16.0 + (((lcg_next(&mut seed) >> 16) & 0x1f) as f32);
                                        self.break_seed.set(seed);
                                        let kind = if matches!(frags[i].kind, DebrisKind::RobotGib(_)) {
                                            SurfaceMarkKind::Oil
                                        } else {
                                            SurfaceMarkKind::Blood
                                        };
                                        self.project_surface_mark(hit_pos, normal, rad, kind, [1.0; 4]);
                                    }
                                }
                            }
                            let bounce = frags[i].restitution;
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
                    let emit_debris = frame.opts.smoke_trails && frags[i].kind == DebrisKind::Debris && frags[i].vel != [0.0; 3];
                    // OG ClientUpdateTrajectoryTrailEffects (0x10007f60) / ClientEmitTrajectoryMediaTrail
                    // (0x10007e50): emits BloodTrail0 (0x17) / BloodTrail1 (0x57) every 0.15s while
                    // moving, radius=20.0, life=2.0s, total descent=50.0,
                    // and stops after the first bounce (ClientHandleObjectBounce 0x100172b0 sets
                    // nCollision_mark_media_id = -1).
                    let emit_gib_trail = frame.opts.show_blood
                        && !frags[i].bounced_once
                        && matches!(frags[i].kind, DebrisKind::Gib(_) | DebrisKind::RobotGib(_))
                        && frags[i].vel != [0.0; 3];
                    if emit_gib_trail {
                        frags[i].trail_accum += step_dt;
                        if frags[i].trail_accum >= BloodTrail::INTERVAL {
                            frags[i].trail_accum -= BloodTrail::INTERVAL;
                            let lag = frags[i].trail_accum.min(step_dt);
                            let t = if step_dt > 0.0 { lag / step_dt } else { 0.0 };
                            let pos = std::array::from_fn(|a| frags[i].pos[a] + (previous_pos[a] - frags[i].pos[a]) * t);
                            let kind = if matches!(frags[i].kind, DebrisKind::RobotGib(_)) {
                                WorldEffectKind::OilTrail
                            } else {
                                WorldEffectKind::BloodTrail
                            };
                            self.spawn_world_effect(kind, pos, None, frame.time_sec - lag);
                        }
                    } else if emit_debris {
                        frags[i].trail_accum += step_dt;
                        if frags[i].trail_accum >= 0.06 {
                            frags[i].trail_accum -= 0.06;
                            let mut seed = self.break_seed.get();
                            let angle_deg = Self::timed_media_random_angle_deg(lcg_next(&mut seed) >> 16);
                            self.break_seed.set(seed);
                            // ClientUpdateTrajectoryTrailEffects (0x10007f60):
                            // debris uses media 0x22 flags=0x242 (growth nibble 4).
                            let (end_time, inv_duration) = Self::smoke_inv_duration(frame.time_sec, 0.4);
                            self.smoke_puffs.borrow_mut().push(SmokeTrailPuff {
                                pos: frags[i].pos,
                                radius: 30.0,
                                grow_per_frame: 4.0,
                                angle_deg,
                                start_time: frame.time_sec,
                                end_time,
                                inv_duration,
                                alpha: 0.4,
                                kind: SmokePuffKind::DebrisTrail,
                                last_step_time: None,
                            });
                        }
                    }
                }
                i += 1;
            }
            let mut drew_demo_cartridge = false;
            for f in frags.iter() {
                if matches!(f.kind, DebrisKind::Cartridge { .. }) {
                    if let Some(model) = self.cartridge_model.as_ref() {
                        let ([a, b, c], [d, e, g], [h, i, j]) = portal_angles_to_basis(f.angles);
                        let [x, y, z] = f.pos;
                        let world = [a, b, c, 0., -d, -e, -g, 0., h, i, j, 0., x, y, z, 1.];
                        let eye_m = if let Some(view) = frame.captured_view {
                            crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world)
                        } else {
                            let basis = [frame.cam_right, frame.cam_up, frame.cam_forward.map(|v| -v)];
                            weapon_world_to_eye(world, basis, frame.eff_cam_pos)
                        };
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        apply_cull_mode(model.cull_mode);
                        glPushMatrix();
                        glLoadIdentity();
                        glMultMatrixf(eye_m.as_ptr());
                        let (amb, direct, light) = self.sample_light_grid_and_dlights_scaled(
                            [x, y, z], &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale);
                        if frame.opts.enhanced_shadows {
                            stencil_batch(&model.mesh.vertices, model.mesh.faces.iter().copied(), bone_light(&world, light));
                            apply_cull_mode(model.cull_mode);
                            *batch_shadows = true;
                        }
                        draw_lit_mesh::<true>(&model.mesh.vertices, &model.mesh.normals, &model.mesh,
                            amb, direct, bone_light(&world, light), [1.; 3], false);
                        glPopMatrix();
                        glDisable(GL_CULL_FACE);
                        glColor4f(1., 1., 1., 1.);
                        drew_demo_cartridge = true;
                    }
                    continue;
                }
                let frag_model = match f.kind {
                    DebrisKind::Debris | DebrisKind::Explosion { .. } => self.debris_model.as_ref(),
                    DebrisKind::Cartridge { .. } => None,
                    DebrisKind::Gib(idx) => self.gib_models.get(idx),
                    DebrisKind::RobotGib(idx) => self.robot_gib_models.get(idx).or_else(|| self.gib_models.get(idx)),
                };
                if let Some(model) = frag_model {
                    if matches!(f.kind, DebrisKind::Explosion { .. }) {
                        let ([a,b,c], [d,e,g], [h,i,j]) = portal_angles_to_basis(f.angles);
                        let [x,y,z] = f.pos;
                        let world = [a,b,c,0., -d,-e,-g,0., h,i,j,0., x,y,z,1.];
                        let eye_m = if let Some(view) = frame.captured_view {
                            crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world)
                        } else {
                            let basis = [frame.cam_right, frame.cam_up, frame.cam_forward.map(|v| -v)];
                            weapon_world_to_eye(world, basis, frame.eff_cam_pos)
                        };
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        apply_cull_mode(model.cull_mode);
                        glPushMatrix();
                        glLoadIdentity();
                        glMultMatrixf(eye_m.as_ptr());
                        if frame.opts.enhanced_shadows {
                            let light = self.sample_light_grid_and_dlights_255(
                                [x, y, z], dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale,
                            ).2;
                            stencil_batch(&model.mesh.vertices, model.mesh.faces.iter().copied(), bone_light(&world, light));
                            *batch_shadows = true;
                            apply_cull_mode(model.cull_mode);
                        }
                        // GrenadeDebris uses RgbGen Identity.
                        glColor4f(1., 1., 1., 1.);
                        draw_smd_triangles(&model.mesh.vertices, &model.mesh);
                        glPopMatrix();
                        glDisable(GL_CULL_FACE);
                        if frame.opts.enhanced_shadows {
                            glDisable(GL_STENCIL_TEST);
                        }
                        glColor4f(1., 1., 1., 1.);
                        continue;
                    }
                    let (amb, dir_col, _) = self.sample_light_grid_and_dlights_scaled(f.pos, &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale);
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
            if drew_demo_cartridge && frame.opts.enhanced_shadows {
                glDisable(GL_STENCIL_TEST);
            }
            glDisable(GL_BLEND);
            glDepthMask(1);
            glColor4f(1.0, 1.0, 1.0, 1.0);
        }
    }

    }}

    pub(super) unsafe fn render_surface_marks_and_waves(&self, frame: &RenderFrame<'_>, wave_order: &[usize], wave_normals: &[[f32; 3]]) { unsafe {
    // Projected surface marks (ClientRenderAndExpireMarks 0x1000b200) and HBExpWave rings.
    // Drawn before particle sprays so multiplicative burn marks do not darken explosion sparks/fire.
    {
        let mut marks = self.surface_marks.borrow_mut();
        marks.retain(|m| frame.time_sec <= m.spawn_time + m.lifetime);
        let mut waves = self.hb_waves.borrow_mut();
        waves.retain(|w| frame.time_sec < w.start_time + w.duration);
        if (frame.opts.bullet_marks && !marks.is_empty()) || !waves.is_empty() {
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDepthMask(0);
            glEnable(GL_TEXTURE_2D);
            if frame.opts.bullet_marks && !marks.is_empty() {
                glEnable(GL_POLYGON_OFFSET_FILL);
                glPolygonOffset(-1.0, -1.0);
                let mut last_tex = 0u32;
                let mut last_alpha_blend = true;
                for mark in marks.iter_mut() {
                    if mark.fade_alpha_only && !frame.opts.show_blood { continue; }
                    if mark.tex_id == 0 {
                        continue;
                    }
                    self.update_pool_geometry(mark, frame.time_sec);
                    if mark.fade_alpha_only != last_alpha_blend {
                        if mark.fade_alpha_only {
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        } else {
                            // Effectors/MARK.ses & weapon_actions.ses: S/bullet_mrk, S/burn_med_mrk, HB_mark.
                            glBlendFunc(GL_ZERO, GL_ONE_MINUS_SRC_COLOR);
                        }
                        last_alpha_blend = mark.fade_alpha_only;
                    }
                    let remaining = (mark.spawn_time + mark.lifetime) - frame.time_sec;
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
                    if let (Some((src, _)), Some(vis)) = (frame.pvs_src, self.visibility.as_ref()) {
                        for poly in &mark.polygons {
                            if poly.cluster.is_none_or(|dst| vis.is_visible(src, dst)) {
                                self.draw_mark_polygons(std::slice::from_ref(poly), frame.time_sec);
                            }
                        }
                    } else {
                        self.draw_mark_polygons(&mark.polygons, frame.time_sec);
                    }
                }
                if !last_alpha_blend {
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                }
                glDisable(GL_POLYGON_OFFSET_FILL);
            }
            if !waves.is_empty() {
                // ClientSpawnSpriteEffectAndSound (0x10017e20) sets nSprite_kind = 2,
                // so ClientUpdateAndQueueSpriteEffects (0x10014010) projects HBExpWave
                // via ClientProjectSurfaceMark rather than drawing an unclipped quad.
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                glEnable(GL_POLYGON_OFFSET_FILL);
                glPolygonOffset(-1.0, -1.0);
                let mut last_tex = 0u32;
                for w in waves.iter_mut() {
                    if w.last_step_time != Some(frame.time_sec) {
                        w.radius += w.grow_per_frame;
                        w.last_step_time = Some(frame.time_sec);
                    }
                    let age = (frame.time_sec - w.start_time).max(0.0);
                    let frac = (age / w.duration).clamp(0.0, 1.0);
                    let r = w.radius;
                    let c0 = f32::from((w.color[0].clamp(0.0, 1.0) * 255.0).trunc() as u8) * (1.0 / 255.0);
                    let c1 = f32::from((w.color[1].clamp(0.0, 1.0) * 255.0).trunc() as u8) * (1.0 / 255.0);
                    let c2 = f32::from((w.color[2].clamp(0.0, 1.0) * 255.0).trunc() as u8) * (1.0 / 255.0);
                    let alpha = (w.color[3] * (1.0 - frac)).clamp(0.0, 1.0);
                    let alpha_b = f32::from((alpha * 255.0).trunc() as u8) * (1.0 / 255.0);
                    if alpha_b <= 0.0 || w.tex_id == 0 {
                        continue;
                    }
                    let polys = self.clip_surface_mark_polys_exact(w.origin, w.normal, r, axis_sin_cos(w.rot_angle));
                    if polys.is_empty() {
                        continue;
                    }
                    if w.tex_id != last_tex {
                        glBindTexture(GL_TEXTURE_2D, w.tex_id);
                        last_tex = w.tex_id;
                    }
                    glColor4f(c0, c1, c2, alpha_b);
                    self.draw_mark_polygons(&polys, frame.time_sec);
                }
                glDisable(GL_POLYGON_OFFSET_FILL);
            }
            glDepthMask(1);
            glDisable(GL_BLEND);
            glColor4f(1.0, 1.0, 1.0, 1.0);
        }
    }

    // ShockWave sorts before the spray batches. Its alpha therefore
    // comes from the previous frame, even when SonicCloud is active.
    if frame.opts.particles && !wave_order.is_empty()
        && let Some(material) = &self.impact_anims.shock_wave
    {
        let effects = self.world_effects.borrow();
        let alpha = self.spray_alpha.borrow();
        glEnable(GL_BLEND);
        glDepthMask(0);
        for (slot, &index) in wave_order.iter().enumerate() {
            if let MovingWorldEffect::ShockWave(wave) = &effects[index] {
                wave.draw(material, frame.camera.pos, frame.opts.material_time.unwrap_or(frame.time_sec),
                    wave_normals.get(slot * 16..).unwrap_or_default(),
                    alpha.get(slot * 4..).unwrap_or_default());
            }
        }
        glDepthMask(1);
        glDisable(GL_BLEND);
        glColor4f(1., 1., 1., 1.);
    }

    }}

    pub(super) fn step_particle_sprays(&self, frame: &RenderFrame<'_>, flare_dt: f32) {
        // Recorded effectors still advance on Low (cg_NoParticles=1).
        let mut sprays = self.particle_sprays.borrow_mut();
        sprays.retain(|s| !s.finished());
        let advance_sprays = frame.opts.particles || frame.weapon.demo_time.is_some();
        if !sprays.is_empty() && (advance_sprays || sprays.iter().any(|s| s.player_spawn)) {
            for spray in sprays.iter_mut() {
                if !spray.enabled || (!advance_sprays && !spray.player_spawn) {
                    continue;
                }
                if spray.attached_lift.is_some() || spray.attached_rotator.is_some() {
                    let mut origin = spray.base_origin;
                    if let Some(lift) = spray.attached_lift.and_then(|i| self.lifts.get(i)) {
                        for k in 0..3 {
                            origin[k] += lift.displacement()[k];
                        }
                    }
                    if let Some(rot) = spray.attached_rotator.and_then(|i| self.rotators.get(i)) {
                        origin = rot.transform_point(origin, frame.time_sec);
                    }
                    spray.emitter_origin = origin;
                }
                spray.step_with_time(flare_dt, frame.material_time, &mut self.spray_rng.borrow_mut());
            }
        }
    }

    pub(super) unsafe fn render_particle_sprays_range(
        &self,
        frame: &RenderFrame<'_>,
        right: [f32; 3],
        up: [f32; 3],
        min_sort: i32,
        max_sort_exclusive: i32,
    ) -> bool { unsafe {
        self.render_particle_sprays_in_view(
            frame.material_time,
            frame.weapon.demo_time.is_some(),
            frame.opts,
            frame.captured_view,
            right,
            up,
            min_sort,
            max_sort_exclusive,
            true,
            frame.walls.as_ref(),
            |lo, hi| {
                aabb_outside_frustum(&frame.frustum_planes, lo, hi)
                    || aabb_behind_clip_plane(frame.far_plane, lo, hi)
            },
        )
    }}

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) unsafe fn render_particle_sprays_in_view(
        &self,
        material_time: f32,
        demo_time_active: bool,
        opts: &RenderOptions,
        view_matrix: Option<[f32; 16]>,
        right: [f32; 3],
        up: [f32; 3],
        min_sort: i32,
        max_sort_exclusive: i32,
        record_spray_alpha: bool,
        walls: Option<&super::WallOccluders>,
        cull_outside: impl Fn([f32; 3], [f32; 3]) -> bool,
    ) -> bool { unsafe {
        let mut drew_any = false;
    {
        let sprays = self.particle_sprays.borrow();
        let advance_sprays = opts.particles || demo_time_active;
        if !sprays.is_empty() && (advance_sprays || sprays.iter().any(|s| s.player_spawn)) {
            let mut order: Vec<usize> = (0..sprays.len())
                .filter(|&i| {
                    let s = sprays[i].config.sort_order;
                    s >= min_sort && s < max_sort_exclusive
                })
                .collect();
            if order.is_empty() {
                return false;
            }
            order.sort_by_key(|&i| sprays[i].config.sort_order);
            glEnable(GL_BLEND);
            glDepthMask(0);
            for idx in order {
                let spray = &sprays[idx];
                if !spray.enabled || (!opts.particles && !spray.player_spawn) || spray.particles.is_empty() { continue; }
                let simple = |mode| matches!(mode, ParticleSprayMode::Lines | ParticleSprayMode::Points);
                let secondary = spray.config.collide_plane.as_ref().map(|c| &c.sparks);
                // Line and point widths are screen-space; the world bounds
                // only enclose their centerlines, so keep them at wall edges.
                let use_wall = !simple(spray.config.mode) && !secondary.is_some_and(|s| simple(s.mode));
                if !opts.no_cull && spray.outside_view(|lo, hi| {
                    cull_outside(lo, hi)
                        || (use_wall && walls.is_some_and(|w| w.hides(lo, hi)))
                }) { continue; }
                glBlendFunc(spray.config.blend_src, spray.config.blend_dst);
                let separate = !simple(spray.config.mode) && secondary.is_some_and(|s| simple(s.mode));
                let render_stage = |is_spark: bool,
                                    mode: ParticleSprayMode,
                                    smooth: bool,
                                    size: f32,
                                    segm_offs: f32,
                                    segms_max: usize| {
                    // A map client_effect has no beam endpoint. Its pool
                    // still advances, but it cannot draw a free spray.
                    if mode == ParticleSprayMode::Beam && spray.client_effect.is_some() { return; }
                    let mut active = spray.particles.iter().rev().filter(|p| !separate || p.is_spark == is_spark).peekable();
                    if active.peek().is_none() { return; }
                    if !simple(mode) {
                        let texture = spray.config.sequence.as_ref().and_then(|seq| {
                            let i = crate::renderer::formats::resource::wall_sequence_frame(
                                material_time, seq.frame_seconds, spray.sequence_ids.len())?;
                            spray.sequence_ids.get(i).copied()
                        }).filter(|&id| id != 0).unwrap_or(spray.texture_id);
                        if texture != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, texture);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                        }
                        // RendOGL 2002dd70 combines the camera axes once,
                        // then scales the four corners only when size changes.
                        let top_left: [f32; 3] = std::array::from_fn(|i| up[i] - right[i]);
                        let top_right: [f32; 3] = std::array::from_fn(|i| up[i] + right[i]);
                        let corners = [top_left, top_right, top_left.map(|v| -v), top_right.map(|v| -v)];
                        let mut previous_size = f32::NAN;
                        let mut offsets = [[0.0; 3]; 4];
                        // Keep small segment offsets in emitter space until
                        // the modelview transform, even far from world zero.
                        let [x, y, z] = spray.emitter_origin;
                        glPushMatrix();
                        if let Some(view) = view_matrix {
                            let mut world = [0.; 16];
                            world[0] = 1.;
                            world[5] = 1.;
                            world[10] = 1.;
                            world[12..].copy_from_slice(&[x,y,z,1.]);
                            glLoadIdentity();
                            glMultMatrixf(crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world).as_ptr());
                        } else { glTranslatef(x, y, z); }
                        let mut alpha = self.spray_alpha.borrow_mut();
                        let mut cursor = 0;
                        glBegin(GL_TRIANGLES);
                        for p in active {
                            let [r, g, b, a] = spray.config.fixed_rgba.unwrap_or_else(||
                                p.color.map(packed_light));
                            glColor4f(r, g, b, a);
                            if previous_size != p.size {
                                offsets = corners.map(|corner| corner.map(|v| v * (p.size * 0.5)));
                                previous_size = p.size;
                            }
                            let (mode, stack, spacing, limit) = if p.is_spark && let Some(s) = secondary {
                                (s.mode, s.stack_size, s.segm_offs, s.segms_max)
                            } else {
                                (mode, spray.config.stack_size, segm_offs, segms_max)
                            };
                            let (start, step, num_segs) = if mode == ParticleSprayMode::Polygons {
                                (p.position, [0.0; 3], 1)
                            } else {
                                p.segments(stack, spacing, limit)
                            };
                            let mut seg_pos = start;
                            for _ in 0..num_segs {
                                // A later ShockWave batch consumes the separate color
                                // buffer. Preserve its untouched tail across draws.
                                if record_spray_alpha && cursor < 256 * 4 {
                                    if cursor < alpha.len() { alpha[cursor] = a; } else { alpha.push(a); }
                                    cursor += 1;
                                }
                                let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                                // Keep the upper-left to lower-right diagonal and
                                // submit each triangle's lower corner first. Even a
                                // cyclic shift changes texel rounding on clipped snow.
                                for i in [2, 0, 1, 3, 0, 2] {
                                    let (u, v) = uv[i];
                                    let offset = offsets[i];
                                    glTexCoord2f(u, v);
                                    glVertex3f(
                                        seg_pos[0] + offset[0],
                                        seg_pos[1] + offset[1],
                                        seg_pos[2] + offset[2],
                                    );
                                }
                                seg_pos[0] += step[0];
                                seg_pos[1] += step[1];
                                seg_pos[2] += step[2];
                            }
                        }
                        glEnd();
                        glPopMatrix();
                        return;
                    }
                    glDisable(GL_TEXTURE_2D);
                    let is_lines = mode == ParticleSprayMode::Lines;
                    let [x, y, z] = spray.emitter_origin;
                    glPushMatrix();
                    glTranslatef(x, y, z);
                    if is_lines {
                        if smooth { glEnable(GL_LINE_SMOOTH); }
                        glLineWidth(size.max(1.0));
                        glBegin(GL_LINES);
                    } else {
                        if smooth { glEnable(GL_POINT_SMOOTH); }
                        glPointSize(size.max(1.0));
                        glBegin(GL_POINTS);
                    }
                    // 20076f50 draws the complete active list once for
                    // point/line sprays, including collision sparks.
                    for p in active {
                        if is_lines {
                            glColor4f(p.prev_color[0], p.prev_color[1], p.prev_color[2], p.prev_color[3]);
                            glVertex3f(p.history[0][0], p.history[0][1], p.history[0][2]);
                        }
                        glColor4f(p.color[0], p.color[1], p.color[2], p.color[3]);
                        glVertex3f(p.position[0], p.position[1], p.position[2]);
                    }
                    glEnd();
                    glPopMatrix();
                    if is_lines {
                        glLineWidth(1.0);
                        if smooth { glDisable(GL_LINE_SMOOTH); }
                    } else {
                        glPointSize(1.0);
                        if smooth { glDisable(GL_POINT_SMOOTH); }
                    }
                };
                let cfg = &spray.config;
                drew_any = true;
                render_stage(false, cfg.mode, cfg.smooth, cfg.size, cfg.segm_offs, cfg.segms_max);
                if separate && let Some(s) = secondary {
                    render_stage(true, s.mode, s.smooth, s.size, s.segm_offs, s.segms_max);
                }
            }
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
        drew_any
    }

    }}

    pub(super) unsafe fn render_smoke_puffs(
        &self,
        frame: &RenderFrame<'_>,
        flare_dt: f32,
        right: [f32; 3],
        up: [f32; 3],
        batch_shadows: bool,
    ) { unsafe {
        if !frame.opts.particles {
            return;
        }
        let has_live = !self.smoke_puffs.borrow().is_empty();
        let has_replay = !self.replay_smoke.is_empty();
        if !has_live && !has_replay {
            return;
        }

        // Match RenderQueuedBillboardsAndBeamQuads (0x20046ca0) billboard corner & basis path.
        let forward = frame.model_basis[2].map(|v| -v);
        let draw_smoke_billboard = |pos: [f32; 3], radius: f32, angle_deg: f32, rgba: [u8; 4], tex: u32| {
            if tex != 0 {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, tex);
            } else {
                glDisable(GL_TEXTURE_2D);
            }
            glColor4f(
                f32::from(rgba[0]) * (1.0 / 255.0),
                f32::from(rgba[1]) * (1.0 / 255.0),
                f32::from(rgba[2]) * (1.0 / 255.0),
                f32::from(rgba[3]) * (1.0 / 255.0),
            );
            let (br, bu) = if angle_deg == 0.0 {
                // Zero angle uses the view's lateral (left) axis (0x20046d3d).
                (right.map(|v| -v * radius), up.map(|v| v * radius))
            } else {
                let bu = super::super::particles::teleporter::rotate_vector_around_axis(forward, up, angle_deg);
                let br = [
                    forward[1] * bu[2] - forward[2] * bu[1],
                    forward[2] * bu[0] - forward[0] * bu[2],
                    forward[0] * bu[1] - forward[1] * bu[0],
                ];
                (br.map(|v| v * radius), bu.map(|v| v * radius))
            };
            let uvs = [(0.0f32, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
            let corners = uvs.map(|(u, v)| billboard_corner(pos, br, bu, u, v));
            glBegin(GL_TRIANGLES);
            for i in [0, 1, 2, 0, 2, 3] {
                let (u, v) = uvs[i];
                let [x, y, z] = corners[i];
                glTexCoord2f(u, v);
                glVertex3f(x, y, z);
            }
            glEnd();
        };

        // RendOGL 0x200762a0 leaves GL_STENCIL_TEST (GL_ALWAYS/1, GL_DECR) active until
        // DrawStencilShadowFullscreenOverlay (0x20076670), so smoke sprites decrement stencil.
        if frame.opts.enhanced_shadows && batch_shadows {
            glEnable(GL_STENCIL_TEST);
            glStencilFunc(GL_ALWAYS, 1, 0xff);
            glStencilOp(GL_KEEP, GL_KEEP, GL_DECR);
        }
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        glDepthMask(0);

        if has_live {
            let mut puffs = self.smoke_puffs.borrow_mut();
            // ClientUpdateAndQueueSpriteEffects (0x10014063): expire at end_time <= now or radius == 0.
            puffs.retain(|p| p.end_time > frame.time_sec && p.radius != 0.0);
            let step_dt = flare_dt.min(0.05);
            let bubble_tex = self.impact_anims.water_bubble.as_ref().and_then(|(_, f)| f.first().copied()).unwrap_or(0);
            for p in puffs.iter_mut() {
                if p.kind == SmokePuffKind::Bubble {
                    p.pos[2] += 6.0 * step_dt;
                } else {
                    step_smoke_puff_radius(p, frame.time_sec);
                }
                let frac = ((frame.time_sec - p.start_time) * p.inv_duration).clamp(0.0, 1.0);
                let tex = match p.kind {
                    SmokePuffKind::SmokeGrey => {
                        select_smoke_variant(&self.smoke_grey_sp_textures, frac)
                    }
                    SmokePuffKind::DebrisTrail => {
                        select_smoke_variant(&self.smoke_debris_sp_textures, frac)
                    }
                    SmokePuffKind::Bubble => bubble_tex,
                };
                let rgba = smoke_puff_rgba(p.alpha, frac);
                if rgba[3] == 0 {
                    continue;
                }
                draw_smoke_billboard(p.pos, p.radius, p.angle_deg, rgba, tex);
            }
        }

        if has_replay {
            for s in &self.replay_smoke {
                let list = if s.is_debris {
                    &self.smoke_debris_sp_textures
                } else {
                    &self.smoke_grey_sp_textures
                };
                let tex = list.get(s.variant).copied().unwrap_or(0);
                draw_smoke_billboard(s.pos, s.radius, s.angle_deg, s.rgba, tex);
            }
        }

        glDepthMask(1);
        glDisable(GL_BLEND);
        glColor4f(1.0, 1.0, 1.0, 1.0);
        if frame.opts.enhanced_shadows && batch_shadows {
            glDisable(GL_STENCIL_TEST);
        }
    }}

    pub(super) unsafe fn render_shadow_and_wake_marks(&self, frame: &RenderFrame<'_>) { unsafe {
    // ShadowMark (0x40, ClientProjectObjectShadowMark 0x1000f5d0) +
    // WakeMark (0x3f, ClientEmitPlayerMuzzleOrWaterEffect 0x1000f840)
    {
        let has_shadow = self.impact_anims.mark_shadow != 0;
        let has_wake = self.impact_anims.mark_wake != 0;
        if has_shadow || has_wake {
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDepthMask(0);
            glEnable(GL_TEXTURE_2D);
            if has_shadow && frame.opts.show_shadows && !frame.opts.enhanced_shadows {
                // Effectors/MARK.ses: ShadowMark uses Blend 'ZERO ONE_MINUS_SRC_COLOR'.
                // OG ClientProjectObjectShadowMark (0x1000f5d0) disables ShadowMark when
                // stencil shadows (`r_shadows` / `enhanced_shadows`) are active.
                glBlendFunc(GL_ZERO, GL_ONE_MINUS_SRC_COLOR);
                glBindTexture(GL_TEXTURE_2D, self.impact_anims.mark_shadow);
                let draw_shadow = |x: f32, y: f32, z: f32, f: f32, yaw_deg: f32| {
                    let (sy, cy) = yaw_deg.to_radians().sin_cos();
                    let r = 34.0f32;
                    let rx = cy * r;
                    let ry = sy * r;
                    let ux = -sy * r;
                    let uy = cy * r;
                    let fb = f32::from((f.clamp(0.0, 1.0) * 255.0).trunc() as u8) * (1.0 / 255.0);
                    glColor4f(fb, fb, fb, 1.0);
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
                if frame.opts.third_person_player_death.is_none() {
                    let (sx, sy, sz, yaw, trace_dist) = if let Some((pfeet, pyaw, _, _)) = frame.opts.third_person_player {
                        (pfeet[0], pfeet[1], pfeet[2] + 2.0, pyaw + 90.0, 128.0)
                    } else {
                        (frame.camera.pos[0], frame.camera.pos[1], frame.camera.pos[2], 0.0, 183.0)
                    };
                    let start = [sx, sy, sz];
                    let end = [sx, sy, sz - trace_dist];
                    if let Ok(hit) = self.trace_world_box(start, end, [-15.0, -15.0, 0.0], [15.0, 15.0, 2.0])
                        && hit.fraction < 1.0
                    {
                        let z = start[2] + (end[2] - start[2]) * hit.fraction + 1.0;
                        let f = (1.0 - hit.fraction).clamp(0.0, 1.0);
                        draw_shadow(sx, sy, z, f, yaw);
                    }
                }
                glEnable(GL_POLYGON_OFFSET_FILL);
                glPolygonOffset(-1.0, -1.0);
                let bots = self.bots.iter().filter(|bot| bot.health > 0)
                    .filter(|bot| {
                        // Sample inside the actor; grounded feet can lie in a solid leaf.
                        let [x, y, z] = bot.feet;
                        frame.opts.no_vis || self.point_visible_from_raw_leaf(
                            frame.raw_pvs_cam_leaf, [x, y, z + 24.0], frame.opts.portals,
                        )
                    })
                    .map(|bot| (bot.feet, bot.yaw));
                let recorded = self.demo_entities.iter().filter(|_| !frame.opts.no_mesh_model)
                    .filter_map(super::shadows::demo_shadow_caster);
                for (feet, yaw) in bots.chain(recorded) {
                    if let Some((pos, normal, f)) = super::shadows::trace_actor_shadow(
                        feet, |a, b, min, max| self.trace_world_box(a, b, min, max).ok(),
                    )
                    {
                        let fb = f32::from((f.clamp(0.0, 1.0) * 255.0).trunc() as u8) * (1.0 / 255.0);
                        glColor4f(fb, fb, fb, 1.0);
                        // Rounding yaw to f32 radians shifts the clipped
                        // floor UVs even for a quarter turn.
                        let polys = self.clip_surface_mark_polys_exact(
                            pos, normal, 34.0, axis_sin_cos(yaw),
                        );
                        self.draw_mark_polygons(&polys, frame.time_sec);
                    }
                }
                glDisable(GL_POLYGON_OFFSET_FILL);
            }
            if has_wake && frame.opts.water_splashes {
                use crate::frontend::gl_backend::{
                    GL_CLAMP_TO_EDGE, GL_REPEAT, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T,
                };
                use crate::renderer::formats::resource::apply_texcoord_mods;
                // Effectors/MARK.ses: WakeMark uses blend 'ONE ONE', ClampTexCoords,
                // two counter-rotating/stretching layers, and wave brightness.
                glBlendFunc(GL_ONE, GL_ONE);
                glBindTexture(GL_TEXTURE_2D, self.impact_anims.mark_wake);
                let player_feet = [frame.camera.pos[0], frame.camera.pos[1], frame.camera.pos[2] - 50.0];
                let wake_positions: Vec<[f32; 3]> = std::iter::once(player_feet)
                    .chain(self.bots.iter().filter(|b| b.health > 0).map(|b| b.feet))
                    .filter_map(|feet| {
                        ((self.point_contents([feet[0], feet[1], feet[2] + 4.0]) & 0x38) != 0
                            && (self.point_contents([feet[0], feet[1], feet[2] + 55.0]) & 0x38) == 0)
                            .then(|| {
                                self.collision
                                    .trace_world_brushes(
                                        [feet[0], feet[1], feet[2] + 55.0],
                                        [feet[0], feet[1], feet[2] + 4.0],
                                        [0.0; 3],
                                        [0.0; 3],
                                        self.first_node,
                                        0x38,
                                    )
                                    .ok()
                                    .filter(|hit| hit.fraction < 1.0)
                                    .map(|hit| [feet[0], feet[1], (feet[2] + 55.0) - 51.0 * hit.fraction + 0.5])
                            })
                            .flatten()
                    })
                    .collect();
                if !wake_positions.is_empty() {
                    if self.impact_anims.mark_wake_layers.is_empty() {
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBegin(GL_QUADS);
                        for center in &wake_positions {
                            for (dx, dy, u, v) in [
                                (-32.0, -32.0, 0.0, 0.0),
                                (-32.0, 32.0, 0.0, 1.0),
                                (32.0, 32.0, 1.0, 1.0),
                                (32.0, -32.0, 1.0, 0.0),
                            ] {
                                glTexCoord2f(u, v);
                                glVertex3f(center[0] + dx, center[1] + dy, center[2]);
                            }
                        }
                        glEnd();
                    } else {
                        let all_clamped = self.impact_anims.mark_wake_layers.iter().all(|l| l.clamp_tex_coords);
                        if all_clamped {
                            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
                        }
                        for layer in &self.impact_anims.mark_wake_layers {
                            if !all_clamped && layer.clamp_tex_coords {
                                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
                            }
                            let bright = layer
                                .rgb_wave
                                .map(|w| w.eval(frame.material_time).clamp(0.0, 1.0))
                                .unwrap_or(1.0);
                            glColor4f(bright, bright, bright, 1.0);
                            glBegin(GL_QUADS);
                            for center in &wake_positions {
                                for (dx, dy, u, v) in [
                                    (-32.0, -32.0, 0.0, 0.0),
                                    (-32.0, 32.0, 0.0, 1.0),
                                    (32.0, 32.0, 1.0, 1.0),
                                    (32.0, -32.0, 1.0, 0.0),
                                ] {
                                    let pos = [center[0] + dx, center[1] + dy, center[2]];
                                    let uv = apply_texcoord_mods([u, v], pos, frame.material_time, &layer.tc_mods);
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(pos[0], pos[1], pos[2]);
                                }
                            }
                            glEnd();
                            if !all_clamped && layer.clamp_tex_coords {
                                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
                                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
                            }
                        }
                        if all_clamped {
                            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
                            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
                        }
                    }
                }
            }
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
    }

    }}

    pub(super) unsafe fn render_curved_effects(&self, frame: &RenderFrame<'_>) { unsafe {
    if frame.opts.particles {
        let mut curved = self.curved_effects.borrow_mut();
        for c in curved.iter_mut() {
            if (c.flags & 0x10) != 0 && (frame.time_sec - c.start_time) / c.duration.max(1e-4) > 0.75 {
                c.flags ^= 0x10;
                c.start_time = frame.time_sec;
            }
        }
        curved.retain(|c| frame.time_sec < c.start_time + c.duration);
        if !curved.is_empty() {
            glDisable(GL_CULL_FACE);
            glEnable(GL_BLEND);
            glDepthMask(0);
            for (c_idx, c) in curved.iter_mut().enumerate() {
                // ClientUpdateCurvedSpriteEffect (0x10013670): integrate control points
                // and radius once per client frame with disp = dt*dt*0.5 + dt.
                if c.last_step_time != Some(frame.time_sec) {
                    let dt = c.fixed_step.unwrap_or_else(|| match c.last_step_time {
                        Some(prev) => (f64::from(frame.time_sec) - f64::from(prev)).clamp(0.0, 0.1),
                        None => (f64::from(frame.time_sec) - f64::from(c.start_time)).clamp(0.0, 0.1),
                    });
                    let disp = dt * dt * 0.5 + dt;
                    for k in 0..3 {
                        c.p1[k] = (f64::from(c.p1[k]) + disp * f64::from(c.v1[k])) as f32;
                        c.p2[k] = (f64::from(c.p2[k]) + disp * f64::from(c.v2[k])) as f32;
                    }
                    c.radius = (f64::from(c.radius) + dt * f64::from(c.radius_rate)).max(0.0) as f32;
                    c.last_step_time = Some(frame.time_sec);
                }
                let age = (frame.time_sec - c.start_time).max(0.0);
                let frac = (age / c.duration.max(1e-6)).clamp(0.0, 1.0);
                let w0 = (1.0 - frac) * c.u_start;
                let w1 = frac * c.u_end;
                let mut fade_mix = w0 + w1;
                if (c.flags & 0x2) != 0 {
                    fade_mix += fade_mix * 0.5 * (f64::from(age) * std::f64::consts::TAU).sin() as f32;
                }
                fade_mix = fade_mix.clamp(0.0, 1.0);
                if (c.flags & 0x4) != 0 {
                    let h = frame.time_sec.to_bits().wrapping_mul(1_664_525).wrapping_add((c_idx as u32).wrapping_mul(1_013_904_223));
                    let r = ((h >> 16) & 0x7fff) as f32 / 32767.0;
                    fade_mix *= r;
                }
                let rgba: [u8; 4] = std::array::from_fn(|k| {
                    let mut v = w0 * c.color[k] + w1 * c.alt_color[k];
                    if (c.flags & 0x8) == 0 {
                        v *= fade_mix;
                    }
                    (v.clamp(0.0, 1.0) * 255.0).trunc() as u8
                });
                let half_w = c.radius * 0.5;
                if rgba[3] == 0 || half_w <= 0.0 {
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
                glColor4f(
                    f32::from(rgba[0]) * (1.0 / 255.0),
                    f32::from(rgba[1]) * (1.0 / 255.0),
                    f32::from(rgba[2]) * (1.0 / 255.0),
                    f32::from(rgba[3]) * (1.0 / 255.0),
                );
                let p0 = c.p0;
                let p1 = c.p1;
                let p2 = c.p2;
                let p3 = c.p3;
                let eval = |t: f32| -> [f32; 3] {
                    let u = 1.0 - t;
                    let w0 = u * u * u;
                    let w1 = 3.0 * u * u * t;
                    let w2 = 3.0 * u * t * t;
                    let w3 = t * t * t;
                    // 10013b73 accumulates all four products on the x87
                    // stack before storing each world coordinate.
                    std::array::from_fn(|i| {
                        (f64::from(w2) * f64::from(p2[i]) + f64::from(w3) * f64::from(p3[i])
                            + f64::from(w0) * f64::from(p0[i]) + f64::from(w1) * f64::from(p1[i])) as f32
                    })
                };
                let mut prev = p0;
                let mut prev_top = prev;
                let mut prev_bot = prev;
                let mut has_prev = false;
                glBegin(GL_TRIANGLES);
                // ClientDrawCurvedSpriteSegments (0x10013ad0) iterates t = 0.0, 0.0625, ..., 1.0;
                // step 0 starts with curr = prev = p0, pinching the start endpoint to a point.
                for step in 0..=16 {
                    let t = step as f32 * 0.0625;
                    let curr = eval(t);
                    let side = ribbon_side(prev, curr, frame.camera.pos, half_w);
                    if !has_prev {
                        prev_bot = std::array::from_fn(|k| (f64::from(prev[k]) - side[k]) as f32);
                        prev_top = std::array::from_fn(|k| (f64::from(prev[k]) + side[k]) as f32);
                        has_prev = true;
                    }
                    let curr_top: [f32; 3] = std::array::from_fn(|k| (f64::from(curr[k]) + side[k]) as f32);
                    let curr_bot: [f32; 3] = std::array::from_fn(|k| (f64::from(curr[k]) - side[k]) as f32);
                    let (v0, v1) = if (c.flags & 0x1000) != 0 {
                        (t * c.u_scale, (t + 0.0625) * c.u_scale)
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
    }}

    pub(super) unsafe fn render_screen_blood(&self, frame: &RenderFrame<'_>) { unsafe {
    let sb_until = self.screen_blood_until.get();
    if frame.opts.show_blood
        && sb_until > frame.time_sec
        && let Some((_, sb_frames)) = &self.impact_anims.screen_blood
        && let Some(&tex_id) = sb_frames.first()
        && tex_id != 0
    {
        // Matches ClientEmitScreenBloodEffect (0x10011b50): duration 0.5s,
        // alpha = clamp(0.85 - 2*dt, 0, 0.85), white tint (texture carries red).
        let dt = (0.5 - (sb_until - frame.time_sec)).max(0.0);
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

    }}

    pub(super) unsafe fn render_environment_overlay(
        &self,
        cam_pos: [f32; 3],
        cam_contents: u32,
        submerged: bool,
        sun_flare_dot: f32,
    ) { unsafe {
        let mut env_rgba: Option<[f32; 4]> = None;
        if submerged {
            let fallback = if (cam_contents & CONTENTS_LAVA) != 0 {
                [0.6, 0.15, 0.05]
            } else if (cam_contents & CONTENTS_SLIME) != 0 {
                [0.1, 0.4, 0.1]
            } else {
                [0.1, 0.25, 0.45]
            };
            let surface_rgb = self.liquid_color_at(cam_pos).unwrap_or(fallback);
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
    }}
}
