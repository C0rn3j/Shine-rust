//! SMD actors, bots, corpses, pickups, props, held attachments, and demo entity rendering.

use super::super::gl::*;
use super::super::render_surfaces::*;
use super::super::types::*;
use super::super::*;
use super::math::{bone_light, bone_visible, packed_light, packed_light_255, sphere_map_entity_axis_uv};
use super::shadows::{
    draw_deferred_stencil_volumes, stencil_batch, StencilShadowVolume,
};
use super::RenderFrame;

fn pickup_bone_pose(
    mesh: &crate::renderer::formats::smd::SmdModelData,
    origin: [f32; 3],
    spin: f32,
) -> Option<(&[[f32; 3]], &[[f32; 3]], Vec<usize>, Vec<[f32; 16]>)> {
    use crate::renderer::formats::skeleton::smd_pose::{mul, pose_matrices};
    let sk = mesh.skeleton.as_ref()?;
    let source = mesh.rigid_source_vertices.as_deref()?;
    let normals = mesh.rigid_source_normals.as_deref().unwrap_or(&mesh.normals);
    if normals.len() != source.len() {
        return None;
    }
    let bones = sk.pose_bones.as_ref()?;
    // Rigid pickups inherit transforms from parent bones even when parents own no vertices.
    let bind = pose_matrices::<true>(bones, &vec![([0.; 3], [0.; 3]); bones.len()]).ok()?;
    let entity = weapon_entity_matrix(origin, [0., spin, 0.])?;
    let mut owners = vec![usize::MAX; source.len()];
    for (bone, &(first, count)) in sk.vertex_ranges.iter().enumerate() {
        owners.get_mut(first..first.checked_add(count)?)?.fill(bone);
    }
    for (face, _) in &mesh.faces {
        let [a, b, c] = face.map(|i| owners.get(i as usize).copied().unwrap_or(usize::MAX));
        if a >= bind.len() || a != b || a != c {
            return None;
        }
    }
    let worlds = bind.iter().map(|m| mul::<true>(&entity, m)).collect();
    Some((source, normals, owners, worlds))
}

#[cfg(test)]
fn pickup_weapon_pose(
    mesh: &crate::renderer::formats::smd::SmdModelData,
    origin: [f32; 3],
    spin: f32,
) -> Option<(&[[f32; 3]], [f32; 16])> {
    let sk = mesh.skeleton.as_ref()?;
    let (source, _, _, worlds) = pickup_bone_pose(mesh, origin, spin)?;
    if sk.vertex_ranges.first() != Some(&(0, source.len())) {
        return None;
    }
    Some((source, *worlds.first()?))
}

#[test]
fn pickup_shotgun_preserves_joint_rotation() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let bytes = std::fs::read(std::path::Path::new(&data).join("models/level/shotgun.smd")).unwrap();
    let mut mesh = crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&bytes).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    // Gameplay02/03 live23: original GL model-view columns, converted back to Z-up.
    let (_, m) = pickup_weapon_pose(&mesh, [0.; 3], 24.609375).unwrap();
    assert_eq!([m[4], m[5], m[8], m[9]], [-0.9091685, -0.41642842, -0.41642842, 0.9091685]);
}

#[test]
fn pickup_bone_pose_keeps_distinct_bones_for_multi_bone_pickup() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let bytes = std::fs::read(std::path::Path::new(&data).join("models/level/protector.smd")).unwrap();
    let mut mesh = crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&bytes).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    let (_, _, owners, worlds) = pickup_bone_pose(&mesh, [10.0, 20.0, 30.0], 45.0).unwrap();
    assert!(owners.contains(&0), "protector.smd should own bone 0 vertices");
    assert!(owners.contains(&2), "protector.smd should own bone 2 vertices");
    assert!(worlds.len() > 2);
    assert_ne!(worlds[0], worlds[2], "bones 0 and 2 must keep distinct transforms");

    let shot_bytes = std::fs::read(std::path::Path::new(&data).join("models/level/shotgun.smd")).unwrap();
    let mut shot = crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&shot_bytes).unwrap();
    assert!(shot.prepare_rigid_player_preview());
    let (_, _, _, shot_worlds) = pickup_bone_pose(&shot, [0.; 3], 24.609375).unwrap();
    let (_, single_m) = pickup_weapon_pose(&shot, [0.; 3], 24.609375).unwrap();
    assert_eq!(shot_worlds[0], single_m);
}

pub(in crate::frontend::map_view) unsafe fn draw_smd_triangles(vertices: &[[f32; 3]], mesh: &crate::renderer::formats::smd::SmdModelData) { unsafe {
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

pub(in crate::frontend::map_view) unsafe fn draw_smd_triangles_lit(
    vertices: &[[f32; 3]],
    normals: &[[f32; 3]],
    mesh: &crate::renderer::formats::smd::SmdModelData,
    amb: [f32; 3],
    dir_col: [f32; 3],
    local_ldir: [f32; 3],
    base_tint: [f32; 3],
    hw_lights: bool,
) { unsafe {
    draw_lit_mesh::<false>(vertices, normals, mesh, amb, dir_col, local_ldir, base_tint, hw_lights);
}}

pub(in crate::frontend::map_view) unsafe fn draw_lit_mesh<const PACKED: bool>(
    vertices: &[[f32; 3]], normals: &[[f32; 3]],
    mesh: &crate::renderer::formats::smd::SmdModelData,
    amb: [f32; 3], dir_col: [f32; 3], local_ldir: [f32; 3],
    base_tint: [f32; 3], hw_lights: bool,
) { unsafe {
    let use_smooth = normals.len() == vertices.len();
    glBegin(GL_TRIANGLES);
    for (verts, uvs) in &mesh.faces {
        let face_dot = if use_smooth {
            0.0
        } else {
            let p0 = vertices[verts[0] as usize];
            let p1 = vertices[verts[1] as usize];
            let p2 = vertices[verts[2] as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let nx = e1[1] * e2[2] - e1[2] * e2[1];
            let ny = e1[2] * e2[0] - e1[0] * e2[2];
            let nz = e1[0] * e2[1] - e1[1] * e2[0];
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            if len > 1e-6 {
                ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
            } else {
                0.0
            }
        };
        for k in 0..3 {
            let vi = verts[k] as usize;
            let raw_dot = if use_smooth {
                let n = normals[vi];
                (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
            } else {
                face_dot
            };
            let dot = if hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
            let lit = |i: usize| {
                let value = (amb[i] + dot * dir_col[i]) * base_tint[i];
                if PACKED { packed_light(value) } else { value.clamp(0., 1.) }
            };
            glColor4f(lit(0), lit(1), lit(2), 1.);
            let [x, y, z] = vertices[vi];
            let uv = mesh.texcoords[uvs[k] as usize];
            glTexCoord2f(uv[0], uv[1]);
            glVertex3f(x, y, z);
        }
    }
    glEnd();
}}

type PosedBotGeometry = (Vec<[f32; 3]>, Vec<[f32; 16]>);

fn pose_demo_player(ent: &DemoRenderEntity, model: &LoadedBotModel) -> Option<(PosedBotGeometry, Option<usize>)> {
    if let Some(death) = ent.death {
        let mut slot = bot_death_slot(&model.actions, death.elapsed.unwrap_or(0.0), death.variant)?;
        if death.elapsed.is_none() {
            slot.frame = slot.last as u16;
            slot.next_frame = slot.frame;
        }
        return Some((pose_bot_model(model, &[slot], &[])?, model.weapon_bone));
    }
    Some((pose_bot_model_stateful(model, ent.animation.as_deref()?)?, model.weapon_bone))
}

pub(in crate::frontend::map_view) fn pose_bot_model(
    model: &LoadedBotModel,
    slots: &[crate::renderer::formats::sma::PoseSlot],
    rotations: &[(usize, [f32; 3])],
) -> Option<PosedBotGeometry> {
    let skeleton = model.model.mesh.skeleton.as_ref()?;
    let source = model.model.mesh.rigid_source_vertices.as_deref()?;
    let anim_scale = model.anim_scale.unwrap_or(skeleton.scale);
    let matrices = skeleton
        .layered_pose_matrices_with_rotations_and_scale(&model.actions, slots, true, rotations, anim_scale)
        .ok()
        .or_else(|| {
            skeleton
                .layered_pose_matrices_with_rotations_and_scale(&model.actions, &slots[..1], true, rotations, anim_scale)
                .ok()
        })?;
    let vertices = skeleton.skinned_vertices_from_matrices(source, &matrices).ok()?;
    Some((vertices, matrices))
}

// ComputeDirectionalVertexColor (20042c70) packs bytes before interpolation.
// GL multiplies by the rounded reciprocal; division can differ by one ULP.

pub(in crate::frontend::map_view) unsafe fn draw_reflected_bones(
    mesh: &crate::renderer::formats::smd::SmdModelData,
    skin: &crate::renderer::formats::skeleton::Skeleton,
    matrices: &[[f32; 16]],
    entity: &[f32; 16],
    basis: [[f32; 3]; 3],
    eye: [f32; 3],
    (ambient, diffuse, direction): ([f32; 3], [f32; 3], [f32; 3]),
) -> Option<()> {
    let source = mesh.rigid_source_vertices.as_deref()?;
    let normals = mesh.rigid_source_normals.as_deref()?;
    if normals.len() != source.len() || matrices.len() != skin.vertex_ranges.len() { return None; }
    let vertices = skin.skin_vertices(source, matrices, true).ok()?;
    let mut owners = vec![usize::MAX; vertices.len()];
    for (i, &(first, count)) in skin.vertex_ranges.iter().enumerate() {
        owners.get_mut(first..first.checked_add(count)?)?.fill(i);
    }
    for (indices, _) in &mesh.faces {
        let [a, b, c] = indices.map(|i| owners[i as usize]);
        if a >= matrices.len() || a != b || a != c { return None; }
    }
    unsafe {
        glPushMatrix();
        let mut current = usize::MAX;
        let mut light = [0.; 3];
        for (indices, uvs) in &mesh.faces {
            let bone = owners[indices[0] as usize];
            if current != bone {
                if current != usize::MAX { glEnd(); }
                current = bone;
                let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(entity, &matrices[bone]);
                light = bone_light(&world, direction);
                glLoadIdentity();
                glMultMatrixf(weapon_world_to_eye(world, basis, eye).as_ptr());
                glBegin(GL_TRIANGLES);
            }
            for (&index, &uv) in indices.iter().zip(uvs) {
                let n = normals[index as usize];
                let dot = ((0..3).map(|j| f64::from(n[j]) * f64::from(light[j])).sum::<f64>() as f32).max(0.);
                let lit = |j: usize| packed_light(ambient[j] + diffuse[j] * dot);
                glColor4f(lit(0), lit(1), lit(2), 1.);
                let [u, v] = mesh.texcoords[uv as usize];
                glTexCoord2f(u, v);
                let [x, y, z] = vertices[index as usize];
                glVertex3f(x, y, z);
            }
        }
        if current != usize::MAX { glEnd(); }
        glPopMatrix();
    }
    Some(())
}

pub(in crate::frontend::map_view) fn pose_bot_model_stateful(
    model: &LoadedBotModel,
    anim: &PlayerAnimState,
) -> Option<PosedBotGeometry> {
    let skeleton = model.model.mesh.skeleton.as_ref()?;
    let source = model.model.mesh.rigid_source_vertices.as_deref()?;
    let rotations = anim.bone_rotations(&skeleton.bone_names);
    if let Some(slots) = anim.replay_slots.as_deref().filter(|s| !s.is_empty()) {
        return pose_bot_model(model, slots, &rotations);
    }
    let (legs_cur, legs_prev, upper_cur, upper_prev) = anim.pose_slots(&model.actions)?;
    let anim_scale = model.anim_scale.unwrap_or(skeleton.scale);
    let matrices = skeleton
        .crossfaded_pose_matrices_with_scale(&model.actions, legs_cur, legs_prev, upper_cur, upper_prev, true, &rotations, anim_scale)
        .ok()
        .or_else(|| {
            skeleton
                .layered_pose_matrices_with_rotations_and_scale(&model.actions, &[legs_cur], true, &rotations, anim_scale)
                .ok()
        })?;
    let vertices = skeleton.skinned_vertices_from_matrices(source, &matrices).ok()?;
    Some((vertices, matrices))
}


impl LoadedMap {
    #[cfg(test)]
    pub(crate) fn demo_player_pose(&self, number: u16) -> Option<(Vec<[f32; 3]>, bool)> {
        self.demo_entities.iter().find_map(|ent| {
            if ent.number != number { return None; }
            let DemoModel::Player(player) = self.demo_smd_models.get(&ent.model_name.to_ascii_lowercase())?.as_ref()? else {
                return None;
            };
            let ((vertices, matrices), bone) = pose_demo_player(ent, player)?;
            Some((vertices, bone.is_some_and(|i| i < matrices.len())))
        })
    }

    /// Build and enqueue a closed stencil shadow volume for an actor mesh when
    /// the camera is outside the extruded bounding box.
    #[allow(clippy::too_many_arguments)]

    pub(in crate::frontend::map_view) fn step_local_player_anim(&self, time_sec: f32, opts: &RenderOptions) {
        let Some((pfeet, pyaw, pvel, pweapon)) = opts.mirror_player.or(opts.third_person_player) else {
            return;
        };
        let prev_t = self.local_player_anim_time.get();
        let dt = if prev_t < 0.0 || time_sec < prev_t {
            0.016
        } else {
            (time_sec - prev_t).min(0.1)
        };
        if prev_t >= 0.0 && dt <= 0.0 {
            return;
        }
        self.local_player_anim_time.set(time_sec);
        let prev_fa = self.local_player_prev_fire_age.get();
        let fired = opts.mirror_player_fire_age.is_some_and(|age| prev_fa.is_none_or(|old| age < old));
        self.local_player_prev_fire_age.set(opts.mirror_player_fire_age);
        let model_yaw = pyaw + 90.0;
        let water_level = self.player_water_level(pfeet);
        self.local_player_anim.borrow_mut().step(
            PlayerAnimInput {
                velocity: pvel,
                yaw_deg: model_yaw,
                aim_pitch_deg: opts.local_player_aim_pitch,
                active_weapon: pweapon,
                aiming: opts.mirror_player_fire_age.is_some(),
                fired,
                switching: opts.local_player_switch_progress.is_some(),
                switch_progress: opts.local_player_switch_progress,
                on_ground: opts.local_player_on_ground,
                jumped: !opts.local_player_on_ground && pvel[2] > 140.0,
                crouching: opts.local_player_crouching,
                water_level,
            },
            dt,
        );
    }
    /// Returns the effective damage overlay level (`0`, `1`, or `2`) for a face of `bot_model`.
    #[inline]
    pub(in crate::frontend::map_view) fn face_damage_level(bot_model: &LoadedBotModel, verts: &[u16; 3], levels: &[u8; 8]) -> u8 {
        let grp = bot_model.vertex_group.get(verts[0] as usize).copied().flatten();
        grp.and_then(|g| levels.get(g).copied()).unwrap_or(0).min(2)
    }

    /// True if a face on a robotic model has a loaded `LightningBlue256_01|02` procedure
    /// and should be rendered by `draw_robot_damage_layers` instead of the base pass.
    #[inline]
    pub(in crate::frontend::map_view) fn face_uses_robot_damage_layer(&self, bot_model: &LoadedBotModel, verts: &[u16; 3], levels: &[u8; 8]) -> bool {
        if !bot_model.is_robotic {
            return false;
        }
        let lvl = Self::face_damage_level(bot_model, verts, levels);
        lvl > 0 && self.impact_anims.robot_damage_overlay[(lvl - 1) as usize] != 0
    }

    /// Exact OG `Player.ses` Layer `0` + Layer `1` compositing for damaged robotic (`lr300`) faces:
    /// - Layer `0`: `LightningBlue256_01` / `LightningBlue256_02` (opaque, fullbright, depth-writing)
    /// - Layer `1`: `player/robo*` (`Blend 'ONE_MINUS_SRC_ALPHA SRC_ALPHA'`, `GL_EQUAL`, `DynLightingDiffuse`, `AlphaGen Fixed 1`)
    pub(in crate::frontend::map_view) unsafe fn draw_robot_damage_layers(
        &self,
        bot_model: &LoadedBotModel,
        vertices: &[[f32; 3]],
        levels: &[u8; 8],
        lighting: Option<([f32; 3], [f32; 3], [f32; 3], bool, [f32; 3])>,
        flat_color: [f32; 3],
    ) { unsafe {
        if !bot_model.is_robotic || !levels.iter().any(|&l| l > 0) {
            return;
        }
        let mesh = &bot_model.model.mesh;
        let skin_tex = bot_model.model.texture_id;
        for target_lvl in [1u8, 2u8] {
            let proc_tex = self.impact_anims.robot_damage_overlay[(target_lvl - 1) as usize];
            if proc_tex == 0 || !levels.contains(&target_lvl) {
                continue;
            }
            let faces: Vec<_> = mesh.faces.iter()
                .filter(|(verts, _)| Self::face_damage_level(bot_model, verts, levels) == target_lvl)
                .collect();
            if faces.is_empty() {
                continue;
            }
            // Layer 0: opaque animated lightning texture (no RgbGen -> fullbright).
            glDisable(GL_BLEND);
            glDepthMask(1);
            glDepthFunc(GL_LEQUAL);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, proc_tex);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            glBegin(GL_TRIANGLES);
            for (verts, uvs) in &faces {
                for k in 0..3 {
                    let v = vertices[verts[k] as usize];
                    let uv = mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            glEnd();
            // Layer 1: robot skin masked with inverted alpha (`ONE_MINUS_SRC_ALPHA SRC_ALPHA`).
            if skin_tex != 0 {
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE_MINUS_SRC_ALPHA, GL_SRC_ALPHA);
                glDepthMask(0);
                glDepthFunc(GL_EQUAL);
                glBindTexture(GL_TEXTURE_2D, skin_tex);
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &faces {
                    if let Some((amb, dir_col, local_ldir, hw_lights, base_tint)) = lighting {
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
                        let dot = if hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                        glColor4f(
                            ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                            ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                            ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                            1.0,
                        );
                    } else {
                        glColor4f(flat_color[0], flat_color[1], flat_color[2], 1.0);
                    }
                    for k in 0..3 {
                        let v = vertices[verts[k] as usize];
                        let uv = mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
    }}

    /// Draw OG `Player.ses` Layer `1` blood damage overlays over an already-drawn
    /// organic player/bot SMD mesh: `Blood/bloodlevel1` / `Blood/bloodlevel2`
    /// (`Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'`, `GL_EQUAL`, fullbright).
    pub(in crate::frontend::map_view) unsafe fn draw_bot_blood_overlays(
        &self,
        bot_model: &LoadedBotModel,
        vertices: &[[f32; 3]],
        levels: &[u8; 8],
        show_blood: bool,
    ) { unsafe {
        if bot_model.is_robotic || !show_blood || !levels.iter().any(|&l| l > 0) {
            return;
        }
        let [tex1, tex2] = self.impact_anims.blood_overlay;
        if tex1 == 0 && tex2 == 0 {
            return;
        }
        let mesh = &bot_model.model.mesh;
        glEnable(GL_TEXTURE_2D);
        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        glDepthMask(0);
        glDepthFunc(GL_EQUAL);
        glColor4f(1.0, 1.0, 1.0, 1.0);
        for (target_lvl, tex) in [(1u8, tex1), (2u8, tex2)] {
            if tex == 0 || !levels.contains(&target_lvl) {
                continue;
            }
            let mut started = false;
            for (verts, uvs) in &mesh.faces {
                if Self::face_damage_level(bot_model, verts, levels) != target_lvl {
                    continue;
                }
                if !started {
                    glBindTexture(GL_TEXTURE_2D, tex);
                    glBegin(GL_TRIANGLES);
                    started = true;
                }
                for k in 0..3 {
                    let v = vertices[verts[k] as usize];
                    let uv = mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            if started {
                glEnd();
            }
        }
        glDepthFunc(GL_LEQUAL);
        glDepthMask(1);
        glDisable(GL_BLEND);
    }}


    pub(in crate::frontend::map_view) unsafe fn draw_held_weapon(
        &self,
        weapon_idx: usize,
        weapon_matrix: &[f32; 16],
        show_flash: bool,
        lighting: Option<([f32; 3], [f32; 3], [f32; 3])>,
    ) { unsafe {
        self.draw_attachment(weapon_idx, weapon_matrix, show_flash, lighting, None, false)
    }}

    pub(in crate::frontend::map_view) unsafe fn draw_attachment(
        &self, weapon_idx: usize, weapon_matrix: &[f32; 16], show_flash: bool,
        lighting: Option<([f32; 3], [f32; 3], [f32; 3])>,
        camera: Option<([[f32; 3]; 3], [f32; 3])>,
        cast_shadow: bool,
    ) { unsafe {
        let lighting_255 = lighting.map(|(amb, dir, ldir)| (amb.map(|v| v * 255.0), dir.map(|v| v * 255.0), ldir));
        self.draw_attachment_lit(weapon_idx, weapon_matrix, show_flash, lighting_255, camera, None, cast_shadow)
    }}

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) unsafe fn draw_attachment_lit(
        &self, weapon_idx: usize, weapon_matrix: &[f32; 16], show_flash: bool,
        lighting_255: Option<([f32; 3], [f32; 3], [f32; 3])>,
        camera: Option<([[f32; 3]; 3], [f32; 3])>,
        captured_view: Option<[f32; 16]>,
        cast_shadow: bool,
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
        let base_tint = if weapon.texture_id != 0 {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, weapon.texture_id);
            [1.0f32, 1.0, 1.0]
        } else {
            glDisable(GL_TEXTURE_2D);
            [0.75f32, 0.75, 0.75]
        };
        let bone_lighting = if weapon.lighting_diffuse {
            lighting_255.map(|(amb, dir_col, entity_local_ldir)| {
                let bone_ldir = [
                    weapon_matrix[0] * entity_local_ldir[0]
                        + weapon_matrix[1] * entity_local_ldir[1]
                        + weapon_matrix[2] * entity_local_ldir[2],
                    weapon_matrix[4] * entity_local_ldir[0]
                        + weapon_matrix[5] * entity_local_ldir[1]
                        + weapon_matrix[6] * entity_local_ldir[2],
                    weapon_matrix[8] * entity_local_ldir[0]
                        + weapon_matrix[9] * entity_local_ldir[1]
                        + weapon_matrix[10] * entity_local_ldir[2],
                ];
                (amb, dir_col, bone_ldir)
            })
        } else {
            None
        };
        let to_eye = |world: [f32; 16]| {
            if let Some(view) = captured_view {
                crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world)
            } else if let Some((basis, eye)) = camera {
                weapon_world_to_eye(world, basis, eye)
            } else {
                world
            }
        };
        glPushMatrix();
        let batches = camera.and_then(|_| {
            let sk = mesh.skeleton.as_ref()?;
            let vertices = mesh.rigid_source_vertices.as_deref()?;
            let normals = mesh.rigid_source_normals.as_deref()?;
            let bones = sk.pose_bones.as_ref()?;
            let matrices = crate::renderer::formats::skeleton::smd_pose::pose_matrices::<true>(
                bones, &vec![([0.; 3], [0.; 3]); bones.len()]).ok()?;
            let mut owners = vec![usize::MAX; vertices.len()];
            for (bone, &(first, count)) in sk.vertex_ranges.iter().enumerate() {
                owners.get_mut(first..first.checked_add(count)?)?.fill(bone);
            }
            if normals.len() != vertices.len() || owners.iter().any(|&i| i >= matrices.len()) { return None; }
            let transforms: Vec<_> = matrices.iter().map(|m| {
                let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(weapon_matrix, m);
                (to_eye(world), lighting_255.map(|(_, _, light)| bone_light(&world, light)))
            }).collect();
            Some((vertices, normals, owners, transforms))
        });
        if camera.is_some() || captured_view.is_some() {
            glLoadIdentity();
            glMultMatrixf(to_eye(*weapon_matrix).as_ptr());
        } else { glMultMatrixf(weapon_matrix.as_ptr()); }
        let draw_subset = |want_hidden: bool, lit: Option<([f32; 3], [f32; 3], [f32; 3])>| {
            if lit.is_none() && !want_hidden {
                glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
            }
            let mut last = usize::MAX;
            glBegin(GL_TRIANGLES);
            for (verts, uvs) in &mesh.faces {
                if crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden) != want_hidden {
                    continue;
                }
                if let Some((vertices, _, owners, transforms)) = &batches {
                    let bone = owners[verts[0] as usize];
                    if last != bone {
                        glEnd();
                        glLoadIdentity();
                        glMultMatrixf(transforms[bone].0.as_ptr());
                        if cast_shadow && !want_hidden && let Some(light) = transforms[bone].1 {
                            stencil_batch(vertices, mesh.faces.iter().copied()
                                .filter(|(v,_)| owners[v[0] as usize] == bone), light);
                            apply_cull_mode(weapon.attachment_cull);
                        }
                        glBegin(GL_TRIANGLES);
                        last = bone;
                    }
                }
                for k in 0..3 {
                    let vi = verts[k] as usize;
                    if let Some((amb, dir_col, bone_ldir)) = lit {
                        let (n, bone_ldir) = if let Some((_, normals, _, transforms)) = &batches {
                            (normals[vi], transforms[last].1.unwrap_or(bone_ldir))
                        } else { (mesh.normals.get(vi).copied().unwrap_or([0.0, 0.0, 1.0]), bone_ldir) };
                        let dot = (n[0] * bone_ldir[0] + n[1] * bone_ldir[1] + n[2] * bone_ldir[2]).max(0.0);
                        glColor4f(
                            packed_light_255(amb[0] * base_tint[0], dir_col[0] * base_tint[0], dot),
                            packed_light_255(amb[1] * base_tint[1], dir_col[1] * base_tint[1], dot),
                            packed_light_255(amb[2] * base_tint[2], dir_col[2] * base_tint[2], dot),
                            1.0,
                        );
                    }
                    let v = batches.as_ref().map_or(mesh.vertices[vi], |b| b.0[vi]);
                    let uv = mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            glEnd();
        };
        if camera.is_some() { apply_cull_mode(weapon.attachment_cull); }
        draw_subset(false, bone_lighting);
        if camera.is_some() { glDisable(GL_CULL_FACE); }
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
            draw_subset(true, None);
            glDepthMask(1);
            glDisable(GL_BLEND);
        }
        glPopMatrix();
    }}


    pub(super) unsafe fn render_world_props(&self, frame: &RenderFrame<'_>, ctf_visuals: Option<&[CtfFlagVisual; 2]>, dlights: &[([f32; 3], f32, [f32; 3])]) { unsafe {
    let draw_loaded_flag = |model: &LoadedFlagModel, origin: [f32; 3], yaw: f32| {
        // `EQU.ses` CTF_blueflag / CTF_redflag / DOM_*mark:
        //   Layer 0: Map = $whiteimage, RGBGen 'Fixed' (r g b), AlphaGen 'Fixed' = 1
        //   Layer 1: Map = env/chrome, TexGen = SphereMapEnvironment,
        //            Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA', AlphaGen 'Fixed' (0.2)
        // `GenerateShaderStageVertexColors` (0x2004a2d0) case 0xb outputs `fixed_rgba`
        // directly with no light-grid or dynamic-light shading.
        glPushMatrix();
        glTranslatef(origin[0], origin[1], origin[2]);
        glRotatef(yaw, 0.0, 0.0, 1.0);
        // Layer 0 (`EQU.ses`): Map = $whiteimage, RGBGen 'Fixed', AlphaGen 'Fixed' = 1
        glDisable(GL_TEXTURE_2D);
        glColor4f(model.color[0], model.color[1], model.color[2], model.color[3]);
        glBegin(GL_TRIANGLES);
        for (verts, _) in &model.mesh.faces {
            for k in 0..3 {
                let v = model.mesh.vertices[verts[k] as usize];
                glVertex3f(v[0], v[1], v[2]);
            }
        }
        glEnd();
        // Layer 1 (`EQU.ses`): Map = env/chrome, TexGen = SphereMapEnvironment,
        // Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA', AlphaGen 'Fixed' (0.2).
        // `GenerateAndModifyLayerTexcoords` (0x2004a040) case 5 dispatches to
        // `ComputeSphereMapEntityAxisTexcoords` (0x20043de0), not GL_SPHERE_MAP.
        if model.chrome_texture_id != 0 {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, model.chrome_texture_id);
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDepthFunc(GL_LEQUAL);
            glDepthMask(0);
            glColor4f(1.0, 1.0, 1.0, model.chrome_alpha);
            glBegin(GL_TRIANGLES);
            for (verts, _) in &model.mesh.faces {
                for k in 0..3 {
                    let vi = verts[k] as usize;
                    let normal = model.mesh.normals.get(vi).copied().unwrap_or([0.0, 0.0, 1.0]);
                    let uv = sphere_map_entity_axis_uv(normal, yaw);
                    glTexCoord2f(uv[0], uv[1]);
                    let v = model.mesh.vertices[vi];
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            glEnd();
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
    if frame.opts.domination_active {
        let mark_yaw = (frame.time_sec * 180.0).rem_euclid(360.0);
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
            let (amb, dir_col, ldir) = if frame.opts.model_lighting {
                self.sample_light_grid_and_dlights_scaled(origin, &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale)
            } else {
                ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            };
            let (sy, cy) = yaw.to_radians().sin_cos();
            let (sp, cp) = pitch.to_radians().sin_cos();
            let lx0 = ldir[0] * cy + ldir[1] * sy;
            let ly0 = -ldir[0] * sy + ldir[1] * cy;
            let local_ldir = [lx0 * cp - ldir[2] * sp, ly0, lx0 * sp + ldir[2] * cp];
            let base_tint = if model.texture_id != 0 {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                [1.0f32, 1.0, 1.0]
            } else {
                glDisable(GL_TEXTURE_2D);
                [0.85, 0.7, 0.4]
            };
            glPushMatrix();
            glTranslatef(origin[0], origin[1], origin[2]);
            glRotatef(yaw, 0.0, 0.0, 1.0);
            if pitch != 0.0 {
                glRotatef(pitch, 0.0, 1.0, 0.0);
            }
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
    }
    if frame.opts.trees {
    for tree in &self.trees {
        glPushMatrix();
        if let Some(lift) = tree.attached_lift.and_then(|i| self.lifts.get(i)) {
            let [x, y, z] = lift.displacement();
            glTranslatef(x, y, z);
        }
        if let Some(rot) = tree.attached_rotator.and_then(|i| self.rotators.get(i)) {
            glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
            glRotatef(rot.angle(frame.time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
            glTranslatef(-rot.origin[0], -rot.origin[1], -rot.origin[2]);
        }
        let (ambient, direct, light_dir) = self.sample_light_grid_and_dlights_scaled(tree.origin, &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale);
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
    }}

    pub(super) unsafe fn render_pickups(&self, frame: &RenderFrame<'_>, dlights: &[([f32; 3], f32, [f32; 3])], batch_shadows: &mut bool) { unsafe {
    // Pass 3: Active pickup SMD models write depth before translucent frame.walls.
    for p in &self.pickups {
        if p.respawn_timer > 0.0 || frame.opts.no_mesh_model {
            continue;
        }
        let Some(model) = self.pickup_models.get(p.model_index) else {
            continue;
        };
        if !frame.opts.no_vis {
            let (bmin, bmax) = model.mesh.render_bounds();
            let mid_z = ((bmin[2] + bmax[2]) * 0.5).max(1.0);
            let pvs_pos = [p.origin[0], p.origin[1], p.origin[2] + mid_z];
            if !self.point_visible_from_raw_leaf(frame.raw_pvs_cam_leaf, pvs_pos, frame.opts.portals) {
                continue;
            }
        }
        if frame.opts.simple_items {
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
        let spin = pickup_visual_yaw(p.kind, p.yaw, frame.time_sec);
        let (amb, dir_col, ldir) = if frame.opts.model_lighting && model.lighting_diffuse {
            self.sample_light_grid_and_dlights_scaled(p.origin, &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale)
        } else {
            ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
        };
        let rotation = pickup_yaw_matrix(spin);
        let pose = pickup_bone_pose(&model.mesh, p.origin, spin);
        if frame.opts.enhanced_shadows {
            let light = if frame.opts.model_lighting && !model.lighting_diffuse {
                self.sample_light_grid_and_dlights_scaled(p.origin, &dlights,
                    frame.opts.ambient_light_scale, frame.opts.direct_light_scale).2
            } else { ldir };
            if let Some((source, _, ref owners, ref worlds)) = pose {
                let bone_bounds = model.mesh.skeleton.as_ref().map(|s| s.bone_bounds.as_slice());
                for (bone, world) in worlds.iter().enumerate() {
                    if !model.mesh.faces.iter().any(|(v, _)| owners[v[0] as usize] == bone) {
                        continue;
                    }
                    let bounds = bone_bounds.and_then(|bb| bb.get(bone));
                    if !frame.opts.no_cull && bounds.is_some_and(|b| !bone_visible(&frame.frustum_planes, world, b)) {
                        continue;
                    }
                    glPushMatrix();
                    glMultMatrixf(world.as_ptr());
                    stencil_batch(
                        source,
                        model.mesh.faces.iter().copied().filter(|(v, _)| owners[v[0] as usize] == bone),
                        bone_light(world, light),
                    );
                    glPopMatrix();
                }
            } else {
                glPushMatrix();
                glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                glMultMatrixf(rotation.as_ptr());
                stencil_batch(&model.mesh.vertices, model.mesh.faces.iter().copied(), bone_light(&rotation, light));
                glPopMatrix();
            }
            *batch_shadows = true;
        }
        let (cy, sy) = (rotation[0], rotation[1]);
        let local_ldir = [
            ldir[0] * cy + ldir[1] * sy,
            -ldir[0] * sy + ldir[1] * cy,
            ldir[2],
        ];
        let is_lit = frame.opts.model_lighting && model.lighting_diffuse;
        apply_cull_mode(model.cull_mode);
        if let Some((source, normals, owners, worlds)) = pose {
            let bone_bounds = model.mesh.skeleton.as_ref().map(|s| s.bone_bounds.as_slice());
            let mut last_bone = usize::MAX;
            let mut cur_ldir = [0.0f32; 3];
            let mut skip_bone = false;
            if !is_lit {
                glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
            }
            for (verts, uvs) in &model.mesh.faces {
                let bone = owners[verts[0] as usize];
                if bone != last_bone {
                    if last_bone != usize::MAX && !skip_bone {
                        glEnd();
                        glPopMatrix();
                    }
                    last_bone = bone;
                    let world = &worlds[bone];
                    skip_bone = !frame.opts.no_cull
                        && matches!(p.kind, PickupKind::Weapon { .. })
                        && bone_bounds
                            .and_then(|bb| bb.get(bone))
                            .is_some_and(|b| !bone_visible(&frame.frustum_planes, world, b));
                    if skip_bone {
                        continue;
                    }
                    glPushMatrix();
                    if let Some(view) = frame.captured_view {
                        glLoadIdentity();
                        glMultMatrixf(crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, world).as_ptr());
                    } else {
                        glMultMatrixf(world.as_ptr());
                    }
                    cur_ldir = bone_light(world, ldir);
                    glBegin(GL_TRIANGLES);
                }
                if skip_bone {
                    continue;
                }
                for k in 0..3 {
                    let vi = verts[k] as usize;
                    if is_lit {
                        let n = normals[vi];
                        let dot = (n[0] * cur_ldir[0] + n[1] * cur_ldir[1] + n[2] * cur_ldir[2]).max(0.0);
                        glColor4f(
                            packed_light((amb[0] + dot * dir_col[0]) * base_tint[0]),
                            packed_light((amb[1] + dot * dir_col[1]) * base_tint[1]),
                            packed_light((amb[2] + dot * dir_col[2]) * base_tint[2]),
                            1.0,
                        );
                    }
                    let [x, y, z] = source[vi];
                    let uv = model.mesh.texcoords[uvs[k] as usize];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(x, y, z);
                }
            }
            if last_bone != usize::MAX && !skip_bone {
                glEnd();
                glPopMatrix();
            }
        } else {
            glPushMatrix();
            glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
            glMultMatrixf(rotation.as_ptr());
            if is_lit {
                draw_lit_mesh::<true>(
                    &model.mesh.vertices,
                    &model.mesh.normals,
                    &model.mesh,
                    amb,
                    dir_col,
                    local_ldir,
                    base_tint,
                    false,
                );
            } else {
                glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
                draw_smd_triangles(&model.mesh.vertices, &model.mesh);
            }
            glPopMatrix();
        }
        glDisable(GL_CULL_FACE);
    }
    }}

    pub(super) unsafe fn render_third_person_and_corpses(&self, frame: &RenderFrame<'_>, dlights: &[([f32; 3], f32, [f32; 3])], stencil_shadow_volumes: &mut Vec<StencilShadowVolume>) { unsafe {
    if let Some((pfeet, pyaw, _pvel, pweapon)) = frame.opts.third_person_player
        && !frame.opts.third_person_player_death.is_some_and(|(_, _, gibbed)| gibbed)
        && let Some(bot_model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next())
    {
        let model = bot_model;
        let pose = if let Some((death_age, death_variant, _)) = frame.opts.third_person_player_death {
            bot_death_slot(&model.actions, death_age, death_variant)
                .and_then(|s| pose_bot_model(model, &[s], &[]))
        } else {
            pose_bot_model_stateful(model, &self.local_player_anim.borrow())
        };
        let weapon_matrix = pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
        let posed_normals = pose.as_ref().and_then(|(_, matrices)| {
            model.model.mesh.skeleton.as_ref()
                .zip(model.model.mesh.rigid_source_normals.as_deref())
                .and_then(|(s, src)| s.rigid_normals_from_matrices(src, matrices).ok())
        });
        let model = &model.model;
        let vertices = pose.as_ref().map(|(v, _)| v.as_slice()).unwrap_or(&model.mesh.vertices);
        let normals = posed_normals.as_deref().unwrap_or(&model.mesh.normals);
        let use_smooth = normals.len() == vertices.len();
        let (amb, dir_col, dir_vec) = if frame.opts.model_lighting {
            self.sample_light_grid_and_dlights_scaled(
                [pfeet[0], pfeet[1], pfeet[2] + PLAYER_EYE_HEIGHT * 0.5],
                &dlights,
                frame.opts.ambient_light_scale,
                frame.opts.direct_light_scale,
            )
        } else {
            ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
        };
        let (sy, cy) = (pyaw + 90.0).to_radians().sin_cos();
        let local_ldir = [
            dir_vec[0] * cy + dir_vec[1] * sy,
            -dir_vec[0] * sy + dir_vec[1] * cy,
            dir_vec[2],
        ];
        let light = [
            (amb[0] + dir_col[0] * 0.5).clamp(0.0, 1.0),
            (amb[1] + dir_col[1] * 0.5).clamp(0.0, 1.0),
            (amb[2] + dir_col[2] * 0.5).clamp(0.0, 1.0),
        ];
        let base_tint = if model.texture_id != 0 {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, model.texture_id);
            [1.0f32, 1.0, 1.0]
        } else {
            glDisable(GL_TEXTURE_2D);
            [0.55, 0.58, 0.62]
        };
        glPushMatrix();
        glTranslatef(pfeet[0], pfeet[1], pfeet[2]);
        glRotatef(pyaw + 90.0, 0.0, 0.0, 1.0);
        let tp_levels = &frame.opts.third_person_player_damage_levels;
        let skip_robot_damage = bot_model.is_robotic && tp_levels.iter().any(|&l| l > 0) && !frame.opts.no_bind_textures;
        glBegin(GL_TRIANGLES);
        for (verts, uvs) in &model.mesh.faces {
            if skip_robot_damage && self.face_uses_robot_damage_layer(bot_model, verts, tp_levels) {
                continue;
            }
            let face_dot = if use_smooth {
                0.0
            } else {
                let p0 = vertices[verts[0] as usize];
                let p1 = vertices[verts[1] as usize];
                let p2 = vertices[verts[2] as usize];
                let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                let nx = e1[1] * e2[2] - e1[2] * e2[1];
                let ny = e1[2] * e2[0] - e1[0] * e2[2];
                let nz = e1[0] * e2[1] - e1[1] * e2[0];
                let len = (nx * nx + ny * ny + nz * nz).sqrt();
                if len > 1e-6 {
                    ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                } else {
                    0.0
                }
            };
            for k in 0..3 {
                let vi = verts[k] as usize;
                let dot = if use_smooth {
                    let n = normals[vi];
                    (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
                } else {
                    face_dot
                };
                glColor4f(
                    ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                    ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                    ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                    1.0,
                );
                let v = vertices[vi];
                let uv = model.mesh.texcoords[uvs[k] as usize];
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(v[0], v[1], v[2]);
            }
        }
        glEnd();
        if skip_robot_damage {
            if frame.opts.tex_procedures {
                for &lvl in tp_levels {
                    if lvl > 0 {
                        let proc_tex = self.impact_anims.robot_damage_overlay[(lvl - 1) as usize];
                        self.advance_procedural_texture_by_id(proc_tex, frame.time_sec);
                    }
                }
            }
            self.draw_robot_damage_layers(bot_model, vertices, tp_levels, None, light);
        } else if !frame.opts.no_bind_textures {
            self.draw_bot_blood_overlays(bot_model, vertices, tp_levels, frame.opts.show_blood);
        }
        if frame.opts.enhanced_shadows && frame.opts.third_person_player_death.is_none() {
            self.push_actor_stencil_shadow(
                stencil_shadow_volumes,
                pfeet,
                pyaw + 90.0,
                vertices,
                &model.mesh.faces,
                &dlights,
                frame.camera.pos,
                frame.opts,
            );
        }
        if let Some(matrix) = weapon_matrix {
            if frame.opts.enhanced_shadows && frame.opts.third_person_player_death.is_none() {
                self.push_held_weapon_stencil_shadow(
                    stencil_shadow_volumes,
                    pfeet,
                    pyaw + 90.0,
                    pweapon,
                    matrix,
                    &dlights,
                    frame.camera.pos,
                    frame.opts,
                );
            }
            let show_flash = frame.opts.mirror_player_fire_age.is_some_and(|age| age < 0.132);
            self.draw_held_weapon(
                pweapon,
                matrix,
                show_flash,
                frame.opts.model_lighting.then_some((amb, dir_col, local_ldir)),
            );
        }
        glPopMatrix();
    }
    // Draw player and bot corpses stored in the 4-slot bodyque ring buffer.
    let fallback_corpse_model = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next());
    for corpse in &self.player_corpses {
        if frame.time_sec >= corpse.despawn_time {
            continue;
        }
        let Some(bot_model) = corpse
            .bot_model_index
            .and_then(|i| self.bot_models.get(i))
            .and_then(Option::as_ref)
            .or(fallback_corpse_model)
        else {
            continue;
        };
        let age = (frame.time_sec - corpse.death_time).max(0.0);
        let Some(slot) = bot_death_slot(&bot_model.actions, age, corpse.death_variant.into()) else {
            continue;
        };
        let Some((vertices, corpse_matrices)) = pose_bot_model(bot_model, &[slot], &[]) else {
            continue;
        };
        let m = &bot_model.model;
        let posed_normals = m.mesh.skeleton.as_ref()
            .zip(m.mesh.rigid_source_normals.as_deref())
            .and_then(|(s, src)| s.rigid_normals_from_matrices(src, &corpse_matrices).ok());
        let normals = posed_normals.as_deref().unwrap_or(&m.mesh.normals);
        let use_smooth = normals.len() == vertices.len();
        let (amb, dir_col, ldir) = if frame.opts.model_lighting {
            self.sample_light_grid_and_dlights_scaled(
                [corpse.feet[0], corpse.feet[1], corpse.feet[2] + PLAYER_EYE_HEIGHT * 0.5],
                &dlights, frame.opts.ambient_light_scale, frame.opts.direct_light_scale,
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
                if !frame.opts.no_bind_textures && self.face_uses_robot_damage_layer(bot_model, verts, &corpse.body_group_levels) {
                    continue;
                }
                let face_dot = if use_smooth {
                    0.0
                } else {
                    let p0 = vertices[verts[0] as usize];
                    let p1 = vertices[verts[1] as usize];
                    let p2 = vertices[verts[2] as usize];
                    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                    let nx = e1[1] * e2[2] - e1[2] * e2[1];
                    let ny = e1[2] * e2[0] - e1[0] * e2[2];
                    let nz = e1[0] * e2[1] - e1[1] * e2[0];
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    if len > 1e-6 {
                        ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                    } else {
                        0.0
                    }
                };
                for k in 0..3 {
                    let vi = verts[k] as usize;
                    let raw_dot = if use_smooth {
                        let n = normals[vi];
                        (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
                    } else {
                        face_dot
                    };
                    let dot = if frame.opts.hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                    glColor4f(
                        ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                        ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                        ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                        1.0,
                    );
                    let uv = m.mesh.texcoords[uvs[k] as usize];
                    let v = vertices[vi];
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
            }
            glEnd();
            if !frame.opts.no_bind_textures {
                if bot_model.is_robotic {
                    if frame.opts.tex_procedures {
                        for &lvl in &corpse.body_group_levels {
                            if lvl > 0 {
                                let proc_tex = self.impact_anims.robot_damage_overlay[(lvl - 1) as usize];
                                self.advance_procedural_texture_by_id(proc_tex, frame.time_sec);
                            }
                        }
                    }
                    self.draw_robot_damage_layers(
                        bot_model,
                        &vertices,
                        &corpse.body_group_levels,
                        Some((amb, dir_col, local_ldir, frame.opts.hw_lights, base_tint)),
                        [1.0, 1.0, 1.0],
                    );
                } else {
                    self.draw_bot_blood_overlays(bot_model, &vertices, &corpse.body_group_levels, frame.opts.show_blood);
                }
            }
            if let Some(weapon) = corpse.weapon
                && let Some(matrix) = bot_model.weapon_bone.and_then(|i| corpse_matrices.get(i))
            {
                self.draw_held_weapon(weapon, matrix, false,
                    frame.opts.model_lighting.then_some((amb, dir_col, local_ldir)));
            }
            glPopMatrix();
            if frame.opts.enhanced_shadows
                && (frame.opts.no_vis || self.point_visible_from_raw_leaf(frame.raw_pvs_cam_leaf, corpse.feet, frame.opts.portals))
            {
                self.push_actor_stencil_shadow(
                    stencil_shadow_volumes,
                    corpse.feet,
                    corpse.yaw,
                    &vertices,
                    &m.mesh.faces,
                    &dlights,
                    frame.camera.pos,
                    frame.opts,
                );
            }
    }
    }}

    pub(super) unsafe fn render_bots(&self, frame: &RenderFrame<'_>, ctf: Option<&crate::engine::ctf::CtfMatch>, dlights: &[([f32; 3], f32, [f32; 3])], stencil_shadow_volumes: &mut Vec<StencilShadowVolume>, batch_shadows: &mut bool) { unsafe {
    // Stateful OG-style animation transitions with crossfaded lower/upper layers.
    for (bot, model) in self.bots.iter().zip(&self.bot_models) {
        let Some(bot_model) = model else { continue };
        let model = bot_model;
        if bot.health <= 0 && bot.gibbed { continue; }
        let pose = if bot.health <= 0 {
            let Some(slot) = bot_death_slot(&model.actions, (BOT_RESPAWN_DELAY - bot.respawn_timer).max(0.0), bot.death_variant) else {
                continue;
            };
            pose_bot_model(model, &[slot], &[])
        } else {
            pose_bot_model_stateful(model, &bot.anim)
        };
        if bot.health <= 0 && pose.is_none() { continue; }
        let weapon_matrix = pose.as_ref()
            .and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
        let posed_normals = pose.as_ref().and_then(|(_, matrices)| {
            model.model.mesh.skeleton.as_ref()
                .zip(model.model.mesh.rigid_source_normals.as_deref())
                .and_then(|(s, src)| s.rigid_normals_from_matrices(src, matrices).ok())
        });
        let model = &model.model;
        let vertices = pose.as_ref().map(|(vertices, _)| vertices.as_slice()).unwrap_or(&model.mesh.vertices);
        let normals = posed_normals.as_deref().unwrap_or(&model.mesh.normals);
        let use_smooth = normals.len() == vertices.len();
        let (amb255, dir255, ldir) = if frame.opts.model_lighting {
            self.sample_light_grid_and_dlights_255(
                bot.feet,
                &dlights,
                frame.opts.ambient_light_scale,
                frame.opts.direct_light_scale,
            )
        } else {
            ([255.0, 255.0, 255.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
        };
        let amb = amb255.map(|v| (v / 255.0).max(0.0));
        let dir_col = dir255.map(|v| (v / 255.0).max(0.0));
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
        // Keep model-space vertices for shadows and damage layers.
        // RendOGL draws each rigid batch with a world-space bone
        // matrix; rounding the translation after camera subtraction
        // loses precision far from the map origin.
        let local_pose = pose.as_ref().and_then(|(_, matrices)| {
            let sk = model.mesh.skeleton.as_ref()?;
            let entity = weapon_entity_matrix(bot.feet, [0., bot.yaw, 0.])?;
            let local = sk.skin_vertices(model.mesh.rigid_source_vertices.as_deref()?, matrices, true).ok()?;
            let mut owners = vec![usize::MAX; local.len()];
            for (i, &(start, count)) in sk.vertex_ranges.iter().enumerate() {
                owners.get_mut(start..start.checked_add(count)?)?.fill(i);
            }
            for (face, _) in &model.mesh.faces {
                let [a, b, c] = face.map(|i| owners[i as usize]);
                if a >= matrices.len() || a != b || a != c { return None; }
            }
            let basis = [frame.cam_right, frame.cam_up, frame.cam_forward.map(|x| -x)];
            let transforms: Vec<_> = matrices.iter().map(|m| {
                let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(&entity, m);
                let eye_m = if let Some(view) = frame.captured_view {
                    crate::renderer::formats::skeleton::smd_pose::mul::<true>(&view, &world)
                } else {
                    weapon_world_to_eye(world, basis, frame.eff_cam_pos)
                };
                let bl = bone_light(&world, ldir);
                (eye_m, bl)
            }).collect();
            Some((local, owners, transforms))
        });
        glPushMatrix();
        let mut last_bone = usize::MAX;
        apply_cull_mode(model.cull_mode);
        glBegin(GL_TRIANGLES);
        for (verts, uvs) in &model.mesh.faces {
            if !frame.opts.no_bind_textures && self.face_uses_robot_damage_layer(bot_model, verts, &bot.body_group_levels) {
                continue;
            }
            if let Some((local, owners, transforms)) = &local_pose {
                let bone = owners[verts[0] as usize];
                if bone != last_bone {
                    glEnd();
                    glLoadIdentity();
                    glMultMatrixf(transforms[bone].0.as_ptr());
                    if frame.opts.enhanced_shadows && bot.health > 0 {
                        stencil_batch(local, model.mesh.faces.iter().copied()
                            .filter(|(v,_)| owners[v[0] as usize] == bone), transforms[bone].1);
                        *batch_shadows = true;
                        apply_cull_mode(model.cull_mode);
                    }
                    glBegin(GL_TRIANGLES);
                    last_bone = bone;
                }
            }
            let face_dot = if use_smooth {
                0.0
            } else {
                let p0 = vertices[verts[0] as usize];
                let p1 = vertices[verts[1] as usize];
                let p2 = vertices[verts[2] as usize];
                let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                let nx = e1[1] * e2[2] - e1[2] * e2[1];
                let ny = e1[2] * e2[0] - e1[0] * e2[2];
                let nz = e1[0] * e2[1] - e1[1] * e2[0];
                let len = (nx * nx + ny * ny + nz * nz).sqrt();
                if len > 1e-6 {
                    ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                } else {
                    0.0
                }
            };
            for k in 0..3 {
                let vi = verts[k] as usize;
                let raw_dot = if let Some(((_, _, transforms), src)) = local_pose.as_ref()
                    .zip(model.mesh.rigid_source_normals.as_ref()) {
                    let light = transforms[last_bone].1;
                    let n = src[vi];
                    (light[0] * n[0] + light[1] * n[1] + light[2] * n[2]).max(0.0)
                } else if use_smooth {
                    let n = normals[vi];
                    (n[0] * local_ldir[0] + n[1] * local_ldir[1] + n[2] * local_ldir[2]).max(0.0)
                } else {
                    face_dot
                };
                let dot = if frame.opts.hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                let lit = |i: usize| packed_light_255(amb255[i] * base_tint[i], dir255[i] * base_tint[i], dot);
                glColor4f(lit(0), lit(1), lit(2), 1.0);
                let v = local_pose.as_ref().map_or(vertices[vi], |p| p.0[vi]);
                let uv = model.mesh.texcoords[uvs[k] as usize];
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(v[0], v[1], v[2]);
            }
        }
        glEnd();
        glDisable(GL_CULL_FACE);
        glPopMatrix();
        if !frame.opts.no_bind_textures {
            if bot_model.is_robotic {
                if frame.opts.tex_procedures {
                    for &lvl in &bot.body_group_levels {
                        if lvl > 0 {
                            let proc_tex = self.impact_anims.robot_damage_overlay[(lvl - 1) as usize];
                            self.advance_procedural_texture_by_id(proc_tex, frame.time_sec);
                        }
                    }
                }
                self.draw_robot_damage_layers(
                    bot_model,
                    vertices,
                    &bot.body_group_levels,
                    Some((amb, dir_col, local_ldir, frame.opts.hw_lights, base_tint)),
                    [1.0, 1.0, 1.0],
                );
            } else {
                self.draw_bot_blood_overlays(bot_model, vertices, &bot.body_group_levels, frame.opts.show_blood);
            }
        }
        if frame.opts.enhanced_shadows
            && local_pose.is_none()
            && bot.health > 0
            && (frame.opts.no_vis || self.point_visible_from_raw_leaf(frame.raw_pvs_cam_leaf, bot.feet, frame.opts.portals))
        {
            self.push_actor_stencil_shadow(
                stencil_shadow_volumes,
                bot.feet,
                bot.yaw,
                vertices,
                &model.mesh.faces,
                &dlights,
                frame.camera.pos,
                frame.opts,
            );
        }
        if let Some(matrix) = weapon_matrix {
            if frame.opts.enhanced_shadows
                && local_pose.is_none()
                && bot.health > 0
                && (frame.opts.no_vis || self.point_visible_from_raw_leaf(frame.raw_pvs_cam_leaf, bot.feet, frame.opts.portals))
            {
                self.push_held_weapon_stencil_shadow(
                    stencil_shadow_volumes,
                    bot.feet,
                    bot.yaw,
                    bot.active_weapon,
                    matrix,
                    &dlights,
                    frame.camera.pos,
                    frame.opts,
                );
            }
            let held_world = weapon_entity_matrix(bot.feet, [0., bot.yaw, 0.]).map(|entity|
                crate::renderer::formats::skeleton::smd_pose::mul::<true>(&entity, matrix));
            self.draw_attachment_lit(
                bot.active_weapon,
                held_world.as_ref().unwrap_or(matrix),
                bot.health > 0 && bot.fire_animation_remaining > 0.0,
                frame.opts.model_lighting.then_some((amb255, dir255, if held_world.is_some() { ldir } else { local_ldir })),
                held_world.map(|_| ([frame.cam_right, frame.cam_up, frame.cam_forward.map(|x| -x)], frame.eff_cam_pos)),
                held_world.and(frame.captured_view),
                frame.opts.enhanced_shadows && local_pose.is_some() && bot.health > 0,
            );
        }
        glPopMatrix();
        if bot.health > 0
            && (frame.opts.team_game || ctf.is_some())
            && bot.roster.option(b"t") == Some(b"1")
            && let Some((spec, frames)) = &self.impact_anims.friend_sprite
        {
            // ClientEmitEntitySpriteEffect (0x1000f440): origin.z + 70.0 (render_origin is feet), radius 10.0.
            let inst = PolyBlendInstance::simple(
                [bot.feet[0], bot.feet[1], bot.feet[2] + 70.0],
                spec.clone(),
                frames.clone(),
                0.0,
            );
            glEnable(GL_BLEND);
            draw_poly_blend_instance(&inst, frame.camera.pos, frame.cam_right, frame.cam_up, self.sun_dir, frame.time_sec);
            glDisable(GL_BLEND);
        }
    }
    }}

    pub(super) unsafe fn render_simple_items(&self, frame: &RenderFrame<'_>, view: &[f32; 16]) { unsafe {
    // Simple Items (`cg_IconItems` / `ClientQueueWeaponMediaObject` 0x1000a0c0,
    // `simpleitems.ses`: additive `ONE ONE`, `Cull = Twosided`, `Scale = 16`, `ORIENTS.ses` Z offset).
    if frame.opts.simple_items && !frame.opts.no_mesh_model {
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

    }}

    pub(super) unsafe fn render_demo_entities(&self, frame: &RenderFrame<'_>, dlights: &[([f32; 3], f32, [f32; 3])], batch_shadows: &mut bool) { unsafe {
    // Pass 5b: Recorded demo playback entities (before Pass 6 depth clear)
    if !self.demo_entities.is_empty() && !frame.opts.no_mesh_model {
        glDisable(GL_BLEND);
        glEnable(GL_DEPTH_TEST);
        glDepthFunc(GL_LEQUAL);
        glDepthMask(1);
        glMatrixMode(GL_MODELVIEW);
        let mut demo_shadow_volumes: Vec<StencilShadowVolume> = Vec::new();
        let planes = frame.procedure_planes();
        for ent in &self.demo_entities {
            let key = ent.model_name.to_ascii_lowercase();
            let (amb, dir, ldir) = if frame.opts.model_lighting {
                self.sample_light_grid_and_dlights_scaled(
                    ent.origin,
                    &dlights,
                    frame.opts.ambient_light_scale,
                    frame.opts.direct_light_scale,
                )
            } else {
                ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            };
            let (sy, cy) = ent.yaw.to_radians().sin_cos();
            let local_ldir = [
                ldir[0] * cy + ldir[1] * sy,
                -ldir[0] * sy + ldir[1] * cy,
                ldir[2],
            ];
            let lit = [
                (amb[0] + dir[0] * 0.55).clamp(0.0, 1.0),
                (amb[1] + dir[1] * 0.55).clamp(0.0, 1.0),
                (amb[2] + dir[2] * 0.55).clamp(0.0, 1.0),
            ];
            glPushMatrix();
            glTranslatef(ent.origin[0], ent.origin[1], ent.origin[2]);
            glRotatef(ent.yaw, 0.0, 0.0, 1.0);
            if let Some(Some(cached)) = self.demo_smd_models.get(&key) {
                let (model, pose, weapon_bone) = match cached {
                    DemoModel::Rigid(mesh) => (mesh, None, None),
                    DemoModel::Player(player) => match pose_demo_player(ent, player) {
                        Some((pose, bone)) => (&player.model, Some(pose), bone),
                        None => (&player.model, None, None),
                    },
                };
                let base_tint = if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    [1.0f32, 1.0, 1.0]
                } else {
                    glDisable(GL_TEXTURE_2D);
                    [0.75f32, 0.78, 0.82]
                };
                let posed_normals = pose.as_ref().and_then(|(_, matrices)| {
                    model.mesh.skeleton.as_ref()
                        .zip(model.mesh.rigid_source_normals.as_deref())
                        .and_then(|(s, src)| s.rigid_normals_from_matrices(src, matrices).ok())
                });
                let vertices = pose.as_ref().map_or(model.mesh.vertices.as_slice(), |(v, _)| v.as_slice());
                let normals = posed_normals.as_deref().unwrap_or(&model.mesh.normals);
                // Rigid pickups use the gameplay stencil pass. The mesh itself
                // decrements the silhouette before the final shadow overlay.
                if frame.opts.enhanced_shadows && matches!(cached, DemoModel::Rigid(_)) {
                    stencil_batch(vertices, model.mesh.faces.iter().copied(), local_ldir);
                    *batch_shadows = true;
                }
                if let DemoModel::Player(player) = cached
                    && player.is_robotic && ent.damage_levels.iter().any(|&l| l > 0)
                    && frame.opts.tex_procedures && !frame.opts.no_bind_textures
                    && let Some((_, matrices)) = &pose
                    && let Some(skin) = &model.mesh.skeleton
                    && let Some(entity) = weapon_entity_matrix(ent.origin, [0., ent.yaw, 0.])
                    && matrices.iter().zip(&skin.bone_bounds).any(|(m, bounds)| {
                        let world = crate::renderer::formats::skeleton::smd_pose::mul::<true>(&entity, m);
                        super::math::bone_visible(&planes, &world, bounds)
                    })
                {
                    for level in [1, 2] {
                        if ent.damage_levels.contains(&level) {
                            let id = self.impact_anims.robot_damage_overlay[level as usize - 1];
                            self.advance_procedural_texture_by_id(id, frame.material_time);
                        }
                    }
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                }
                if frame.opts.model_lighting && model.lighting_diffuse {
                    draw_smd_triangles_lit(
                        vertices,
                        normals,
                        &model.mesh,
                        amb,
                        dir,
                        local_ldir,
                        base_tint,
                        frame.opts.hw_lights,
                    );
                } else {
                    glColor4f(base_tint[0], base_tint[1], base_tint[2], 1.0);
                    draw_smd_triangles(vertices, &model.mesh);
                }
                if let DemoModel::Player(player) = cached
                    && !frame.opts.no_bind_textures
                {
                    if player.is_robotic {
                        self.draw_robot_damage_layers(player, vertices, &ent.damage_levels,
                            (frame.opts.model_lighting && model.lighting_diffuse)
                                .then_some((amb, dir, local_ldir, frame.opts.hw_lights, base_tint)),
                            base_tint);
                    } else {
                        self.draw_bot_blood_overlays(player, vertices, &ent.damage_levels, frame.opts.show_blood);
                    }
                }
                if let Some((_, matrices)) = &pose
                    && let Some(matrix) = weapon_bone.and_then(|i| matrices.get(i))
                    && ent.weapon < self.hand_models.len()
                {
                    if frame.opts.enhanced_shadows {
                        self.push_held_weapon_stencil_shadow(
                            &mut demo_shadow_volumes,
                            ent.origin,
                            ent.yaw,
                            ent.weapon,
                            matrix,
                            &dlights,
                            frame.camera.pos,
                            frame.opts,
                        );
                    }
                    self.draw_held_weapon(
                        ent.weapon,
                        matrix,
                        ent.death.is_none() && ent.muzzle_flash,
                        frame.opts.model_lighting.then_some((amb, dir, local_ldir)),
                    );
                }
                if frame.opts.enhanced_shadows && matches!(cached, DemoModel::Player(_)) {
                    self.push_actor_stencil_shadow(
                        &mut demo_shadow_volumes,
                        ent.origin,
                        ent.yaw,
                        vertices,
                        &model.mesh.faces,
                        &dlights,
                        frame.camera.pos,
                        frame.opts,
                    );
                }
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
        if frame.opts.enhanced_shadows && !demo_shadow_volumes.is_empty() {
            draw_deferred_stencil_volumes(&demo_shadow_volumes);
            *batch_shadows = true;
        }
    }

    }}
}
