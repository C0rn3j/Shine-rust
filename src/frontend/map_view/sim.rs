use std::os::raw::c_int;
use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;

use super::gl::*;
use super::types::*;
use super::*;
use super::loader::*;

/// Computes the next bot fire cooldown matching OG `ShineEng.dll` `AICallback_*_Fire_Check*`
/// (`0x100af630`–`0x100b6360`) and `CheckBotWeaponFireConditions` (`0x100af3b0`).
///
/// For Machinegun (`1`) and Elektra (`7`), skills `0..=8` fire in bursts of `1.5 + skill * 0.2s`
/// followed by a pause of `(9 - skill) * 0.2s`. Skill `9` fires continuously while aligned.
pub(super) fn bot_weapon_fire_cooldown(
    weapon_idx: usize,
    skill: u8,
    wdef_interval: f32,
    rifle_delay: f32,
    burst_elapsed: &mut f32,
    pause_remaining: &mut f32,
) -> f32 {
    let skill = skill.min(9);
    let skill_delay = f32::from(9 - skill);
    match weapon_idx {
        // Pistol (`0x100b5b60`): `(9 - skill) * 0.22s` for skill < 9.
        0 => wdef_interval + if skill < 9 { skill_delay * 0.22 } else { 0.0 },
        // Machinegun (`0x100af630`) / Elektra (`0x100b5f30`): burst/pause for skill < 9.
        1 | 7 => {
            let base = if weapon_idx == 7 { 0.1 } else { wdef_interval };
            if skill < 9 {
                let max_burst = 1.5 + f32::from(skill) * 0.2;
                *burst_elapsed += base;
                if *burst_elapsed > max_burst {
                    *burst_elapsed = 0.0;
                    *pause_remaining = skill_delay * 0.2;
                }
            } else {
                *burst_elapsed = 0.0;
                *pause_remaining = 0.0;
            }
            base
        }
        // Shotgun (`0x100b0050` / `0x100b0410`): `(9 - skill) * 0.20s` for skill < 9.
        2 => wdef_interval.max(0.35) + if skill < 9 { skill_delay * 0.20 } else { 0.0 },
        // Grenade launcher (`0x100b2440` / `0x100b2720`): `(9 - skill) * 0.35s` for skill < 9.
        3 => wdef_interval + if skill < 9 { skill_delay * 0.35 } else { 0.0 },
        // Rifle (`0x100b07c0` / `0x100b0aa0`): `(9 - skill) * 0.20s` for skill < 9.
        4 => wdef_interval.max(rifle_delay) + if skill < 9 { skill_delay * 0.20 } else { 0.0 },
        // Rocket launcher (`0x100b2da0` / `0x100b30a0`): `(9 - skill) * 0.35s` for skill < 9.
        5 => wdef_interval + if skill < 9 { skill_delay * 0.35 } else { 0.0 },
        // Hyperblaster (`0x100b0e60`): continuous fire while target is visible.
        6 => wdef_interval,
        // Supersonic (`0x100b5840`): always applies `(9 - skill) * 0.35s`.
        8 => wdef_interval + skill_delay * 0.35,
        _ => wdef_interval.max(0.35) + if skill < 9 { skill_delay * 0.20 } else { 0.0 },
    }
}

/// Returns the minimum `dot(forward, dir_to_target)` required before a bot pulls the trigger,
/// matching OG `ShineEng.dll` `AICallback_*_Fire_Check*` (`0x100af630`–`0x100b6360`).
pub(super) fn bot_weapon_aim_dot_threshold(weapon_idx: usize) -> f32 {
    match weapon_idx {
        6 => 0.65,                 // Hyperblaster (`0x100b0e60`)
        0 | 1 | 2 | 7 => 0.75,     // Pistol, Machinegun, Shotgun, Elektra
        3 | 5 => 0.85,             // Grenade launcher, Rocket launcher
        4 => 0.95,                 // Sniper rifle (`0x100b07c0`)
        8 => 10.0_f32.to_radians().cos(), // Supersonic (`0x100b5840`: < 10 deg error)
        _ => 0.75,
    }
}

/// Steps `current_yaw` toward `target_yaw` along the shortest angular arc, clamped to
/// `max_step_deg` (`32.0` deg/tick in `UpdateBotMovementAndAimControls` `0x100ce580`).
pub(super) fn bot_turn_toward_yaw(current_yaw: f32, target_yaw: f32, max_step_deg: f32) -> f32 {
    let mut delta = target_yaw - current_yaw;
    while delta > 180.0 { delta -= 360.0; }
    while delta < -180.0 { delta += 360.0; }
    let step = delta.clamp(-max_step_deg, max_step_deg);
    current_yaw + step
}

/// Applies OG bot angular aim wobble (`UpdateBotMovementAndAimControls` `0x100ce580`)
/// and weapon spread (`ServerFireHitscanAndSpawnImpact` `0x1011b060`) to a normalized aim vector.
pub(super) fn bot_apply_og_aim_and_spread(
    dir: [f32; 3],
    weapon_idx: usize,
    skill: u8,
    rules: &WeaponRulesOverrides,
    seed: u32,
) -> [f32; 3] {
    let mut rng = seed ^ 0x9e37_79b9;
    let mut next_centered = || {
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (((rng >> 16) & 0x7fff) as f32 / 32767.0) - 0.5
    };
    let len_xy = dir[0].hypot(dir[1]);
    let (right, up) = if len_xy > 1e-4 {
        let r = [-dir[1] / len_xy, dir[0] / len_xy, 0.0];
        let u = [
            dir[1] * r[2] - dir[2] * r[1],
            dir[2] * r[0] - dir[0] * r[2],
            dir[0] * r[1] - dir[1] * r[0],
        ];
        (r, u)
    } else {
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
    };
    // Skill-scaled angular wobble: f = 10 - skill, max half-angle = 0.5 * f * (0.1*f + 1) * 0.5 deg.
    let f = 10.0 - f32::from(skill.min(9));
    let wobble_deg = f * (f * 0.1 + 1.0) * 0.5;
    let wobble_tan = (wobble_deg.to_radians()).tan();
    let mut wx = next_centered() * wobble_tan;
    let mut wy = next_centered() * wobble_tan;
    // Weapon spread (`ServerFireHitscanAndSpawnImpact` `0x1011b060`): 2 * (rand - 0.5) * spread / 8192.
    let (hs, vs) = match weapon_idx {
        0 if rules.og_inaccuracy => (rules.pistol_hspread, rules.pistol_vspread),
        1 if rules.og_inaccuracy => (rules.machinegun_hspread, rules.machinegun_vspread),
        2 => (rules.shotgun_hspread, rules.shotgun_vspread),
        _ => (0, 0),
    };
    if hs > 0 || vs > 0 {
        wx += next_centered() * 2.0 * (hs as f32 / 8192.0);
        wy += next_centered() * 2.0 * (vs as f32 / 8192.0);
    }
    let raw = [
        dir[0] + right[0] * wx + up[0] * wy,
        dir[1] + right[1] * wx + up[1] * wy,
        dir[2] + right[2] * wx + up[2] * wy,
    ];
    let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt().max(1e-6);
    [raw[0] / len, raw[1] / len, raw[2] / len]
}

impl LoadedMap {
    pub(crate) fn view_weapon_frame_time(&self, weapon: usize) -> f32 {
        self.hand_models.get(weapon).and_then(Option::as_ref)
            .and_then(|hand| hand.view.as_ref())
            .and_then(|view| view.action.as_ref())
            .and_then(|action| action.frame_time)
            .filter(|time| time.is_finite() && *time > 0.0)
            .unwrap_or(0.033)
    }
    /// Change the filtering of textures owned by this map, without affecting UI textures.
    pub fn set_texture_filter(&self, linear: bool) {
        self.set_texture_filter_options(linear, false, false, false);
    }

    /// Apply texture filtering, mipmap mode, and anisotropic filtering to map-owned textures,
    /// matching OG `SetTextureFilterByName` (`0x200805e0`).
    pub fn set_texture_filter_options(
        &self,
        linear: bool,
        mip_mapping: bool,
        trilinear: bool,
        anisotropic: bool,
    ) {
        const GL_NEAREST: c_int = 0x2600;
        const GL_NEAREST_MIPMAP_NEAREST: c_int = 0x2700;
        const GL_LINEAR_MIPMAP_NEAREST: c_int = 0x2701;
        const GL_LINEAR_MIPMAP_LINEAR: c_int = 0x2703;
        const GL_TEXTURE_MAX_ANISOTROPY_EXT: u32 = 0x84FE;
        let min_filter = if mip_mapping {
            if trilinear {
                GL_LINEAR_MIPMAP_LINEAR
            } else if linear {
                GL_LINEAR_MIPMAP_NEAREST
            } else {
                GL_NEAREST_MIPMAP_NEAREST
            }
        } else if linear {
            GL_LINEAR
        } else {
            GL_NEAREST
        };
        let mag_filter = if linear || trilinear { GL_LINEAR } else { GL_NEAREST };
        let aniso = if anisotropic { 2.0f32 } else { 1.0f32 };
        let supports_aniso = unsafe {
            let ext_ptr = glGetString(0x1F03); // GL_EXTENSIONS
            !ext_ptr.is_null()
                && std::ffi::CStr::from_ptr(ext_ptr.cast())
                    .to_string_lossy()
                    .split_whitespace()
                    .any(|e| e == "GL_EXT_texture_filter_anisotropic")
        };
        let lava_id = self.lava.as_ref().map(|c| c.borrow().0);
        let purple_id = self.purple_fire.as_ref().map(|c| c.borrow().0);
        let blue_id = self.blue_fire.as_ref().map(|c| c.borrow().0);
        let red_id = self.red_fire.as_ref().map(|c| c.borrow().0);
        let sparks = self.spark_procedures.borrow();
        let waters = self.water_procedures.borrow();
        unsafe {
            for &id in &self.owned_textures {
                if self.lightmap_ids.contains(&id) {
                    continue;
                }
                let is_procedural = lava_id == Some(id)
                    || purple_id == Some(id)
                    || blue_id == Some(id)
                    || red_id == Some(id)
                    || sparks.iter().any(|(pid, _)| *pid == id)
                    || waters.iter().any(|(pid, _)| *pid == id)
                    || self.no_mipmaps_textures.contains(&id);
                glBindTexture(GL_TEXTURE_2D, id);
                let effective_min = if is_procedural {
                    mag_filter
                } else {
                    #[cfg(not(target_os = "emscripten"))]
                    let has_mips = {
                        let mut mip1_w: c_int = 0;
                        glGetTexLevelParameteriv(GL_TEXTURE_2D, 1, 0x1000, &mut mip1_w);
                        mip1_w > 0
                    };
                    #[cfg(target_os = "emscripten")]
                    let has_mips = true;
                    if has_mips { min_filter } else { mag_filter }
                };
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, effective_min);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, mag_filter);
                if supports_aniso {
                    glTexParameterf(GL_TEXTURE_2D, GL_TEXTURE_MAX_ANISOTROPY_EXT, aniso);
                }
            }
        }
    }

    /// Rebuild curved Bezier patch meshes when `world_detail` (`0`=High, `1`=Medium, `2`=Low) changes.
    pub fn set_world_detail(&mut self, world_detail: u8) {
        if self.world_detail == world_detail {
            return;
        }
        self.world_detail = world_detail;
        let threshold = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_subdivisions(world_detail);
        for surf in &mut self.surfaces {
            let Some(src) = &mut surf.patch_source else {
                continue;
            };
            if let Ok(mesh) = crate::renderer::formats::slv_geometry::Geometry::tessellate_patch_grid_adaptive(
                src.width,
                src.height,
                &src.control,
                threshold,
            ) {
                src.grid_width = mesh.grid_width;
                src.grid_height = mesh.grid_height;
                src.row_lod_errors = mesh.row_lod_errors;
                src.col_lod_errors = mesh.col_lod_errors;
                surf.vertices = mesh.vertices;
                surf.indices = mesh.indices;
            }
        }
    }

    /// Native preview assumes the local player is blue (team 1).
    pub fn select_blue_team_spawn(&mut self) {
        if let Some(&(position, yaw)) = self.team_spawns[0].first() {
            self.spawn_pos = position;
            self.spawn_yaw = yaw;
        }
    }

    pub(super) fn choose_spawn(&self, team_game: bool, team: Option<&[u8]>, occupied: &[[f32; 3]]) -> ([f32; 3], f32) {
        let team_index = if team_game {
            match team { Some(b"1") => Some(0), Some(b"2") => Some(1), _ => None }
        } else { None };
        let (points, cursor) = match team_index {
            Some(i) if !self.team_spawns[i].is_empty() => (&self.team_spawns[i], &self.spawn_cursors[i + 1]),
            _ => (&self.bot_spawns, &self.spawn_cursors[0]),
        };
        if points.is_empty() { return (self.spawn_pos, self.spawn_yaw); }
        let start = cursor.get() % points.len();
        let index = (0..points.len()).map(|offset| (start + offset) % points.len())
            .find(|&i| occupied.iter().all(|other| {
                (0..3).map(|axis| (points[i].0[axis] - other[axis]).powi(2)).sum::<f32>() > 32.0 * 32.0
            })).unwrap_or(start);
        cursor.set((index + 1) % points.len());
        points[index]
    }

    pub fn select_player_respawn(&self, team_game: bool) -> ([f32; 3], f32) {
        let occupied: Vec<_> = self.bots.iter().filter(|bot| bot.health > 0).map(|bot| bot.feet).collect();
        self.choose_spawn(team_game, Some(b"1"), &occupied)
    }

    /// Telefrags any alive bot or non-gibbed corpse overlapping a freshly spawned player at `feet`.
    /// Matches `KillEntitiesInTeleporterBox` (`0x10119ca0`): 1000 damage to any overlapping target
    /// with `flTakedamage != 0` (alive or `cDeadflag == 1`).
    pub fn telefrag_bots_at(&mut self, feet: [f32; 3]) -> Vec<usize> {
        let mut killed = Vec::new();
        let mut splatters = Vec::new();
        for (i, bot) in self.bots.iter_mut().enumerate() {
            if bot.health <= 0 && bot.gibbed {
                continue;
            }
            let overlap_xy = (bot.feet[0] - feet[0]).abs() < PLAYER_RADIUS * 2.0
                && (bot.feet[1] - feet[1]).abs() < PLAYER_RADIUS * 2.0;
            let overlap_z = bot.feet[2] < feet[2] + PLAYER_HEIGHT && bot.feet[2] + PLAYER_HEIGHT > feet[2];
            if overlap_xy && overlap_z {
                let was_alive = bot.health > 0;
                let robotic = bot.is_robotic();
                bot.health = 0;
                bot.gibbed = true;
                bot.gibbed_now = true;
                if was_alive {
                    bot.respawn_timer = BOT_RESPAWN_DELAY;
                    bot.deaths = bot.deaths.saturating_add(1);
                    killed.push(i);
                }
                splatters.push((bot.feet, robotic));
            }
        }
        for (bfeet, robotic) in splatters {
            self.splatter_blood_nearby([bfeet[0], bfeet[1], bfeet[2] + PLAYER_HEIGHT * 0.5], [0.0, 0.0, -1.0], robotic);
        }
        self.telefrag_player_corpses_at(feet);
        killed
    }

    /// Returns the index of the nearest alive bot under the given view ray.
    pub fn target_bot_under_crosshair(&self, start: [f32; 3], dir: [f32; 3], max: f32) -> Option<usize> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 {
            return None;
        }
        let dir = dir.map(|x| x / length);
        let wall = self
            .trace_ray(start, dir, max)
            .map(|p| (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt())
            .unwrap_or(max);
        self.bots
            .iter()
            .enumerate()
            .filter(|(_, b)| b.health > 0)
            .filter_map(|(i, b)| player_ray_distance(start, dir, b.feet, wall).map(|d| (i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    /// Keep moving-brush collision in the same scene-clock pose as rendering.
    pub fn set_rotator_time(&mut self, time: f32) {
        if time.is_finite() && time >= 0.0 { self.rotator_time = time; }
    }

    /// Approximate player touch dispatch and moving-brush contact. Returns
    /// damage for an unresolved push, rate-limited independently of hazards.
    pub fn step_rotators(&mut self, feet: &mut [f32; 3], dt: f32) -> i32 {
        if !dt.is_finite() || dt <= 0.0 { return 0; }
        let now_corpse = self.rotator_time;
        self.player_corpses.retain(|c| now_corpse < c.despawn_time);
        update_gravity_controls(&mut self.gravity_controls, &mut self.gravity_triggers, *feet);
        self.rotator_damage_cooldown = (self.rotator_damage_cooldown - dt).max(0.0);
        for trigger in &mut self.rotator_triggers {
            let inside = (0..2).all(|i| feet[i] + PLAYER_RADIUS >= trigger.bounds_min[i]
                && feet[i] - PLAYER_RADIUS <= trigger.bounds_max[i])
                && feet[2] + PLAYER_HEIGHT >= trigger.bounds_min[2]
                && feet[2] <= trigger.bounds_max[2];
            if inside && !trigger.inside {
                for &index in &trigger.targets {
                    if let Some(rot) = self.rotators.get_mut(index) {
                        rot.toggle(self.rotator_time);
                        let event_sound = if rot.active {
                            rot.sounds.sound_start.as_ref()
                        } else {
                            rot.sounds.sound_stop.as_ref()
                        };
                        if let Some(path) = event_sound {
                            self.rotator_one_shots.push((path.clone(), rot.origin));
                        }
                    }
                }
            }
            trigger.inside = inside;
        }
        let now = self.rotator_time;
        let mut to_fire: Vec<String> = Vec::new();
        self.pending_triggers.retain(|pending| {
            if now >= pending.fire_time {
                to_fire.push(pending.target.clone());
                false
            } else {
                true
            }
        });
        let mut button_lifts_to_press: Vec<usize> = Vec::new();
        for trigger in &mut self.effect_triggers {
            let inside = (0..2).all(|i| {
                feet[i] + PLAYER_RADIUS >= trigger.bounds_min[i]
                    && feet[i] - PLAYER_RADIUS <= trigger.bounds_max[i]
            }) && feet[2] + PLAYER_HEIGHT >= trigger.bounds_min[2]
                && feet[2] <= trigger.bounds_max[2];
            if inside && !trigger.inside && (!trigger.once || !trigger.fired) && now >= trigger.next_fire_time {
                trigger.fired = true;
                if trigger.wait > 0.0 {
                    trigger.next_fire_time = now + trigger.wait;
                }
                if let Some(lift_idx) = trigger.button_lift {
                    button_lifts_to_press.push(lift_idx);
                }
                if trigger.delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target: trigger.target.clone(),
                        fire_time: now + trigger.delay,
                    });
                } else {
                    to_fire.push(trigger.target.clone());
                }
            }
            trigger.inside = inside;
        }
        for lift_idx in button_lifts_to_press {
            if let Some(lift) = self.lifts.get_mut(lift_idx)
                && matches!(lift.phase, LiftPhase::Bottom | LiftPhase::Down)
            {
                lift.phase = LiftPhase::Up;
            }
        }
        for target in to_fire {
            self.trigger_targets(&target);
        }
        let prev_door_angles: Vec<f32> = self.rotators.iter().map(|r| r.door_angle).collect();
        for rot in &mut self.rotators {
            let Some(target_angle) = rot.door_target_angle else { continue; };
            let trigger = rot.door_automatic && (
                (feet[0] + PLAYER_RADIUS >= rot.trigger_min[0]
                    && feet[0] - PLAYER_RADIUS <= rot.trigger_max[0]
                    && feet[1] + PLAYER_RADIUS >= rot.trigger_min[1]
                    && feet[1] - PLAYER_RADIUS <= rot.trigger_max[1]
                    && feet[2] <= rot.trigger_max[2]
                    && feet[2] + PLAYER_HEIGHT >= rot.trigger_min[2])
                || self.bots.iter().any(|b| {
                    b.health > 0
                        && b.feet[0] + PLAYER_RADIUS >= rot.trigger_min[0]
                        && b.feet[0] - PLAYER_RADIUS <= rot.trigger_max[0]
                        && b.feet[1] + PLAYER_RADIUS >= rot.trigger_min[1]
                        && b.feet[1] - PLAYER_RADIUS <= rot.trigger_max[1]
                        && b.feet[2] <= rot.trigger_max[2]
                        && b.feet[2] + PLAYER_HEIGHT >= rot.trigger_min[2]
                })
            );
            let prev_phase = rot.door_phase;
            match rot.door_phase {
                LiftPhase::Bottom if trigger => rot.door_phase = LiftPhase::Up,
                LiftPhase::Down if trigger && rot.door_automatic => rot.door_phase = LiftPhase::Up,
                LiftPhase::Waiting(_) if trigger && rot.door_automatic => rot.door_phase = LiftPhase::Waiting(rot.door_wait),
                LiftPhase::Waiting(t) if t <= dt => rot.door_phase = LiftPhase::Down,
                LiftPhase::Waiting(t) => rot.door_phase = LiftPhase::Waiting(t - dt),
                _ => {}
            }
            match rot.door_phase {
                LiftPhase::Up => {
                    rot.door_angle = (rot.door_angle + rot.speed * dt).min(target_angle);
                    if rot.door_angle >= target_angle {
                        rot.door_phase = LiftPhase::Waiting(rot.door_wait);
                    }
                }
                LiftPhase::Down if !matches!(prev_phase, LiftPhase::Waiting(_)) => {
                    rot.door_angle = (rot.door_angle - rot.speed * dt).max(0.0);
                    if rot.door_angle <= 0.0 {
                        rot.door_phase = LiftPhase::Bottom;
                    }
                }
                _ => {}
            }
            rot.active = matches!(rot.door_phase, LiftPhase::Up | LiftPhase::Down);
            let door_open = match rot.door_phase {
                LiftPhase::Bottom => rot.starts_on,
                _ => true,
            };
            if door_open != rot.portal_open {
                rot.portal_open = door_open;
                if let Some((a1, a2)) = rot.portal_areas {
                    self.area_portals.set_portal(a1, a2, door_open);
                }
            }
            if rot.door_phase != prev_phase {
                let sound = match rot.door_phase {
                    LiftPhase::Up | LiftPhase::Down => rot.sounds.sound_start.as_ref(),
                    LiftPhase::Waiting(_) | LiftPhase::Bottom => rot.sounds.sound_stop.as_ref(),
                };
                if let Some(path) = sound {
                    self.rotator_one_shots.push((path.clone(), rot.origin));
                }
            }
        }
        let time = self.rotator_time;
        let mut blocked_damage = 0;
        for rot_index in 0..self.rotators.len() {
            let (is_door, prev_angle, curr_angle) = {
                let rot = &self.rotators[rot_index];
                if !rot.active { continue; }
                let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2] + 1.0];
                let max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT - 1.0];
                if rotator_box_contents(&self.collision, rot, min, max, time) & CONTENTS_SOLID_MASK == 0 {
                    continue;
                }
                if rot.door_target_angle.is_some() {
                    (true, prev_door_angles[rot_index], rot.door_angle)
                } else {
                    let previous = (time - dt).max(rot.changed_at);
                    (false, rot.angle(previous), rot.angle(time))
                }
            };
            let delta_angle = curr_angle - prev_angle;
            let mut pushed = false;
            // Match OG EntityTryPushMoveWithRollback (0x1004aec0):
            // rotate the player around the pusher origin by the brush's delta_angle.
            if delta_angle.abs() > 1e-4 {
                let rot = &self.rotators[rot_index];
                let rotated = rot.rotate_point_by_delta(*feet, delta_angle);
                if self.box_contents_except_rotator(rotated, PLAYER_RADIUS, PLAYER_HEIGHT, Some(rot_index))
                    & CONTENTS_SOLID_MASK == 0
                {
                    if !self.box_solid(rotated, PLAYER_RADIUS, PLAYER_HEIGHT) {
                        *feet = rotated;
                        pushed = true;
                    } else {
                        // Conservative brush bounds can still slightly touch after a rigid rotation;
                        // step along the direction of surface motion while world geometry stays clear.
                        let center = [feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5];
                        let moved = rot.rotate_point_by_delta(center, delta_angle);
                        let delta: [f32; 3] = std::array::from_fn(|i| moved[i] - center[i]);
                        let length = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                        if length > 0.0001 {
                            let direction = delta.map(|v| v / length);
                            for step in 1..=64 {
                                let distance = step as f32 * 0.5;
                                let candidate = std::array::from_fn(|i| feet[i] + direction[i] * distance);
                                if self.box_contents_except_rotator(candidate, PLAYER_RADIUS, PLAYER_HEIGHT, Some(rot_index))
                                    & CONTENTS_SOLID_MASK != 0
                                {
                                    break;
                                }
                                if !self.box_solid(candidate, PLAYER_RADIUS, PLAYER_HEIGHT) {
                                    *feet = candidate;
                                    pushed = true;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            if !pushed && self.box_solid(*feet, PLAYER_RADIUS, PLAYER_HEIGHT) {
                // Match OG EntityMovePusherChain (0x1004b3c0) + HandleRotatingBrushBlocked (0x10071a20):
                // roll back the pusher angle so it stops against the player instead of clipping through,
                // and apply crush damage on the 0.1s blocked think cadence (flNext_think_time += 0.1).
                let rot = &mut self.rotators[rot_index];
                if is_door {
                    rot.door_angle = prev_angle;
                } else {
                    rot.base_angle = prev_angle;
                    rot.changed_at = time;
                }
                if is_door {
                    if self.rotator_damage_cooldown <= 0.0 && rot.damage > 0 {
                        // OG DoorOnBlocked (0x10070980) sets flNext_think_time = now + 0.1.
                        self.rotator_damage_cooldown = 0.1;
                        blocked_damage = blocked_damage.max(rot.damage);
                    }
                } else if rot.damage > 0 {
                    // OG HandleRotatingBrushBlocked (0x10071a20) fires every blocked server frame
                    // with no internal cooldown (func_rotating has flNext_think_time == 0.0, so
                    // EntityMovePusherChain skips the +0.1s delay).
                    blocked_damage = blocked_damage.max(rot.damage);
                }
            }
        }
        blocked_damage
    }
}

fn load_player_model_for_team<F>(
    data: &Path,
    model: &[u8],
    team_game: bool,
    team: Option<&[u8]>,
    scripts: Option<&EffectorScriptIndex>,
    upload_texture: &mut F,
) -> Option<(LoadedBotModel, u32)>
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    let safe_name = !model.is_empty() && model.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if !safe_name {
        return None;
    }
    let filename = format!("{}.smd", String::from_utf8_lossy(model));
    let mut mesh = find_relative_file_ci(data, &["models", "players", &filename])
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())?;
    mesh.prepare_rigid_player_preview();
    let weapon_bone = mesh.skeleton.as_ref()
        .and_then(|s| player_weapon_bone(data, model, &s.bone_names));
    let actions = player_animation_actions(data, model);
    let texture_id = player_team_texture_name(&mesh.default_effector, team_game, team, scripts)
        .and_then(|name| upload_texture(&name))
        .filter(|&id| id != 0)
        .or_else(|| resolve_smd_texture_name(&mesh.default_effector, scripts)
            .and_then(|name| upload_texture(&name)))
        .unwrap_or(0);
    Some((LoadedBotModel { model: LoadedPickupModel { mesh, texture_id, lighting_diffuse: true }, actions, weapon_bone }, texture_id))
}

impl LoadedMap {
    /// Load the local player's selected model (`baster`, `lr300`, etc.) and team skin
    /// for third-person rendering (`ClientInitPlayerAppearanceAndTeamSkin` `0x100ed090`).
    pub fn load_local_player_model<F>(
        &mut self,
        data: &Path,
        model: &[u8],
        team_game: bool,
        team: Option<&[u8]>,
        mut upload_texture: F,
    ) -> bool
    where
        F: FnMut(&[u8]) -> Option<u32>,
    {
        let scripts = EffectorScriptIndex::scan_directory(data).ok();
        let Some((loaded_model, texture_id)) = load_player_model_for_team(
            data,
            model,
            team_game,
            team,
            scripts.as_ref(),
            &mut upload_texture,
        ) else {
            self.local_player_model = None;
            return false;
        };
        if texture_id != 0 {
            self.owned_textures.push(texture_id);
        }
        self.local_player_model = Some(loaded_model);
        true
    }

    /// Load roster-selected models and logic. Behavior is approximate and does
    /// not implement the original bot instruction interpreter.
    pub fn spawn_bot_previews<F>(
        &mut self,
        data: &Path,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        mut upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        self.bots.clear();
        self.bot_models.clear();
        let nav_name = format!("{}_rmp.map", self.name);
        self.bot_patrol_graph = find_relative_file_ci(data, &["BotMaps", &nav_name])
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| crate::engine::bot_logic::patrol_graph(&bytes))
            .unwrap_or_default();
        let scripts = EffectorScriptIndex::scan_directory(data).ok();
        let mut spawns = self.bot_spawns.clone();
        if team_game {
            spawns.extend(self.team_spawns.iter().flatten().copied());
        }
        spawns.retain(|(p, _)| (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>() > 32.0 * 32.0);
        spawns.sort_by(|a, b| {
            let distance = |p: [f32; 3]| (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>();
            distance(b.0).total_cmp(&distance(a.0))
        });
        let mut distinct: Vec<([f32; 3], f32)> = Vec::new();
        for spawn in spawns {
            if distinct.iter().all(|other| (0..3).map(|i| (spawn.0[i] - other.0[i]).powi(2)).sum::<f32>() > 32.0 * 32.0) {
                distinct.push(spawn);
            }
        }
        let mut warnings = Vec::new();
        let mut used = Vec::new();
        for (index, entry) in roster.iter().enumerate() {
            let preferred = if team_game {
                match entry.option(b"t") { Some(b"1") => Some(0), Some(b"2") => Some(1), _ => None }
            } else { None };
            let available = |p: &[f32; 3]| used.iter().all(|other: &[f32; 3]|
                (0..3).map(|i| (p[i] - other[i]).powi(2)).sum::<f32>() > 32.0 * 32.0);
            let spawn = preferred.and_then(|team| self.team_spawns[team].iter()
                .find(|(p, _)| available(p) && (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>() > 32.0 * 32.0))
                .or_else(|| distinct.iter().find(|(p, _)| available(p)));
            let Some(&(feet, yaw)) = spawn else {
                warnings.push(format!("No distinct spawn for bot {}", String::from_utf8_lossy(&entry.logic)));
                continue;
            };
            let safe_name = |v: &[u8]| !v.is_empty() && v.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
            if !safe_name(&entry.logic) {
                warnings.push("Invalid bot logic name".to_string());
                continue;
            }
            let logic_name = format!("{}.map", String::from_utf8_lossy(&entry.logic));
            let logic = find_relative_file_ci(data, &["Scripts", &logic_name])
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| crate::engine::bot_logic::parse(&bytes).ok());
            let Some(logic) = logic else {
                warnings.push(format!("Cannot load bot logic {logic_name}"));
                continue;
            };
            let model = entry.option(b"m").unwrap_or(&entry.logic);
            let Some((loaded_model, texture_id)) = load_player_model_for_team(
                data,
                model,
                team_game,
                entry.option(b"t"),
                scripts.as_ref(),
                &mut upload_texture,
            ) else {
                warnings.push(format!("Cannot load bot model {}", String::from_utf8_lossy(model)));
                continue;
            };
            if texture_id != 0 { self.owned_textures.push(texture_id); }
            self.bot_models.push(Some(loaded_model));
            self.bots.push(BotActor { roster: entry.clone(), logic, feet, yaw, health: 100, armor: 0,
                owned_weapons: [true, false, false, false, false, false, false, false, false],
                ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0], frags: 0, deaths: 0,
                respawn_timer: 0.0, velocity: [0.0; 3], on_ground: false, fire_cooldown: 0.5, fire_burst_elapsed: 0.0, fire_pause_remaining: 0.0, fire_animation_remaining: 0.0,
                active_weapon: 0, crouching: false, pain_animation_remaining: 0.0, death_variant: 0,
                pending_voice: None, gibbed_now: false, gibbed: false, drop_weapon_pending: false,
                water_level: 0, air_timer: 20.0, drown_tick_timer: 0.0, underwater_sound_timer: 0.0,
                step_sound_cooldown: 0.0, bob_cycle: 0.0, pain_voice_cooldown: 0.0,
                patrol_index: index, stuck_time: 0.0,
                patrol_target: None, patrol_previous: None, patrol_turn: index,
                strafe_side: (index & 1) != 0, strafe_timer: 0.0,
                teleport_cooldown: 0.0, jumppad_cooldown: 0.0, hurt_cooldown: 0.0,
                respawn_button_state: 0,
                hit_location_damage: [0; 4],
                hit_location_bleed: [0; 4],
                bleed_drop_timer: 0.0,
                bleed_accum: 0.0,
                boomer_timer: 0.0,
                protector_timer: 0.0,
                protector_regen_timer: 0.0,
                fatality_timer: 0.0,
                medipacks: 0 });
            used.push(feet);
        }
        warnings
    }

    /// Approximate bot/player hitscan collision, including BSP occlusion.
    pub fn damage_bot_ray(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32) -> Option<[f32; 3]> {
        self.damage_bot_ray_kind(start, dir, max, damage).map(|(p, _)| p)
    }

    pub fn damage_bot_ray_kind(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_kind_ignoring(start, dir, max, damage, None)
    }

    pub fn damage_bot_ray_kind_ignoring(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        ignore_bot: Option<usize>,
    ) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_tactical_ignoring(start, dir, max, damage, 0, None, ignore_bot)
    }

    pub fn damage_bot_ray_knockback(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32, knockback: i32) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_tactical(start, dir, max, damage, knockback, None)
    }

    pub fn damage_bot_ray_tactical(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
    ) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_tactical_ignoring(start, dir, max, damage, knockback, rules, None)
    }

    fn damage_bot_ray_tactical_ignoring(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
        ignore_bot: Option<usize>,
    ) -> Option<([f32; 3], bool)> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 || damage <= 0 { return None; }
        let dir = dir.map(|x| x / length);
        let wall = self.trace_ray(start, dir, max).map(|p| {
            (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt()
        }).unwrap_or(max);
        let hit = self.bots.iter().enumerate()
            .filter(|(i, b)| (b.health > 0 || !b.gibbed) && Some(*i) != ignore_bot)
            .filter_map(|(i, b)| player_ray_distance(start, dir, b.feet, wall).map(|d| (i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let (index, distance) = hit?;
        let hit_pos = std::array::from_fn(|i| start[i] + dir[i] * distance);
        let robotic = self.bots[index].is_robotic();
        let bot = &mut self.bots[index];
        let was_alive = bot.health > 0;
        if knockback > 0 {
            let kb_factor = rules.map_or(1.0, |r| r.tct_knockback_factor);
            let scale = (kb_factor * knockback as f32 * 500.0) / 200.0;
            bot.velocity[0] += dir[0] * scale;
            bot.velocity[1] += dir[1] * scale;
            bot.velocity[2] += dir[2] * scale;
        }
        if let Some(rules) = rules {
            let scaled_damage = if bot.boomer_timer > 0.0 { damage * 2 } else { damage };
            let view_height = if bot.crouching { 24.0 } else { PLAYER_EYE_HEIGHT };
            let (loc, mult) = if rules.tactical_mode {
                tactical_hit_location_and_multiplier(hit_pos[2], bot.feet[2], view_height)
            } else {
                (0, 1.0)
            };
            let absorbed = apply_armor_absorption(scaled_damage, &mut bot.armor, rules.tactical_mode, loc);
            let take = (scaled_damage - absorbed).max(0);
            let final_damage = if rules.tactical_mode {
                if !robotic && take > 0 {
                    let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    let max_bleed = rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                    bot.hit_location_damage[loc] = (f32::from(bot.hit_location_damage[loc]) + take as f32).min(max_dmg) as i16;
                    bot.hit_location_bleed[loc] = (f32::from(bot.hit_location_bleed[loc]) + take as f32).min(max_bleed) as i8;
                }
                if take > 0 {
                    ((take as f32) * mult).round().max(1.0) as i32
                } else {
                    0
                }
            } else {
                take
            };
            bot.apply_raw_health_damage(final_damage);
        } else {
            bot.apply_combat_damage(damage);
        }
        if was_alive && bot.health == 0 {
            bot.respawn_timer = BOT_RESPAWN_DELAY;
            bot.deaths = bot.deaths.saturating_add(1);
            self.splatter_blood_nearby(hit_pos, dir, robotic);
        } else if !was_alive && bot.gibbed_now {
            self.splatter_blood_nearby(hit_pos, dir, robotic);
        }
        Some((hit_pos, robotic))
    }

    /// HyperBlaster's Arcade-sized box against approximate standing bot bounds.
    /// The caller supplies the first world hit fraction; ties favor the world.
    pub fn damage_bot_blaster(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32) -> Option<[f32; 3]>
    {
        self.damage_bot_blaster_kind(start, end, wall_fraction, damage).map(|(p, _)| p)
    }

    pub fn damage_bot_blaster_kind(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32) -> Option<([f32; 3], bool)>
    {
        self.damage_bot_blaster_kind_ignoring(start, end, wall_fraction, damage, None)
    }

    /// Mirrors `SpawnOwnedProjectileEntity` (`0x1011c3c0`): skip `ignore_bot` (`pOwner`).
    pub fn damage_bot_blaster_kind_ignoring(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32, ignore_bot: Option<usize>) -> Option<([f32; 3], bool)>
    {
        if damage <= 0 { return None; }
        let (index, fraction) = nearest_projectile_actor(start, end, wall_fraction,
            self.bots.iter().enumerate().filter(|(i, b)| (b.health > 0 || !b.gibbed) && Some(*i) != ignore_bot).map(|(i, b)| (i, b.feet)))?;
        let robotic = self.bots[index].is_robotic();
        let bot = &mut self.bots[index];
        let was_alive = bot.health > 0;
        bot.apply_combat_damage(damage);
        let hit_pos = std::array::from_fn(|i| start[i] + (end[i] - start[i]) * fraction);
        let dir = std::array::from_fn(|i| end[i] - start[i]);
        let died = was_alive && bot.health == 0;
        if died { bot.respawn_timer = BOT_RESPAWN_DELAY; bot.deaths = bot.deaths.saturating_add(1); }
        if died || (!was_alive && bot.gibbed_now) {
            self.splatter_blood_nearby(hit_pos, dir, robotic);
        }
        Some((hit_pos, robotic))
    }

    /// Approximate explosive falloff; walls block damage to bot centers.
    pub fn damage_bots_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        self.damage_bots_splash_with_rules(origin, radius, damage, None, &WeaponRulesOverrides::default());
    }

    /// Explosive splash damage and knockback matching `ApplyRadiusDamageToEntities` (`0x10113e50`).
    /// Returns `(attacker_bot, victim_bot)` pairs for bot-vs-bot kills.
    pub fn damage_bots_splash_with_rules(
        &mut self,
        origin: [f32; 3],
        radius: f32,
        damage: i32,
        attacker_bot: Option<usize>,
        rules: &WeaponRulesOverrides,
    ) -> Vec<(usize, usize)> {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 { return Vec::new(); }
        let hits: Vec<_> = self.bots.iter().enumerate().filter(|(_, b)| b.health > 0 || !b.gibbed)
            .filter_map(|(index, bot)| {
                let center = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_HEIGHT * 0.5];
                let delta: [f32; 3] = std::array::from_fn(|i| center[i] - origin[i]);
                let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                if !distance.is_finite() || distance >= radius { return None; }
                if distance > 1e-4 && self.trace_ray(origin, delta.map(|v| v / distance), distance).is_some() { return None; }
                let dist_sq = distance * distance;
                let rad_sq = radius * radius;
                let falloff = (rad_sq - dist_sq) / rad_sq;
                let mut raw = falloff * damage as f32;
                let is_self = attacker_bot == Some(index);
                if is_self {
                    raw *= rules.tct_self_radius_damage_factor;
                }
                if bot.boomer_timer > 0.0 && !is_self {
                    raw *= 2.0;
                }
                let kb = raw * rules.tct_buhhh_kick_factor;
                let dir = if distance > 1e-4 {
                    delta.map(|v| v / distance)
                } else {
                    [0.0, 0.0, 1.0]
                };
                Some((index, raw.ceil() as i32, kb, dir, is_self))
            }).collect();
        let mut splatters = Vec::new();
        let mut bot_kills = Vec::new();
        for (index, amount, kb, dir, is_self) in hits {
            let robotic = self.bots[index].is_robotic();
            let bot = &mut self.bots[index];
            let push_scale = if is_self && !rules.tactical_mode { 1600.0 } else { 500.0 };
            let accel = (rules.tct_knockback_factor * kb * push_scale) / 200.0;
            bot.velocity[0] += dir[0] * accel;
            bot.velocity[1] += dir[1] * accel;
            bot.velocity[2] += dir[2] * accel;
            if accel > 50.0 {
                bot.on_ground = false;
            }
            let was_alive = bot.health > 0;
            let absorbed = apply_armor_absorption(amount, &mut bot.armor, rules.tactical_mode, 0);
            bot.apply_raw_health_damage((amount - absorbed).max(0));
            if was_alive && bot.health == 0 {
                bot.respawn_timer = BOT_RESPAWN_DELAY;
                bot.deaths = bot.deaths.saturating_add(1);
                if let Some(att) = attacker_bot {
                    if att == index {
                        bot.frags = bot.frags.saturating_sub(1);
                    }
                    bot_kills.push((att, index));
                }
                splatters.push((bot.feet, dir, robotic));
            } else if !was_alive && bot.gibbed_now {
                splatters.push((bot.feet, dir, robotic));
            }
        }
        for &(att, victim) in &bot_kills {
            if att != victim {
                self.bots[att].frags = self.bots[att].frags.saturating_add(1);
            }
        }
        for (feet, dir, robotic) in splatters {
            self.splatter_blood_nearby([feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5], dir, robotic);
        }
        bot_kills
    }

    /// Enclosed-space amplification matching `VolumeBuhhTraceRadialSamples` (`0x10060cb0`)
    /// + `VolumeBuhhScaleFromRadialTraces` (`0x10060dc0`): casts 26 radial rays of length
    /// `base_radius`, ignoring sky hits, and scales radius by `sqrt(boost + 1)` and damage
    /// by `boost + 1` where `boost = sum(1 - sqrt(fraction))`.
    pub fn compute_volume_buhh_scale(
        &self,
        origin: [f32; 3],
        base_radius: f32,
        base_damage: f32,
    ) -> (f32, f32) {
        if !base_radius.is_finite() || base_radius <= 0.0 || !base_damage.is_finite() {
            return (base_radius.max(0.0), base_damage.max(0.0));
        }
        let mut energy_boost = 0.0f32;
        for dir in VOLUME_BUHH_DIRS {
            let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1.0);
            let scale = base_radius / len;
            let end = [
                origin[0] + dir[0] * scale,
                origin[1] + dir[1] * scale,
                origin[2] + dir[2] * scale,
            ];
            let Ok(hit) = self.trace_world_box(origin, end, [-1.0; 3], [1.0; 3]) else {
                continue;
            };
            if hit.fraction < 1.0 && !self.trace_world_sky_hit(origin, end) {
                energy_boost += 1.0 - hit.fraction.max(0.0).sqrt();
            }
        }
        let mult = energy_boost + 1.0;
        (base_radius * mult.sqrt(), base_damage * mult)
    }

    /// Continuous `VolumeBuhhUpdateObjectForces` (`0x10062090`) cloud damage to bots.
    /// Uses `(1.0 - dist / radius)` falloff rather than OG's `dist / radius` quirk.
    pub fn apply_sonic_cloud_damage(&mut self, origin: [f32; 3], radius: f32, max_damage: f32, dt: f32) {
        if !radius.is_finite() || radius <= 0.0 || max_damage <= 0.0 || dt <= 0.0 {
            return;
        }
        let mut splatters = Vec::new();
        for bot in &mut self.bots {
            if bot.health <= 0 && bot.gibbed {
                continue;
            }
            let was_alive = bot.health > 0;
            let robotic = bot.is_robotic();
            let center = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_HEIGHT * 0.5];
            let dx = center[0] - origin[0];
            let dy = center[1] - origin[1];
            let dz = center[2] - origin[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist < radius {
                let falloff = (1.0 - dist / radius).max(0.0);
                let dmg = (max_damage * falloff * dt).round() as i32;
                if dmg > 0 {
                    let absorbed = apply_armor_absorption(dmg, &mut bot.armor, false, 0);
                    bot.apply_raw_health_damage((dmg - absorbed).max(0));
                    if was_alive && bot.health == 0 {
                        bot.respawn_timer = BOT_RESPAWN_DELAY;
                        bot.deaths = bot.deaths.saturating_add(1);
                        splatters.push((center, [dx, dy, dz], robotic));
                    } else if !was_alive && bot.gibbed_now {
                        splatters.push((center, [dx, dy, dz], robotic));
                    }
                }
            }
        }
        for (center, dir, robotic) in splatters {
            self.splatter_blood_nearby(center, dir, robotic);
        }
    }

    /// Radial wind & quake impulse matching `VolumeBuhhApplyNearbyImpulse` (`0x10061cc0`).
    pub fn apply_sonic_cloud_impulse(
        &mut self,
        origin: [f32; 3],
        radius: f32,
        rules: &WeaponRulesOverrides,
        dt: f32,
    ) {
        apply_sonic_cloud_impulse_to_bots(&mut self.bots, origin, radius, rules, dt);
    }

    /// Domination control-point capture & scoring (`TeamControlPointHandleTouch` `0x1006bc80`,
    /// `TeamControlPointThink` `0x10007910`).
    /// Returns `true` if any point changed team ownership this step.
    pub fn step_domination(&mut self, player_feet: [f32; 3], player_alive: bool, dt: f32) -> bool {
        let mut captured_now = false;
        let player_center = [player_feet[0], player_feet[1], player_feet[2] + PLAYER_HEIGHT * 0.5];
        for pt in &mut self.dom_points {
            let mut toucher_team = None;
            if player_alive {
                let d2 = (player_center[0] - pt.origin[0]).powi(2)
                    + (player_center[1] - pt.origin[1]).powi(2)
                    + (player_center[2] - pt.origin[2]).powi(2);
                if d2 <= 48.0 * 48.0 {
                    toucher_team = Some(1u8);
                }
            }
            if toucher_team.is_none() {
                for bot in &self.bots {
                    if bot.health <= 0 { continue; }
                    let bc = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_HEIGHT * 0.5];
                    let d2 = (bc[0] - pt.origin[0]).powi(2)
                        + (bc[1] - pt.origin[1]).powi(2)
                        + (bc[2] - pt.origin[2]).powi(2);
                    if d2 <= 48.0 * 48.0 {
                        let t = if bot.roster.option(b"t") == Some(b"2") { 2 } else { 1 };
                        toucher_team = Some(t);
                        break;
                    }
                }
            }
            if let Some(team) = toucher_team && pt.owner_team != team {
                pt.owner_team = team;
                pt.score_timer = 0.0;
                captured_now = true;
            }
        }
        // `TeamControlPointThink` (`0x10007910`): per-team score interval is
        // `(2.0 * total_points) / owned_points`, not 2.0s per owned point.
        let total = self.dom_points.len();
        if total > 0 {
            let mut owned = [0usize; 2];
            for pt in &self.dom_points {
                if pt.owner_team == 1 {
                    owned[0] += 1;
                } else if pt.owner_team == 2 {
                    owned[1] += 1;
                }
            }
            for team_idx in 0..2 {
                if owned[team_idx] == 0 {
                    self.dom_score_timers[team_idx] = 0.0;
                } else {
                    let interval = (total as f32 * 2.0) / owned[team_idx] as f32;
                    if self.dom_score_timers[team_idx] <= 0.0 {
                        self.dom_score_timers[team_idx] = interval;
                    } else {
                        self.dom_score_timers[team_idx] -= dt;
                        while self.dom_score_timers[team_idx] <= 0.0 {
                            self.dom_scores[team_idx] += 1;
                            self.dom_score_timers[team_idx] += interval;
                        }
                    }
                }
            }
        }
        captured_now
    }

    /// Raycast against living bots for `ClientDrawTargetPlayerNames` (`0x10022140`).
    pub fn aimed_bot_index(&self, cam_pos: [f32; 3], cam_forward: [f32; 3]) -> Option<(usize, &[u8], u8, i32)> {
        let max_dist = self.trace_ray(cam_pos, cam_forward, 8192.0)
            .map(|hit| ((hit[0] - cam_pos[0]).powi(2) + (hit[1] - cam_pos[1]).powi(2) + (hit[2] - cam_pos[2]).powi(2)).sqrt())
            .unwrap_or(8192.0);
        let mut best: Option<(f32, usize, &[u8], u8, i32)> = None;
        for (idx, bot) in self.bots.iter().enumerate() {
            if bot.health <= 0 { continue; }
            let bmin = [bot.feet[0] - 16.0, bot.feet[1] - 16.0, bot.feet[2]];
            let bmax = [bot.feet[0] + 16.0, bot.feet[1] + 16.0, bot.feet[2] + PLAYER_HEIGHT];
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                let d = cam_forward[axis];
                if d.abs() < 1e-6 {
                    if cam_pos[axis] < bmin[axis] || cam_pos[axis] > bmax[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / d;
                    let mut t1 = (bmin[axis] - cam_pos[axis]) * inv;
                    let mut t2 = (bmax[axis] - cam_pos[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax { hit = false; break; }
                }
            }
            if hit && tmin > 0.0 && best.is_none_or(|(bt, _, _, _, _)| tmin < bt) {
                let team = if bot.roster.option(b"t") == Some(b"2") { 2 } else { 1 };
                best = Some((tmin, idx, bot.roster.logic.as_slice(), team, bot.health));
            }
        }
        best.map(|(_, idx, name, team, health)| (idx, name, team, health))
    }
}

/// Routes a Domination bot along `bot_patrol_graph` toward `target_point`,
/// returning the first-hop waypoint origin (or `target_point` when already at
/// the destination node or when no path exists).
pub(crate) fn domination_next_waypoint_goal(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
) -> [f32; 3] {
    if graph.is_empty() {
        return target_point;
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_idx = graph
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| dist_sq(a.origin, start).total_cmp(&dist_sq(b.origin, start)))
        .map(|(i, _)| i)
        .unwrap();
    let goal_idx = graph
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            dist_sq(a.origin, target_point).total_cmp(&dist_sq(b.origin, target_point))
        })
        .map(|(i, _)| i)
        .unwrap();
    if start_idx == goal_idx {
        return target_point;
    }
    let mut visited = vec![false; graph.len()];
    let mut first_hop = vec![None; graph.len()];
    let mut queue = std::collections::VecDeque::new();
    visited[start_idx] = true;
    for &next in &graph[start_idx].neighbors {
        if next < graph.len() && !visited[next] {
            visited[next] = true;
            first_hop[next] = Some(next);
            queue.push_back(next);
        }
    }
    while let Some(node) = queue.pop_front() {
        if node == goal_idx {
            if let Some(hop) = first_hop[node] {
                return graph[hop].origin;
            }
            break;
        }
        let hop = first_hop[node];
        for &next in &graph[node].neighbors {
            if next < graph.len() && !visited[next] {
                visited[next] = true;
                first_hop[next] = hop;
                queue.push_back(next);
            }
        }
    }
    target_point
}

pub(crate) fn apply_sonic_cloud_impulse_to_bots(
    bots: &mut [BotActor],
    origin: [f32; 3],
    radius: f32,
    rules: &WeaponRulesOverrides,
    dt: f32,
) {
    if !radius.is_finite() || radius <= 0.0 || dt <= 0.0 {
        return;
    }
    let r2 = radius * radius;
    let wavelength = rules.sonic_quake_wavelength.max(1.0);
    for bot in bots {
        if bot.health <= 0 {
            continue;
        }
        let dx = origin[0] - bot.feet[0];
        let dy = origin[1] - bot.feet[1];
        let dz = origin[2] - (bot.feet[2] + PLAYER_HEIGHT * 0.5);
        let dist_sq = dx * dx + dy * dy + dz * dz;
        if dist_sq < r2 {
            let dist = dist_sq.sqrt();
            let impulse_z = ((r2 - dist_sq) * rules.sonic_max_wind_speed / r2)
                .min(rules.sonic_max_quake_amplitude);
            let horiz_wave = rules.sonic_quake_h_wave_amplitude
                * impulse_z
                * (dist * std::f32::consts::TAU / wavelength).sin();
            let h_dist = dx.hypot(dy);
            let (hx, hy) = if h_dist > 1e-4 { (dx / h_dist, dy / h_dist) } else { (0.0, 0.0) };
            bot.velocity[0] += hx * horiz_wave * dt;
            bot.velocity[1] += hy * horiz_wave * dt;
            bot.velocity[2] += impulse_z * dt;
            if impulse_z * dt > 50.0 {
                bot.on_ground = false;
            }
        }
    }
}

impl LoadedMap {

    /// Apply the same approximate trigger rules used by the local player.
    pub(super) fn step_bot_triggers(&self, bot: &mut BotActor, dt: f32) {
        bot.teleport_cooldown = (bot.teleport_cooldown - dt).max(0.0);
        bot.jumppad_cooldown = (bot.jumppad_cooldown - dt).max(0.0);
        bot.hurt_cooldown = (bot.hurt_cooldown - dt).max(0.0);
        if bot.teleport_cooldown <= 0.0 {
            if let Some(tp) = self.check_teleport(bot.feet) {
                bot.feet = tp.dest_origin;
                bot.yaw = tp.dest_yaw;
                bot.on_ground = false;
                bot.velocity = if let Some(max_speed) = tp.max_speed.filter(|&s| s > 0.0) {
                    let speed = bot.velocity.iter().map(|v| v * v).sum::<f32>().sqrt().min(max_speed);
                    let yaw = tp.dest_yaw.to_radians();
                    [yaw.cos() * speed, yaw.sin() * speed, 0.0]
                } else { [0.0; 3] };
                bot.teleport_cooldown = 0.25;
                bot.patrol_target = None;
                bot.patrol_previous = None;
            }
        }
        if let Some(jp) = self.check_jumppad(bot.feet) {
            if jp.continuous_push {
                let blend = (dt * 6.0).min(1.0);
                for i in 0..3 {
                    bot.velocity[i] += (jp.velocity[i] - bot.velocity[i]) * blend;
                }
                bot.on_ground = false;
            } else if bot.jumppad_cooldown <= 0.0 {
                bot.velocity = jp.velocity;
                bot.on_ground = false;
                bot.jumppad_cooldown = 0.15;
            }
        }
        if bot.hurt_cooldown <= 0.0 {
            if let Some((damage, interval)) = self.check_hurt(bot.feet) {
                let previous = bot.health;
                if damage < 0 {
                    // ApplyEntityDamageAndKnockback (0x101131e0): negative dmg heals up to 2 * max_health.
                    bot.health = (bot.health - damage).min(200);
                } else {
                    bot.health = (bot.health - damage).max(0);
                    bot.queue_damage_voice(previous);
                }
                bot.hurt_cooldown = interval;
                if bot.health == 0 {
                    bot.respawn_timer = BOT_RESPAWN_DELAY;
                    bot.deaths = bot.deaths.saturating_add(1);
                    bot.frags = bot.frags.saturating_sub(1);
                }
            }
        }
    }

    /// Basic fallback behavior, not an interpreter for the loaded AI records.
    /// Team mode currently assumes the local player belongs to team 1.
    pub fn step_bots(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>) -> BotStepResult {
        self.step_bots_with_rules(player_feet, team_game, impossible, dt, ctf, &WeaponRulesOverrides::default())
    }

    pub fn step_bots_with_rules(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>, rules: &WeaponRulesOverrides) -> BotStepResult {
        self.step_bots_with_rules_and_projectiles(player_feet, team_game, impossible, dt, ctf, rules, &[])
    }

    /// Check `CheckBotEvasionStrafePosClear` (`0x100bda90`):
    /// step up 18 units, verify 32-unit midpoint and 64-unit endpoint horizontal clearance,
    /// and require solid floor within 80 units below so bots do not strafe off ledges.
    pub(super) fn bot_strafe_clear(&self, feet: [f32; 3], dir_xy: [f32; 2]) -> bool {
        let len = dir_xy[0].hypot(dir_xy[1]);
        if len < 1e-4 {
            return false;
        }
        let dx = dir_xy[0] / len;
        let dy = dir_xy[1] / len;
        let raised = [feet[0], feet[1], feet[2] + 18.0];
        let mid = [raised[0] + dx * 32.0, raised[1] + dy * 32.0, raised[2]];
        let probe = [raised[0] + dx * 64.0, raised[1] + dy * 64.0, raised[2]];
        if self.box_solid(mid, PLAYER_RADIUS, PLAYER_HEIGHT)
            || self.box_solid(probe, PLAYER_RADIUS, PLAYER_HEIGHT)
            || self.trace_ray(raised, [dx, dy, 0.0], 64.0).is_some()
        {
            return false;
        }
        let floor_probe = [probe[0], probe[1], probe[2] - 80.0];
        self.trace_ray(probe, [0.0, 0.0, -1.0], 80.0).is_some() || self.box_solid(floor_probe, PLAYER_RADIUS, 4.0)
    }

    pub fn step_bots_with_rules_and_projectiles(
        &mut self,
        player_feet: [f32; 3],
        team_game: bool,
        impossible: bool,
        dt: f32,
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        rules: &WeaponRulesOverrides,
        active_projectiles: &[Projectile],
    ) -> BotStepResult {
        if !dt.is_finite() || dt <= 0.0 { return BotStepResult::default(); }
        let mut bots = std::mem::take(&mut self.bots);
        let team_of = |bot: &BotActor| bot.roster.option(b"t").map(|v| v.to_vec());
        let mut snapshot: Vec<_> = bots.iter().map(|b| (b.feet, b.health > 0, team_of(b))).collect();
        let mut bot_damage = Vec::new();
        let mut player_damage = Vec::new();
        let mut shots = Vec::new();
        let mut shot_yaws = Vec::new();
        let mut spawns = Vec::new();
        let mut projectiles = Vec::new();
        let mut surface_sounds = Vec::new();
        let mut dropped_weapons = Vec::new();
        let mut death_splatters = Vec::new();
        let mut bot_kills = Vec::new();
        let mut bot_env_deaths = Vec::new();
        for (index, bot) in bots.iter_mut().enumerate() {
            bot.pain_voice_cooldown = (bot.pain_voice_cooldown - dt).max(0.0);
            if bot.drop_weapon_pending {
                bot.drop_weapon_pending = false;
                dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
            }
            if bot.health <= 0 {
                // Fallback until objective/event execution is ported: treat the
                // S_Respawn attack request as held while dead. Button encoding
                // and the server deadline check are based on the original.
                crate::engine::bot_logic::update_command_button(&mut bot.respawn_button_state, true);
                let command = crate::engine::bot_logic::consume_attack_command(&mut bot.respawn_button_state);
                bot.respawn_timer -= dt;
                if bot.respawn_timer < 0.0 && command & 1 != 0 {
                    let mut occupied = vec![player_feet];
                    occupied.extend(snapshot.iter().filter(|(_, alive, _)| *alive).map(|(feet, _, _)| *feet));
                    (bot.feet, bot.yaw) = self.choose_spawn(team_game, bot.roster.option(b"t"), &occupied);
                    for (other_idx, (ofeet, oalive, _)) in snapshot.iter().enumerate() {
                        if other_idx != index && *oalive
                            && (ofeet[0] - bot.feet[0]).abs() < PLAYER_RADIUS * 2.0
                            && (ofeet[1] - bot.feet[1]).abs() < PLAYER_RADIUS * 2.0
                            && ofeet[2] < bot.feet[2] + PLAYER_HEIGHT
                            && ofeet[2] + PLAYER_HEIGHT > bot.feet[2]
                        {
                            bot_damage.push((index, other_idx, 10_000));
                        }
                    }
                    spawns.push(bot.feet);
                    snapshot[index].0 = bot.feet;
                    snapshot[index].1 = true;
                    bot.health = 100;
                    bot.armor = 0;
                    bot.owned_weapons = [true, false, false, false, false, false, false, false, false];
                    bot.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
                    bot.velocity = [0.0; 3];
                    bot.on_ground = false;
                    bot.fire_cooldown = 1.0;
                    bot.fire_burst_elapsed = 0.0;
                    bot.fire_pause_remaining = 0.0;
                    bot.fire_animation_remaining = 0.0;
                    bot.active_weapon = 0;
                    bot.pain_animation_remaining = 0.0;
                    bot.pain_voice_cooldown = 0.0;
                    bot.stuck_time = 0.0;
                    bot.patrol_target = None;
                    bot.patrol_previous = None;
                    bot.strafe_timer = 0.0;
                    bot.teleport_cooldown = 0.0;
                    bot.jumppad_cooldown = 0.0;
                    bot.hurt_cooldown = 0.0;
                    bot.respawn_button_state = 0;
                    bot.hit_location_damage = [0; 4];
                    bot.hit_location_bleed = [0; 4];
                    bot.bleed_drop_timer = 0.0;
                    bot.bleed_accum = 0.0;
                    bot.boomer_timer = 0.0;
                    bot.protector_timer = 0.0;
                    bot.protector_regen_timer = 0.0;
                    bot.fatality_timer = 0.0;
                    bot.medipacks = 0;
                    bot.gibbed = false;
                    bot.water_level = 0;
                    bot.air_timer = 20.0;
                    bot.drown_tick_timer = 0.0;
                    bot.underwater_sound_timer = 0.0;
                    bot.step_sound_cooldown = 0.0;
                    bot.bob_cycle = 0.0;
                }
                continue;
            }
            bot.boomer_timer = (bot.boomer_timer - dt).max(0.0);
            bot.fatality_timer = (bot.fatality_timer - dt).max(0.0);
            if bot.protector_timer > 0.0 {
                bot.protector_timer = (bot.protector_timer - dt).max(0.0);
                bot.protector_regen_timer += dt;
                if bot.protector_regen_timer >= 1.0 {
                    bot.protector_regen_timer -= 1.0;
                    bot.health = (bot.health + 5).min(200);
                    bot.armor = (bot.armor + 5).min(200);
                }
            }
            if bot.medipacks > 0 && ((rules.tactical_mode && bot.hit_location_bleed.iter().any(|&b| b > 0)) || bot.health < 70) {
                bot.medipacks -= 1;
                apply_medipack_tactical_healing(
                    &mut bot.health,
                    100,
                    &mut bot.hit_location_damage,
                    &mut bot.hit_location_bleed,
                    rules,
                );
            }
            if rules.tactical_mode {
                let bleed_dmg = tactical_bleed_dps(&bot.hit_location_bleed, rules) * dt;
                if bleed_dmg > 0.0 {
                    bot.bleed_drop_timer = (bot.bleed_drop_timer + bleed_dmg).min(rules.tct_drop_of_blood);
                    if bot.on_ground && bot.bleed_drop_timer >= rules.tct_drop_of_blood {
                        let kind = if bot.is_robotic() { SurfaceMarkKind::Oil } else { SurfaceMarkKind::Blood };
                        self.project_surface_mark(
                            [bot.feet[0], bot.feet[1], bot.feet[2] + 4.0],
                            [0.0, 0.0, 1.0],
                            10.0,
                            kind,
                            [1.0; 4],
                        );
                        bot.bleed_drop_timer = 0.0;
                    }
                    bot.bleed_accum += bleed_dmg;
                    let whole = bot.bleed_accum.floor() as i32;
                    if whole > 0 {
                        bot.bleed_accum -= whole as f32;
                        bot.apply_combat_damage(whole);
                        if bot.health == 0 {
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                            death_splatters.push((bot.feet, bot.is_robotic()));
                            bot_env_deaths.push(index);
                            continue;
                        }
                    }
                }
            }
            bot.fire_cooldown = (bot.fire_cooldown - dt).max(0.0);
            bot.fire_pause_remaining = (bot.fire_pause_remaining - dt).max(0.0);
            bot.fire_animation_remaining = (bot.fire_animation_remaining - dt).max(0.0);
            bot.pain_animation_remaining = (bot.pain_animation_remaining - dt).max(0.0);
            let start = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_EYE_HEIGHT];
            let own_team = snapshot[index].2.as_deref();
            // None target means the player; Some(i) selects another bot.
            let mut candidates = Vec::new();
            if !team_game || own_team != Some(&b"1"[..]) {
                candidates.push((None, player_feet));
            }
            for (other, (feet, alive, team)) in snapshot.iter().enumerate() {
                if other == index || !alive { continue; }
                if team_game && own_team.is_some() && own_team == team.as_deref() { continue; }
                candidates.push((Some(other), *feet));
            }
            let selected = candidates.into_iter().filter_map(|(id, feet)| {
                let target = [feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT];
                let delta: [f32; 3] = std::array::from_fn(|i| target[i] - start[i]);
                let dist = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                if dist <= 1.0 || dist >= 1600.0
                    || self.trace_ray(start, delta.map(|v| v / dist), dist).is_some() { return None; }
                Some((id, delta, dist))
            }).min_by(|a, b| a.2.total_cmp(&b.2));
            let mut wish = [0.0; 2];
            // Dodge incoming enemy projectiles within 320 units (`CheckBotEvasionStrafePosClear`).
            let mut dodging_projectile = false;
            for proj in active_projectiles {
                if proj.owner_bot == Some(index) {
                    continue;
                }
                let to_bot = [
                    start[0] - proj.pos[0],
                    start[1] - proj.pos[1],
                    start[2] - proj.pos[2],
                ];
                let dist = (to_bot[0] * to_bot[0] + to_bot[1] * to_bot[1] + to_bot[2] * to_bot[2]).sqrt();
                let speed = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2]).sqrt();
                if dist > 1.0 && dist < 320.0 && speed > 10.0 {
                    let approach = (to_bot[0] * proj.vel[0] + to_bot[1] * proj.vel[1] + to_bot[2] * proj.vel[2]) / (dist * speed);
                    if approach > 0.55 {
                        let perp = [-proj.vel[1] / speed, proj.vel[0] / speed];
                        let side = if bot.strafe_side { 1.0 } else { -1.0 };
                        let cand = [perp[0] * side, perp[1] * side];
                        if self.bot_strafe_clear(bot.feet, cand) {
                            wish = cand;
                            dodging_projectile = true;
                        } else if self.bot_strafe_clear(bot.feet, [-cand[0], -cand[1]]) {
                            bot.strafe_side = !bot.strafe_side;
                            wish = [-cand[0], -cand[1]];
                            dodging_projectile = true;
                        }
                        break;
                    }
                }
            }
            if let Some((target_id, delta, target_dist)) = selected {
                let horizontal = delta[0].hypot(delta[1]);
                if horizontal > 1.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    // `UpdateBotMovementAndAimControls` (`0x100ce580`): clamp yaw turn rate (`32 deg` / 30Hz tick).
                    let max_turn = (32.0 * (dt * 30.0).max(0.5)).min(180.0);
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    if !dodging_projectile {
                        if horizontal > 240.0 {
                            wish = [delta[0] / horizontal, delta[1] / horizontal];
                        } else if horizontal < 512.0 {
                            // Combat evasion strafing (`AICallback_FightingEvas_Think`).
                            bot.strafe_timer += dt;
                            if bot.strafe_timer > 0.65 {
                                bot.strafe_timer = 0.0;
                                bot.strafe_side = !bot.strafe_side;
                            }
                            let side = if bot.strafe_side { 1.0 } else { -1.0 };
                            let strafe = [-(delta[1] / horizontal) * side, (delta[0] / horizontal) * side];
                            if self.bot_strafe_clear(bot.feet, strafe) {
                                wish = strafe;
                            } else {
                                bot.strafe_side = !bot.strafe_side;
                            }
                        }
                    }
                }
                let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                    .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                let mut weapon_idx = bot.select_combat_weapon_with_elevation(target_dist, delta[2]);
                if matches!(weapon_idx, 3 | 5) && target_dist > 1e-4 {
                    let aim_dir = delta.map(|v| v / target_dist);
                    let min_clear = if weapon_idx == 3 { rules.grenade_radius } else { rules.missile_radius };
                    if self.trace_ray(start, aim_dir, min_clear).is_some() {
                        weapon_idx = 0;
                    }
                }
                let aim_aligned = if horizontal > 1.0 {
                    let yaw_rad = bot.yaw.to_radians();
                    let dot = (yaw_rad.cos() * delta[0] + yaw_rad.sin() * delta[1]) / horizontal;
                    dot > bot_weapon_aim_dot_threshold(weapon_idx)
                } else {
                    true
                };
                if aim_aligned && bot.fire_cooldown <= 0.0 && bot.fire_pause_remaining <= 0.0 {
                    bot.active_weapon = weapon_idx;
                    let wdef = WEAPONS[weapon_idx];
                    let ammo_slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                    let ammo_cost = if weapon_idx == 8 { rules.sonic_shot_size } else { wdef.ammo_per_shot };
                    if ammo_cost > 0 {
                        bot.ammo[ammo_slot] = (bot.ammo[ammo_slot] - ammo_cost).max(0);
                    }
                    let base_damage = 6 + i32::from(skill) / 3;
                    let weapon_damage = if weapon_idx == 0 {
                        base_damage
                    } else {
                        (rules.damages[weapon_idx] / 3).max(base_damage)
                    };
                    let base_dmg = if impossible { weapon_damage * 3 / 2 } else { weapon_damage };
                    let damage = if bot.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
                    let shot_seed = (self.last_time.get().to_bits())
                        ^ ((index as u32).wrapping_mul(0x45d9_f3b))
                        ^ ((bot.ammo[ammo_slot] as u32).wrapping_mul(0x9e37_79b9))
                        ^ (shots.len() as u32);
                    let base_dir = if target_dist > 1e-4 {
                        delta.map(|v| v / target_dist)
                    } else {
                        [bot.yaw.to_radians().cos(), bot.yaw.to_radians().sin(), 0.0]
                    };
                    let spread_dir = bot_apply_og_aim_and_spread(base_dir, weapon_idx, skill, rules, shot_seed);
                    if wdef.is_projectile && target_dist > 1e-4 {
                        let now_sec = self.last_time.get();
                        projectiles.push(Projectile {
                            weapon_idx,
                            pos: start,
                            vel: [
                                spread_dir[0] * wdef.projectile_speed,
                                spread_dir[1] * wdef.projectile_speed,
                                spread_dir[2] * wdef.projectile_speed + if weapon_idx == 3 { 140.0 } else { 0.0 },
                            ],
                            gravity: wdef.projectile_gravity,
                            bounce: weapon_idx == 3,
                            color: wdef.color,
                            ttl: Projectile::initial_lifetime(weapon_idx),
                            in_water: false,
                            spawn_time: now_sec,
                            next_trail_time: now_sec + 0.05,
                            owner_bot: Some(index),
                        });
                    } else if let Some(target) = target_id {
                        let target_feet = snapshot[target].0;
                        if player_ray_distance(start, spread_dir, target_feet, target_dist + 48.0).is_some() {
                            bot_damage.push((index, target, damage));
                        }
                    } else if player_ray_distance(start, spread_dir, player_feet, target_dist + 48.0).is_some() {
                        player_damage.push((index, damage));
                    }
                    shots.push((start, weapon_idx));
                    shot_yaws.push(bot.yaw);
                    // OG `AICallback_*_Fire_Check*` (`0x100af630`–`0x100b6360`) + `CheckBotWeaponFireConditions` (`0x100af3b0`):
                    // bots obey both the weapon's own fire interval and the skill-scaled cooldown / burst-pause cycle.
                    bot.fire_cooldown = bot_weapon_fire_cooldown(
                        weapon_idx,
                        skill,
                        wdef.fire_interval,
                        rules.rifle_delay,
                        &mut bot.fire_burst_elapsed,
                        &mut bot.fire_pause_remaining,
                    );
                    bot.fire_animation_remaining = 0.132;
                }
            } else {
                bot.fire_burst_elapsed = 0.0;
            }
            if selected.is_none() {
                if let Some(goal) = ctf.and_then(|ctf| {
                let team = match own_team { Some(b"1") => crate::engine::ctf::Team::Blue, Some(b"2") => crate::engine::ctf::Team::Red, _ => return None };
                Some(ctf.goal(crate::engine::ctf::Actor { id: index + 1, team, position: bot.feet, alive: true, deaths: bot.deaths }))
            }) {
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 20.0 {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            } else if team_game && !self.dom_points.is_empty() && let Some(target_point) = {
                // `AICallback_DOM_FREE_WALKER_Think` (`0x100995b0`) / `AICallback_DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`):
                // prefer unowned/enemy points, give neutral points a bonus, and spread bots across points.
                let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
                };
                self.dom_points.iter()
                    .filter(|pt| pt.owner_team != bot_team)
                    .min_by(|a, b| {
                        let score = |pt: &DominationPoint| {
                            let my_dist = dist_sq(pt.origin, bot.feet).sqrt();
                            let neutral_bonus = if pt.owner_team == 0 { 300.0 } else { 0.0 };
                            let crowded = snapshot.iter().enumerate().filter(|(other_i, (other_feet, other_alive, other_team))| {
                                *other_i != index
                                    && *other_alive
                                    && other_team.as_deref() == own_team
                                    && dist_sq(pt.origin, *other_feet) < dist_sq(pt.origin, bot.feet)
                            }).count() as f32 * 250.0;
                            my_dist - neutral_bonus + crowded
                        };
                        score(a).total_cmp(&score(b))
                    })
                    .map(|pt| pt.origin)
            } {
                let goal = if !self.bot_patrol_graph.is_empty() {
                    domination_next_waypoint_goal(&self.bot_patrol_graph, bot.feet, target_point)
                } else {
                    target_point
                };
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 20.0 {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            } else if !self.bot_patrol_graph.is_empty() {
                let graph = &self.bot_patrol_graph;
                let target = *bot.patrol_target.get_or_insert_with(|| {
                    graph.iter().enumerate().min_by(|(_, a), (_, b)| {
                        let distance = |p: [f32; 3]| (0..3).map(|i| (p[i] - bot.feet[i]).powi(2)).sum::<f32>();
                        distance(a.origin).total_cmp(&distance(b.origin))
                    }).unwrap().0
                });
                let goal = graph[target].origin;
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance < 32.0 && (goal[2] - bot.feet[2]).abs() < 80.0 {
                    let options: Vec<_> = graph[target].neighbors.iter().copied()
                        .filter(|&n| Some(n) != bot.patrol_previous).collect();
                    let options = if options.is_empty() { &graph[target].neighbors } else { &options };
                    if !options.is_empty() {
                        bot.patrol_previous = Some(target);
                        bot.patrol_target = Some(options[bot.patrol_turn % options.len()]);
                        bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    }
                } else if distance > 1.0 {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                    // Bot rocket jump (`CheckBotCanRocketJump` `0x100e1a30` + `StepBotNavigationPath` case 9).
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    if goal[2] - bot.feet[2] > 48.0
                        && distance < 256.0
                        && bot.fire_cooldown <= 0.0
                        && bot.can_rocket_jump(skill, rules)
                    {
                        bot.active_weapon = 5;
                        bot.ammo[5] = (bot.ammo[5] - 1).max(0);
                        bot.velocity[2] = 270.0;
                        bot.on_ground = false;
                        let now_sec = self.last_time.get();
                        let wdef = WEAPONS[5];
                        projectiles.push(Projectile {
                            weapon_idx: 5,
                            pos: [bot.feet[0], bot.feet[1], bot.feet[2] + 16.0],
                            vel: [0.0, 0.0, -wdef.projectile_speed],
                            gravity: wdef.projectile_gravity,
                            bounce: false,
                            color: wdef.color,
                            ttl: Projectile::initial_lifetime(5),
                            in_water: false,
                            spawn_time: now_sec,
                            next_trail_time: now_sec + 0.05,
                            owner_bot: Some(index),
                        });
                        shots.push((start, 5));
                        shot_yaws.push(bot.yaw);
                        bot.fire_cooldown = wdef.fire_interval.max(0.35);
                        bot.fire_animation_remaining = 0.132;
                    }
                }
            } else if !self.bot_spawns.is_empty() {
                // Fallback patrol, not the original navigation graph.
                bot.patrol_index %= self.bot_spawns.len();
                let goal = self.bot_spawns[bot.patrol_index].0;
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance < 48.0 {
                    bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                } else {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            }
            }
            let previous = bot.feet;
            let was_on_ground = bot.on_ground;
            let pre_step_vel = bot.velocity;
            let pre_step_water = bot.water_level;
            let mut solid_actors = vec![player_feet];
            solid_actors.extend(snapshot.iter().enumerate()
                .filter(|(other, (_, alive, _))| *other != index && *alive)
                .map(|(_, (feet, _, _))| *feet));
            self.step_player_with_actors(&mut bot.feet, &mut bot.velocity, &mut bot.on_ground,
                wish, false, false, 0.0, dt, &solid_actors);
            if !was_on_ground && bot.on_ground {
                let (ground_normal, ground_flags, ground_mat) = self.ground_surface_info(bot.feet);
                // ComputePlayerCrashLandDamage (0x10121b00) -> ServerProcessRecentPlayerEvents (0x1004d5e0):
                // AI bots (CEntity::nEntity_type == 0x29) take 0.5x fall damage, bypassing armor.
                if let Some(fall_speed) = compute_fall_impact_speed(
                    previous[2],
                    bot.feet[2],
                    pre_step_vel,
                    self.gravity,
                    bot.crouching,
                    pre_step_water,
                    ground_normal,
                    ground_flags,
                ) {
                    if let Some(mat) = ground_mat {
                        surface_sounds.push((mat.jump_sound(), bot.feet));
                    }
                    let fall_dmg = calculate_fall_damage_from_speed(fall_speed, rules.tactical_mode);
                    if fall_dmg > 1.0 {
                        let bot_dmg = fall_dmg * 0.5;
                        let take = if rules.tactical_mode {
                            if !bot.is_robotic() {
                                let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                                bot.hit_location_damage[2] =
                                    (f32::from(bot.hit_location_damage[2]) + bot_dmg).min(max_dmg) as i16;
                            }
                            bot_dmg * 0.5
                        } else {
                            bot_dmg
                        };
                        let apply_dmg = take.round() as i32;
                        if apply_dmg > 0 {
                            bot.apply_raw_health_damage(apply_dmg);
                            if bot.health == 0 {
                                bot.respawn_timer = BOT_RESPAWN_DELAY;
                                bot.deaths = bot.deaths.saturating_add(1);
                                bot.frags = bot.frags.saturating_sub(1);
                                death_splatters.push((bot.feet, bot.is_robotic()));
                                bot_env_deaths.push(index);
                            }
                        }
                    }
                }
            }
            if bot.health > 0 {
                self.step_bot_triggers(bot, dt);
            }
            let new_wl = self.player_water_level(bot.feet);
            let old_wl = bot.water_level;
            if (old_wl == 0 && new_wl > 0) || (old_wl < 3 && new_wl == 3) {
                surface_sounds.push(("player/water_in.wav", bot.feet));
            } else if (old_wl > 0 && new_wl == 0) || (old_wl == 3 && new_wl < 3) {
                surface_sounds.push(("player/water_out.wav", bot.feet));
            }
            bot.water_level = new_wl;
            if self.player_eyes_in_water(bot.feet) {
                bot.underwater_sound_timer -= dt;
                if bot.underwater_sound_timer <= 0.0 {
                    surface_sounds.push(("player/player_underwater.wav", bot.feet));
                    bot.underwater_sound_timer = 12.0;
                }
                bot.air_timer -= dt;
                if bot.air_timer <= 0.0 {
                    bot.drown_tick_timer -= dt;
                    if bot.drown_tick_timer <= 0.0 {
                        bot.drown_tick_timer = 1.0;
                        bot.apply_raw_health_damage(2);
                        if bot.health == 0 {
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                            death_splatters.push((bot.feet, bot.is_robotic()));
                            bot_env_deaths.push(index);
                        }
                    }
                }
            } else {
                bot.air_timer = 20.0;
                bot.drown_tick_timer = 0.0;
                bot.underwater_sound_timer = 0.0;
            }
            bot.step_sound_cooldown = (bot.step_sound_cooldown - dt).max(0.0);
            if self.player_on_ladder(bot.feet) {
                if bot.step_sound_cooldown <= 0.0 && (wish != [0.0, 0.0] || bot.velocity[2].abs() > 40.0) {
                    surface_sounds.push(("Player/StepLadder.wav", bot.feet));
                    bot.step_sound_cooldown = 0.35;
                }
            } else if bot.on_ground {
                let speed = (bot.velocity[0] * bot.velocity[0] + bot.velocity[1] * bot.velocity[1] + bot.velocity[2] * bot.velocity[2]).sqrt();
                if speed < 5.0 {
                    bot.bob_cycle = 0.0;
                } else {
                    let prev_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    bot.bob_cycle = (bot.bob_cycle + speed * dt * 0.0055).fract();
                    let new_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    if prev_half != new_half && speed >= 120.0 {
                        if new_wl >= 1 {
                            surface_sounds.push(("player/stepwade.wav", bot.feet));
                        } else {
                            let mat = if bot.is_robotic() { Some(SurfaceMaterial::Metal) } else { self.ground_surface_material(bot.feet) };
                            if let Some(mat) = mat {
                                let sounds = mat.footstep_sounds();
                                surface_sounds.push((sounds[(new_half as usize) & 1], bot.feet));
                            }
                        }
                    }
                }
            } else {
                bot.bob_cycle = 0.0;
            }
            snapshot[index].0 = bot.feet;
            snapshot[index].1 = bot.health > 0;
            let moved = (bot.feet[0] - previous[0]).hypot(bot.feet[1] - previous[1]);
            if wish != [0.0, 0.0] && moved < dt * 5.0 {
                bot.stuck_time += dt;
                if bot.stuck_time >= 1.0 {
                    if !self.bot_spawns.is_empty() {
                        bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                    }
                    bot.patrol_target = None;
                    bot.patrol_previous = None;
                    bot.stuck_time = 0.0;
                }
            } else { bot.stuck_time = 0.0; }
        }
        for (attacker, target, damage) in bot_damage {
            let mut died = false;
            {
                let bot = &mut bots[target];
                if bot.health > 0 && damage > 0 {
                    bot.apply_combat_damage(damage);
                    if bot.health == 0 {
                        bot.respawn_timer = BOT_RESPAWN_DELAY;
                        bot.deaths = bot.deaths.saturating_add(1);
                        if bot.drop_weapon_pending {
                            bot.drop_weapon_pending = false;
                            dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
                        }
                        death_splatters.push((bot.feet, bot.is_robotic()));
                        died = true;
                    }
                }
            }
            if died {
                bots[attacker].frags = bots[attacker].frags.saturating_add(1);
                bot_kills.push((attacker, target, bots[attacker].active_weapon));
            }
        }
        self.bots = bots;
        for (feet, robotic) in death_splatters {
            self.splatter_blood_nearby([feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5], [0.0, 0.0, -1.0], robotic);
        }
        for (feet, weapon_idx, ammo) in dropped_weapons {
            self.drop_weapon_at(feet, weapon_idx, ammo);
        }
        BotStepResult { player_damage, shots, shot_yaws, spawns, projectiles, surface_sounds, bot_kills, bot_env_deaths }
    }

    pub fn point_contents(&self, point: [f32; 3]) -> u32 {
        let contents_at = |p, node| self.collision.find_point_leaf(p, node).ok()
            .and_then(|leaf| self.collision.point_contents_in_leaf(leaf, p).ok()).unwrap_or(0);
        let mut contents = contents_at(point, self.first_node);
        for lift in &self.lifts {
            let local = std::array::from_fn(|i| point[i] - lift.direction[i] * lift.offset);
            if (0..3).all(|i| local[i] >= lift.bounds_min[i] && local[i] <= lift.bounds_max[i]) {
                contents |= contents_at(local, lift.first_node);
            }
        }
        for rot in &self.rotators {
            let local = rot.local_point(point, self.rotator_time);
            if (0..3).all(|i| local[i] >= rot.bounds_min[i] && local[i] <= rot.bounds_max[i]) {
                contents |= contents_at(local, rot.first_node);
            }
        }
        contents
    }

    pub fn point_in_liquid(&self, point: [f32; 3]) -> bool {
        (self.point_contents(point) & CONTENTS_LIQUID_MASK) != 0
    }

    /// Liquid immersion level matching `EntityUpdateWaterContentsAndTransitionSound` (`0x1004b6b0`):
    /// `0` = dry, `1` = feet, `2` = waist, `3` = eyes submerged.
    pub fn player_water_level(&self, feet: [f32; 3]) -> u8 {
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + 1.0]) {
            return 0;
        }
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5]) {
            return 1;
        }
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT]) {
            return 2;
        }
        3
    }

    pub fn player_eyes_in_water(&self, feet: [f32; 3]) -> bool {
        (self.point_contents([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT]) & CONTENTS_WATER) != 0
    }

    pub fn player_on_ladder(&self, feet: [f32; 3]) -> bool {
        (self.box_contents(feet, PLAYER_RADIUS + 4.0, PLAYER_HEIGHT) & CONTENTS_LADDER) != 0
    }

    pub fn take_last_break_sound(&mut self) -> Option<String> {
        self.last_break_sound.take()
    }

    pub fn take_powerup_respawned(&mut self) -> bool {
        std::mem::take(&mut self.powerup_respawned)
    }

    pub fn take_due_thunder(&self, time: f32) -> Option<f32> {
        let lightning = self.sky.as_ref()?.lightning.as_ref()?;
        let mut rt = lightning.borrow_mut();
        let idx = rt.pending_thunder.iter().position(|&(t, _)| t <= time)?;
        Some(rt.pending_thunder.remove(idx).1)
    }

    /// Step `target_speaker` (`CSSoundEmitter`) entities matching `SoundEmitterInitOnSpawn`
    /// (`0x1014b500`), `SoundEmitterThink` (`0x1014b6b0`), and `SoundEmitterSelectWeightedSound` (`0x1014b720`).
    pub fn step_target_speakers(&mut self, listener: [f32; 3], dt: f32) -> (Vec<(String, f32, Option<[f32; 3]>)>, Vec<(String, f32, Option<[f32; 3]>)>) {
        let (one_shots, mut active_loops) = step_target_speaker_list(&mut self.target_speakers, listener, dt);
        for (noise, gain, pos_opt) in &mut active_loops {
            let Some(pos) = *pos_opt else { continue; };
            let is_pvs_gated = self.target_speakers.iter().any(|s| {
                s.pvs_gated && s.origin == pos && s.noises.first().is_some_and(|n| n.eq_ignore_ascii_case(noise))
            });
            if !is_pvs_gated {
                continue;
            }
            if !self.clusters_visible(listener, pos) {
                *gain = 0.0;
                continue;
            }
            let d = [pos[0] - listener[0], pos[1] - listener[1], pos[2] - listener[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist > 128.0 {
                let dir = [d[0] / dist, d[1] / dist, d[2] / dist];
                if self.trace_ray(listener, dir, dist - 8.0).is_some() {
                    *gain = if dist > 384.0 { 0.0 } else { *gain * 0.25 };
                }
            }
        }
        active_loops.retain(|(_, g, _)| *g > 0.01);
        (one_shots, active_loops)
    }

    /// True BSP cluster + area portal visibility check (`SVisibility` PVS bitset + `WorldAreAreasConnected`).
    pub fn clusters_visible(&self, from_pos: [f32; 3], to_pos: [f32; 3]) -> bool {
        self.clusters_visible_with_portals(from_pos, to_pos, true)
    }

    pub fn clusters_visible_with_portals(&self, from_pos: [f32; 3], to_pos: [f32; 3], use_portals: bool) -> bool {
        let Some(vis) = &self.visibility else { return true; };
        let Ok(leaf1) = self.collision.find_point_leaf(from_pos, self.first_node) else { return true; };
        let Ok(leaf2) = self.collision.find_point_leaf(to_pos, self.first_node) else { return true; };
        let (Some(l1), Some(l2)) = (self.collision.leaves.get(leaf1), self.collision.leaves.get(leaf2)) else {
            return true;
        };
        vis.is_visible(l1.cluster, l2.cluster) && (!use_portals || self.area_portals.areas_connected(l1.area, l2.area))
    }

    /// Resolve `(cluster, area)` once for a PVS origin point; `None` means no visibility culling.
    pub(super) fn pvs_source_leaf(&self, from_pos: [f32; 3]) -> Option<(i32, i32)> {
        self.visibility.as_ref()?;
        let leaf = self.collision.find_point_leaf(from_pos, self.first_node).ok()?;
        let l = self.collision.leaves.get(leaf)?;
        if l.cluster < 0 {
            return None;
        }
        Some((l.cluster, l.area))
    }

    /// Fast PVS + area-portal check against a pre-resolved `(cluster, area)` source leaf.
    pub(super) fn point_visible_from_leaf(&self, src: Option<(i32, i32)>, to_pos: [f32; 3], use_portals: bool) -> bool {
        let (Some((src_cluster, src_area)), Some(vis)) = (src, self.visibility.as_ref()) else {
            return true;
        };
        let Ok(leaf) = self.collision.find_point_leaf(to_pos, self.first_node) else {
            return true;
        };
        let Some(l) = self.collision.leaves.get(leaf) else {
            return true;
        };
        vis.is_visible(src_cluster, l.cluster) && (!use_portals || self.area_portals.areas_connected(src_area, l.area))
    }

    /// Check whether a world-space surface (center + sampled vertices nudged along `normal`)
    /// has any sample in a PVS-visible cluster/area. Solid samples (`cluster < 0`) are ignored
    /// if at least one air sample exists; if no air sample exists, conservatively returns `true`.
    pub(super) fn surface_pvs_visible_from_leaf(
        &self,
        src: Option<(i32, i32)>,
        surf: &LoadedSurface,
        world_normal: [f32; 3],
        rotator: Option<&RotatingBrush>,
        lift_translation: [f32; 3],
        time_sec: f32,
        use_portals: bool,
    ) -> bool {
        let (Some((src_cluster, src_area)), Some(vis)) = (src, self.visibility.as_ref()) else {
            return true;
        };
        let nudge = [world_normal[0] * 2.0, world_normal[1] * 2.0, world_normal[2] * 2.0];
        let mut saw_air_sample = false;
        let check = |mut p: [f32; 3], saw_air: &mut bool| -> bool {
            if let Some(rot) = rotator {
                p = rot.transform_point(p, time_sec);
            }
            p[0] += lift_translation[0] + nudge[0];
            p[1] += lift_translation[1] + nudge[1];
            p[2] += lift_translation[2] + nudge[2];
            let Ok(leaf) = self.collision.find_point_leaf(p, self.first_node) else {
                return true;
            };
            let Some(l) = self.collision.leaves.get(leaf) else {
                return true;
            };
            if l.cluster < 0 {
                return false;
            }
            *saw_air = true;
            vis.is_visible(src_cluster, l.cluster) && (!use_portals || self.area_portals.areas_connected(src_area, l.area))
        };
        if check(surf.center, &mut saw_air_sample) {
            return true;
        }
        let vcount = surf.vertices.len();
        if vcount > 0 {
            let step = (vcount / 8).max(1);
            let mut i = 0;
            while i < vcount {
                if check(surf.vertices[i].position, &mut saw_air_sample) {
                    return true;
                }
                i += step;
            }
        }
        !saw_air_sample
    }

    pub fn trigger_sonic_preshot(&self, time_sec: f32) {
        self.sonic_preshot_start.set(Some(time_sec));
    }

    /// Toggle `client_effect` / `map_effect` instances matching `targetname` (`TriggerTargetEntitiesUse` `0x10112500`).
    pub fn trigger_targets(&mut self, target: &str) {
        self.trigger_targets_depth(target, 0);
    }

    pub(super) fn trigger_targets_depth(&mut self, target: &str, depth: u8) {
        if depth >= 8 {
            return;
        }
        let key = target.to_ascii_lowercase();
        for pb in &mut self.poly_blends {
            if pb.targetname.as_deref() == Some(key.as_str()) {
                pb.enabled = !pb.enabled;
            }
        }
        for flare in &mut self.map_effect_flares {
            if flare.targetname.as_deref() == Some(key.as_str()) {
                flare.enabled = !flare.enabled;
            }
        }
        for spray in self.particle_sprays.borrow_mut().iter_mut() {
            if spray.targetname.as_deref() == Some(key.as_str()) {
                spray.enabled = !spray.enabled;
            }
        }
        let mut toggled_light = false;
        for style in &mut self.light_styles {
            if style.targetname.as_deref() == Some(key.as_str()) {
                style.on = !style.on;
                toggled_light = true;
            }
        }
        for hurt in &mut self.hurts {
            if hurt.targetname.as_deref() == Some(key.as_str()) {
                hurt.active = !hurt.active;
                if !hurt.toggleable {
                    hurt.targetname = None;
                }
            }
        }
        for lift in &mut self.lifts {
            if lift.targetname.as_deref() == Some(key.as_str()) {
                match lift.phase {
                    LiftPhase::Bottom | LiftPhase::Down => {
                        let was_bottom = lift.phase == LiftPhase::Bottom;
                        lift.phase = LiftPhase::Up;
                        if was_bottom && let Some(path) = &lift.sounds.sound_start {
                            let center = std::array::from_fn(|i| {
                                (lift.bounds_min[i] + lift.bounds_max[i]) * 0.5 + lift.direction[i] * lift.offset
                            });
                            self.rotator_one_shots.push((path.clone(), center));
                        }
                    }
                    LiftPhase::Waiting(_) => lift.phase = LiftPhase::Waiting(3.0),
                    LiftPhase::Up => {}
                }
            }
        }
        for rot in &mut self.rotators {
            if rot.targetname.as_deref() != Some(key.as_str()) {
                continue;
            }
            if rot.door_target_angle.is_some() {
                // DoorOnUse (0x10070260) -> StartDoorMotionTowardSecondEndpoint (0x10070500).
                match rot.door_phase {
                    LiftPhase::Bottom | LiftPhase::Down => {
                        let was_bottom = rot.door_phase == LiftPhase::Bottom;
                        rot.door_phase = LiftPhase::Up;
                        rot.active = true;
                        if was_bottom && let Some(path) = &rot.sounds.sound_start {
                            self.rotator_one_shots.push((path.clone(), rot.origin));
                        }
                    }
                    LiftPhase::Waiting(_) if rot.door_wait >= 0.0 => {
                        rot.door_phase = LiftPhase::Waiting(rot.door_wait);
                    }
                    _ => {}
                }
            }
        }
        if toggled_light {
            self.lightmaps_dirty.set(true);
        }
        let mut relay_targets = Vec::new();
        for relay in &self.trigger_relays {
            if relay.targetname == key {
                if relay.delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target: relay.target.clone(),
                        fire_time: self.rotator_time + relay.delay,
                    });
                } else {
                    relay_targets.push(relay.target.clone());
                }
            }
        }
        for next in relay_targets {
            self.trigger_targets_depth(&next, depth + 1);
        }
    }

    /// Spawn `ParticleSpray` detonation bursts (`partExplRocket*` / `partExplGren*`).
    pub fn spawn_explosion_sprays(&self, pos: [f32; 3], normal: [f32; 3], weapon_idx: usize, time_sec: f32) {
        let list = match weapon_idx {
            5 => &self.impact_anims.rocket_sprays,
            3 => &self.impact_anims.grenade_sprays,
            _ => return,
        };
        if list.is_empty() {
            return;
        }
        let mut sprays = self.particle_sprays.borrow_mut();
        let seed_base = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ time_sec.to_bits();
        let yaw = normal[1].atan2(normal[0]).to_degrees();
        for (i, (cfg, tex_id)) in list.iter().enumerate() {
            let mut inst = ParticleSprayInstance::new(pos, yaw, cfg.clone(), seed_base.wrapping_add(i as u32 + 1));
            inst.texture_id = *tex_id;
            inst.emit_remaining = Some(0.15);
            inst.dlight_start_time = (i == 0).then_some(time_sec);
            sprays.push(inst);
        }
    }

    /// Spawn ricochet spark spray (`PartGrey0..2.ses`, media ID 3) along the reflected bullet vector,
    /// matching `ClientSpawnEffectsAndContentsTrail` (`0x10017ca0`) + `ClientSpawnEffectObject` (`0x1000a280`, `flags = 0x10`).
    pub fn spawn_bullet_sparks(&self, incident_dir: [f32; 3], impact_pos: [f32; 3], normal: [f32; 3], time_sec: f32) {
        if self.impact_anims.bullet_sparks.is_empty() {
            return;
        }
        let n_len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let n = if n_len > 1e-4 {
            [normal[0] / n_len, normal[1] / n_len, normal[2] / n_len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let d_len = (incident_dir[0] * incident_dir[0] + incident_dir[1] * incident_dir[1] + incident_dir[2] * incident_dir[2]).sqrt();
        let d = if d_len > 1e-4 {
            [incident_dir[0] / d_len, incident_dir[1] / d_len, incident_dir[2] / d_len]
        } else {
            [-n[0], -n[1], -n[2]]
        };
        let origin = [
            impact_pos[0] + n[0] * 0.2,
            impact_pos[1] + n[1] * 0.2,
            impact_pos[2] + n[2] * 0.2,
        ];
        // ClipVelocityVector(incident, normal, out, 2.0) = d - 2 * dot(d, n) * n
        let backoff = (d[0] * n[0] + d[1] * n[1] + d[2] * n[2]) * 2.0;
        let rx = d[0] - n[0] * backoff;
        let ry = d[1] - n[1] * backoff;
        let rz = d[2] - n[2] * backoff;
        let r_len = (rx * rx + ry * ry + rz * rz).sqrt();
        let fwd = if r_len > 1e-4 {
            [rx / r_len, ry / r_len, rz / r_len]
        } else {
            n
        };
        let ref_up = if fwd[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let ux = ref_up[1] * fwd[2] - ref_up[2] * fwd[1];
        let uy = ref_up[2] * fwd[0] - ref_up[0] * fwd[2];
        let uz = ref_up[0] * fwd[1] - ref_up[1] * fwd[0];
        let u_len = (ux * ux + uy * uy + uz * uz).sqrt().max(1e-4);
        let right = [ux / u_len, uy / u_len, uz / u_len];
        let up = [
            fwd[1] * right[2] - fwd[2] * right[1],
            fwd[2] * right[0] - fwd[0] * right[2],
            fwd[0] * right[1] - fwd[1] * right[0],
        ];
        let seed = impact_pos[0].to_bits() ^ impact_pos[1].to_bits() ^ impact_pos[2].to_bits() ^ time_sec.to_bits();
        let (cfg, tex_id) = &self.impact_anims.bullet_sparks[(seed as usize) % self.impact_anims.bullet_sparks.len()];
        let yaw = fwd[1].atan2(fwd[0]).to_degrees();
        let mut inst = ParticleSprayInstance::new(origin, yaw, cfg.clone(), seed.wrapping_add(1));
        inst.texture_id = *tex_id;
        inst.basis = Some([fwd, right, up]);
        self.particle_sprays.borrow_mut().push(inst);
    }

    /// Emit a `SmokeGrey0_sp` / `smtrail1_sp` trail puff (`ClientSpawnProjectileSmokeTrail` `0x10007ce0`).
    pub fn spawn_smoke_puff(&self, pos: [f32; 3], radius: f32, start_time: f32, lifetime: f32) {
        let mut puffs = self.smoke_puffs.borrow_mut();
        if puffs.len() >= 256 {
            puffs.remove(0);
        }
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let angle_rad = ((seed & 0xfff) as f32 / 4096.0) * std::f32::consts::TAU;
        puffs.push(SmokeTrailPuff {
            pos,
            radius,
            angle_rad,
            start_time,
            end_time: start_time + lifetime,
            alpha: 0.55,
            is_bubble: false,
        });
    }

    /// Emit an underwater `waterBubble0.ses` (`0x27`) trail puff (`ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_bubble_puff(&self, pos: [f32; 3], start_time: f32) {
        let mut puffs = self.smoke_puffs.borrow_mut();
        if puffs.len() >= 256 {
            puffs.remove(0);
        }
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let unit = ((seed & 0x7fff) as f32) * (1.0 / 32767.0);
        puffs.push(SmokeTrailPuff {
            pos,
            radius: 3.0,
            angle_rad: 0.0,
            start_time,
            end_time: start_time + (unit + 0.2) * 1.2,
            alpha: 0.85,
            is_bubble: true,
        });
    }

    /// Spawn underwater `waterBubble0.ses` (`0x27`) bubbles along the submerged portion of a bullet
    /// ray (`ClientSpawnEffectsAndContentsTrail` `0x10017ca0`, `ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_bullet_water_bubbles(&self, start: [f32; 3], end: [f32; 3], start_time: f32) {
        let start_in = (self.point_contents(start) & CONTENTS_WATER) != 0;
        let end_in = (self.point_contents(end) & CONTENTS_WATER) != 0;
        if !start_in && !end_in {
            return;
        }
        let lerp3 = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
        };
        let (seg_a, seg_b) = if start_in && end_in {
            (start, end)
        } else {
            // Binary search water surface boundary between submerged and dry endpoints.
            let mut in_p = if start_in { start } else { end };
            let mut out_p = if start_in { end } else { start };
            for _ in 0..16 {
                let mid = lerp3(in_p, out_p, 0.5);
                if (self.point_contents(mid) & CONTENTS_WATER) != 0 {
                    in_p = mid;
                } else {
                    out_p = mid;
                }
            }
            if start_in { (start, in_p) } else { (in_p, end) }
        };
        let dx = seg_b[0] - seg_a[0];
        let dy = seg_b[1] - seg_a[1];
        let dz = seg_b[2] - seg_a[2];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len < 1.0 {
            return;
        }
        let spacing = 32.0f32;
        let mut seed = self.break_seed.get().wrapping_add(1);
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let start_off = (((seed >> 16) as u32) % (spacing as u32)) as f32;
        self.break_seed.set(seed);
        let mut dist = start_off;
        while dist < len {
            let t = dist / len;
            self.spawn_bubble_puff(lerp3(seg_a, seg_b, t), start_time);
            dist += spacing;
        }
    }

    /// Return the actual BSP impact surface normal between `start` and `end`, falling back to
    /// `fallback` if the trace does not intersect world geometry.
    pub fn surface_normal_at_hit(&self, start: [f32; 3], end: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
        let dx = end[0] - start[0];
        let dy = end[1] - start[1];
        let dz = end[2] - start[2];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len > 1e-3 {
            let ext = [
                end[0] + dx / len * 4.0,
                end[1] + dy / len * 4.0,
                end[2] + dz / len * 4.0,
            ];
            if let Ok(hit) = self.trace_world_box(start, ext, [0.0; 3], [0.0; 3])
                && hit.fraction < 1.0
                && !hit.start_solid
            {
                let nlen = (hit.normal[0] * hit.normal[0] + hit.normal[1] * hit.normal[1] + hit.normal[2] * hit.normal[2]).sqrt();
                if nlen > 1e-4 {
                    return [hit.normal[0] / nlen, hit.normal[1] / nlen, hit.normal[2] / nlen];
                }
            }
        }
        fallback
    }

    /// Eject a `Cartridge.smd` (`0x42`) shell casing (`ClientMuzzleFlashShotgun` `0x100163d0`,
    /// `ClientMuzzleFlashBulletWeapon` `0x10016810`).
    pub fn spawn_shell_casing(
        &self,
        origin: [f32; 3],
        forward: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        is_shotgun: bool,
    ) {
        if self.cartridge_model.is_none() {
            return;
        }
        let mut seed = self.break_seed.get().wrapping_add(1);
        let mut next_signed = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 16383.5) - 1.0
        };
        let pos = [
            origin[0] + forward[0] * 8.0 + up[0] * -4.0 + right[0] * if is_shotgun { 0.0 } else { 4.0 },
            origin[1] + forward[1] * 8.0 + up[1] * -4.0 + right[1] * if is_shotgun { 0.0 } else { 4.0 },
            origin[2] + forward[2] * 8.0 + up[2] * -4.0 + right[2] * if is_shotgun { 0.0 } else { 4.0 },
        ];
        let water_scale = if (self.point_contents(pos) & CONTENTS_WATER) != 0 { 0.1 } else { 1.0 };
        let fwd_spd = if is_shotgun { (next_signed() + 1.0) * 60.0 } else { 0.0 };
        let right_spd = if is_shotgun { next_signed() * 10.0 + 40.0 } else { next_signed() * 40.0 + 50.0 };
        let up_spd = next_signed() * 50.0 + 100.0;
        let vel = [
            (forward[0] * fwd_spd + right[0] * right_spd + up[0] * up_spd) * water_scale,
            (forward[1] * fwd_spd + right[1] * right_spd + up[1] * up_spd) * water_scale,
            (forward[2] * fwd_spd + right[2] * right_spd + up[2] * up_spd) * water_scale,
        ];
        let mut frags = self.debris_fragments.borrow_mut();
        if frags.len() >= 128 {
            frags.remove(0);
        }
        frags.push(DebrisFragment {
            kind: DebrisKind::Cartridge,
            pos,
            vel,
            angles: [next_signed() * 30.0, next_signed() * 30.0, next_signed() * 30.0],
            avel: [
                next_signed() * 180.0 + 40.0,
                next_signed() * 180.0 + 20.0,
                next_signed() * 180.0 + 150.0,
            ],
            ttl: 2.5 + (next_signed() + 1.0) * 0.5,
            trail_accum: 0.0,
            bounced_once: false,
        });
        self.break_seed.set(seed);
    }

    pub fn take_brass_sounds(&self) -> Vec<[f32; 3]> {
        std::mem::take(&mut *self.pending_brass_sounds.borrow_mut())
    }

    pub(super) fn spawn_randomized_fragments(&self, origin: [f32; 3], count: usize, mut kind_fn: impl FnMut(usize) -> DebrisKind) {
        let mut frags = self.debris_fragments.borrow_mut();
        let mut seed = self.break_seed.get();
        let mut next_unit = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 32767.0) - 0.5
        };
        for i in 0..count {
            if frags.len() >= 128 {
                frags.remove(0);
            }
            let z_off = (next_unit() * 4.0) + 3.0;
            let vx = (next_unit() * 2.0) * 400.0;
            let vy = (next_unit() * 2.0) * 400.0;
            let vz = (next_unit() * 2.0) * 400.0 + 300.0;
            let ttl = (next_unit() + 0.5) * 3.0 + 5.0;
            frags.push(DebrisFragment {
                kind: kind_fn(i),
                pos: [origin[0], origin[1], origin[2] + z_off],
                vel: [vx, vy, vz],
                angles: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                avel: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                ttl,
                trail_accum: 0.06,
                bounced_once: false,
            });
        }
        self.break_seed.set(seed);
    }

    /// Spawn player gib fragments (`PlayerDie` `0x10116d40`, `ClientSpawnRandomMovingModelsFromList` `0x10011ec0`).
    /// Copy a dead player into the 4-slot `bodyque` ring buffer, matching OG
    /// `InitializeBodyQuePool` (`0x10117010`) and `CopyPlayerToBodyQue` (`0x101175c0`).
    /// `corpse->flDmg` is set to `now + 1.0f` (`DAT_10188aac`), after which `CorpseThink`
    /// (`0x10117240`) calls `ResetPlayerAnimationAndModelState` to despawn the corpse.
    pub fn spawn_player_corpse(&mut self, feet: [f32; 3], cam_yaw: f32, time_sec: f32, initial_age: f32) {
        self.spawn_player_corpse_with_health(feet, cam_yaw, time_sec, initial_age, 0, false);
    }

    /// Copy a dead player into the 4-slot `bodyque` ring buffer with `body->flHealth = raw_health + 60`,
    /// matching `CopyPlayerToBodyQue` (`0x101175c0`).
    pub fn spawn_player_corpse_with_health(
        &mut self,
        feet: [f32; 3],
        cam_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        raw_health: i32,
        is_robot: bool,
    ) {
        const PLAYER_BODYQUE_SIZE: usize = 4;
        const PLAYER_CORPSE_LIFETIME_SEC: f32 = 1.0;
        let slot = self.player_corpse_cursor % PLAYER_BODYQUE_SIZE;
        let corpse = PlayerCorpse {
            feet,
            yaw: cam_yaw + 90.0,
            death_time: time_sec - initial_age,
            despawn_time: time_sec + PLAYER_CORPSE_LIFETIME_SEC,
            death_variant: (self.player_corpse_cursor % 3) as u8,
            health: (raw_health + 60).max(1),
            is_robot,
            gibbed_now: false,
        };
        if slot < self.player_corpses.len() {
            self.player_corpses[slot] = corpse;
        } else {
            self.player_corpses.push(corpse);
        }
        self.player_corpse_cursor = self.player_corpse_cursor.wrapping_add(1);
    }

    /// Hitscan damage against `bodyque` corpses (`bSolid_type = 2`, `flTakedamage = 2.0`).
    /// Reducing `corpse.health <= 0` triggers `SpawnPlayerCorpseAndResetModel` (`BodyQueDie`, `0x10117560`).
    pub fn damage_player_corpses_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool)> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 || damage <= 0 {
            return None;
        }
        let dir = dir.map(|x| x / length);
        let wall = self.trace_ray(start, dir, max).map(|p| {
            (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt()
        }).unwrap_or(max);
        let (index, distance) = self.player_corpses.iter().enumerate()
            .filter(|(_, c)| c.health > 0)
            .filter_map(|(i, c)| player_ray_distance(start, dir, c.feet, wall).map(|d| (i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let hit_pos = std::array::from_fn(|i| start[i] + dir[i] * distance);
        let is_robot = self.player_corpses[index].is_robot;
        self.player_corpses[index].health -= damage;
        if self.player_corpses[index].health <= 0 {
            self.player_corpses[index].health = 0;
            self.player_corpses[index].gibbed_now = true;
            self.splatter_blood_nearby(hit_pos, dir, is_robot);
        }
        Some((hit_pos, is_robot))
    }

    /// Splash damage against `bodyque` corpses (`CopyPlayerToBodyQue` / `BodyQueDie`).
    pub fn damage_player_corpses_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return;
        }
        let mut splatters = Vec::new();
        for corpse in &mut self.player_corpses {
            if corpse.health <= 0 {
                continue;
            }
            let center = [corpse.feet[0], corpse.feet[1], corpse.feet[2] + PLAYER_HEIGHT * 0.5];
            let delta: [f32; 3] = std::array::from_fn(|i| center[i] - origin[i]);
            let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
            if !distance.is_finite() || distance >= radius {
                continue;
            }
            let falloff = (radius * radius - distance * distance) / (radius * radius);
            let amount = (falloff * damage as f32).ceil() as i32;
            if amount <= 0 {
                continue;
            }
            corpse.health -= amount;
            if corpse.health <= 0 {
                corpse.health = 0;
                corpse.gibbed_now = true;
                let dir = if distance > 1e-4 { delta.map(|v| v / distance) } else { [0.0, 0.0, 1.0] };
                splatters.push((center, dir, corpse.is_robot));
            }
        }
        for (center, dir, is_robot) in splatters {
            self.splatter_blood_nearby(center, dir, is_robot);
        }
    }

    /// Telefrag overlapping `bodyque` corpses (`KillEntitiesInTeleporterBox` `0x10119ca0`, 1000 dmg).
    pub fn telefrag_player_corpses_at(&mut self, feet: [f32; 3]) {
        let mut splatters = Vec::new();
        for corpse in &mut self.player_corpses {
            if corpse.health <= 0 {
                continue;
            }
            let overlap_xy = (corpse.feet[0] - feet[0]).abs() < PLAYER_RADIUS * 2.0
                && (corpse.feet[1] - feet[1]).abs() < PLAYER_RADIUS * 2.0;
            let overlap_z = corpse.feet[2] < feet[2] + PLAYER_HEIGHT && corpse.feet[2] + PLAYER_HEIGHT > feet[2];
            if overlap_xy && overlap_z {
                corpse.health = 0;
                corpse.gibbed_now = true;
                splatters.push((corpse.feet, corpse.is_robot));
            }
        }
        for (cfeet, is_robot) in splatters {
            self.splatter_blood_nearby([cfeet[0], cfeet[1], cfeet[2] + PLAYER_HEIGHT * 0.5], [0.0, 0.0, -1.0], is_robot);
        }
    }

    /// Remove and return `(feet, is_robot)` for `bodyque` corpses gibbed since the last poll
    /// (`SpawnPlayerCorpseAndResetModel` calls `ResetPlayerAnimationAndModelState`).
    pub fn take_gibbed_corpses(&mut self) -> Vec<([f32; 3], bool)> {
        let mut gibbed = Vec::new();
        self.player_corpses.retain(|c| {
            if c.gibbed_now {
                gibbed.push((c.feet, c.is_robot));
                false
            } else {
                true
            }
        });
        gibbed
    }

    pub fn spawn_player_gibs(&self, feet: [f32; 3]) {
        self.spawn_player_gibs_ex(feet, false);
    }

    /// Spawn human (`is_robot = false`) or `players/lr300` robot (`is_robot = true`) gib fragments.
    /// Matches `ClientSpawnRandomMovingModelsFromList` (`0x10011ec0`) and `g_aClient_gib_media_ids` (`0x1016da98`):
    /// up to 8 fragments from `feet + (0, 0, 8)`, velocity `(±250, ±250, 0..500)`, lifetime `5..8s`.
    pub fn spawn_player_gibs_ex(&self, feet: [f32; 3], is_robot: bool) {
        let models = if is_robot && !self.robot_gib_models.is_empty() {
            &self.robot_gib_models
        } else {
            &self.gib_models
        };
        let n = models.len();
        if n == 0 {
            return;
        }
        let origin = [feet[0], feet[1], feet[2] + 8.0];
        let mut frags = self.debris_fragments.borrow_mut();
        let mut seed = self.break_seed.get();
        let mut next_unit = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 32767.0) - 0.5
        };
        let count = n.min(8);
        for i in 0..count {
            if frags.len() >= 128 {
                frags.remove(0);
            }
            let vx = (next_unit() * 2.0) * 250.0;
            let vy = (next_unit() * 2.0) * 250.0;
            let vz = (next_unit() * 2.0 + 1.0) * 250.0;
            let ttl = (next_unit() + 0.5) * 3.0 + 5.0;
            let kind = if is_robot && !self.robot_gib_models.is_empty() {
                DebrisKind::RobotGib(i % n)
            } else {
                DebrisKind::Gib(i % n)
            };
            frags.push(DebrisFragment {
                kind,
                pos: origin,
                vel: [vx, vy, vz],
                angles: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                avel: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                ttl,
                trail_accum: 0.15,
                bounced_once: false,
            });
        }
        self.break_seed.set(seed);
    }

    /// Spawn a corpse `BloodFlow` (`0x12`, `markBloodFlow0.ses`) or `OilFlow` (`0x63`, `markOilFlow0.ses`)
    /// pool on the floor under `feet` (`CorpseThink` `0x10117240`, `ClientSpawnVectorSpriteEffect` `0x10011860`).
    pub fn spawn_blood_flow(&self, feet: [f32; 3], is_oil: bool) {
        let kind = if is_oil { SurfaceMarkKind::OilFlow } else { SurfaceMarkKind::BloodFlow };
        let start = [feet[0], feet[1], feet[2] + 8.0];
        let end = [feet[0], feet[1], feet[2] - 20.0];
        if let Ok(hit) = self.trace_world_box(start, end, [0.0; 3], [0.0; 3])
            && hit.fraction < 1.0
            && !hit.start_solid
        {
            let pos = std::array::from_fn(|i| start[i] + (end[i] - start[i]) * hit.fraction);
            self.project_surface_mark(pos, hit.normal, 18.0, kind, [1.0; 4]);
        }
    }

    /// Spawn `PulserRibbon` curved sprite and project media `0x14` surface mark (`radius = 16.0`)
    /// when `frame % 3 != 0`, matching `ClientSpawnRandomCurvedSpriteAndMark` (`0x10017ef0`).
    pub fn spawn_pulser_ribbon_and_mark(
        &mut self,
        start: [f32; 3],
        end: [f32; 3],
        normal: [f32; 3],
        time_sec: f32,
    ) {
        self.spawn_world_effect(WorldEffectKind::PulserRibbon, start, Some(end), time_sec);
        let counter = self.break_seed.get().wrapping_add(1);
        self.break_seed.set(counter);
        if counter % 3 != 0 {
            self.project_surface_mark(end, normal, 16.0, SurfaceMarkKind::Bullet, [1.0; 4]);
        }
    }

    /// Spawn a precached world effector (`tele_out`, `player_spawn`, `ShockWave`, `PulserRibbon`, `BloodTrail0/1`).
    pub fn spawn_world_effect(
        &self,
        kind: WorldEffectKind,
        pos: [f32; 3],
        end_pos: Option<[f32; 3]>,
        time_sec: f32,
    ) {
        if kind == WorldEffectKind::PulserRibbon {
            let Some(end) = end_pos else { return; };
            let Some((spec, frames)) = self.impact_anims.pulser_ribbon.as_ref() else { return; };
            let dx = end[0] - pos[0];
            let dy = end[1] - pos[1];
            let dz = end[2] - pos[2];
            let len = (dx * dx + dy * dy + dz * dz).sqrt();
            if len <= 1e-4 {
                return;
            }
            let dir = [dx / len, dy / len, dz / len];
            // Matches ClientSpawnRandomCurvedSpriteAndMark (0x10017ef0):
            // P1 = impact + (muzzle - impact) * 0.5, P2 = impact + (muzzle - impact) * 0.25.
            let p1 = [pos[0] + dir[0] * (len * 0.5), pos[1] + dir[1] * (len * 0.5), pos[2] + dir[2] * (len * 0.5)];
            let p2 = [pos[0] + dir[0] * (len * 0.75), pos[1] + dir[1] * (len * 0.75), pos[2] + dir[2] * (len * 0.75)];
            let ref_up = if dir[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            let rx = dir[1] * ref_up[2] - dir[2] * ref_up[1];
            let ry = dir[2] * ref_up[0] - dir[0] * ref_up[2];
            let rz = dir[0] * ref_up[1] - dir[1] * ref_up[0];
            let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
            let right = [rx / rlen, ry / rlen, rz / rlen];
            let up = [
                right[1] * dir[2] - right[2] * dir[1],
                right[2] * dir[0] - right[0] * dir[2],
                right[0] * dir[1] - right[1] * dir[0],
            ];
            let mut seed = self.break_seed.get();
            let mut next_u01 = || -> f32 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 16) & 0x7fff) as f32 / 32767.0
            };
            let a1 = (next_u01() * 2.0 - 1.0) * std::f32::consts::TAU;
            let a2 = (next_u01() * 2.0 - 1.0) * std::f32::consts::TAU;
            let (s1, c1) = a1.sin_cos();
            let (s2, c2) = a2.sin_cos();
            let n1 = [right[0] * c1 + up[0] * s1, right[1] * c1 + up[1] * s1, right[2] * c1 + up[2] * s1];
            let n2 = [right[0] * c2 + up[0] * s2, right[1] * c2 + up[1] * s2, right[2] * c2 + up[2] * s2];
            let v1 = std::array::from_fn(|i| n1[i] * (next_u01() * 140.0 + 12.0));
            let v2 = std::array::from_fn(|i| n2[i] * (12.0 - next_u01() * 140.0));
            self.break_seed.set(seed);
            let mut curved = self.curved_effects.borrow_mut();
            if curved.len() >= 128 {
                curved.remove(0);
            }
            curved.push(CurvedSpriteEffect {
                p0: pos,
                p3: end,
                p1,
                p2,
                v1,
                v2,
                start_time: time_sec,
                duration: 0.15,
                radius: 1.5,
                radius_rate: 1.5,
                color: [0.988_235, 0.988_235, 0.988_235, 1.0],
                frames: frames.clone(),
                blend_src: spec.blend_src,
                blend_dst: spec.blend_dst,
                flags: 8,
                u_scale: 1.0,
            });
            return;
        }
        if kind == WorldEffectKind::ShockWave {
            let Some((spec, frames)) = self.impact_anims.shock_wave.as_ref() else { return; };
            let mut effects = self.world_effects.borrow_mut();
            for dir in SHOCKWAVE_DIRS {
                let dlen = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
                if dlen < 1e-4 {
                    continue;
                }
                let vel = [dir[0] / dlen * 1250.0, dir[1] / dlen * 1250.0, dir[2] / dlen * 1250.0];
                if effects.len() >= 256 {
                    effects.remove(0);
                }
                effects.push(MovingWorldEffect {
                    inst: PolyBlendInstance {
                        origin: pos,
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: time_sec,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                        fade_alpha: std::cell::Cell::new(1.0),
                    },
                    vel: Some(vel),
                });
            }
            return;
        }
        let anim = match kind {
            WorldEffectKind::TeleOut => self.impact_anims.tele_out.as_ref(),
            WorldEffectKind::PlayerSpawn => self.impact_anims.player_spawn.as_ref(),
            WorldEffectKind::ShockWave | WorldEffectKind::PulserRibbon => unreachable!(),
            WorldEffectKind::BloodTrail => {
                if self.impact_anims.blood_trail.is_empty() {
                    None
                } else {
                    let idx = (pos[0].to_bits() as usize) % self.impact_anims.blood_trail.len();
                    Some(&self.impact_anims.blood_trail[idx])
                }
            }
        };
        let Some((spec, frames)) = anim else { return; };
        let mut effects = self.world_effects.borrow_mut();
        if effects.len() >= 256 {
            effects.remove(0);
        }
        effects.push(MovingWorldEffect {
            inst: PolyBlendInstance {
                origin: pos,
                end_origin: end_pos,
                spec: spec.clone(),
                frames: frames.clone(),
                start_time: time_sec,
                is_sky: false,
                sky_sun_dir: false,
                attached_lift: None,
                attached_rotator: None,
                targetname: None,
                enabled: true,
                fade_alpha: std::cell::Cell::new(1.0),
            },
            vel: None,
        });
    }

    /// Trigger the `ScreenBlood0.ses` (`0x16`) fullscreen hit overlay.
    pub fn trigger_screen_blood(&self, time_sec: f32) {
        self.trigger_screen_blood_ex(time_sec, 7.0, [0.0, 0.0]);
    }

    /// Trigger the `ScreenBlood0.ses` (`0x16`) directional hit overlay (`ClientComputeDirectionalViewResponse`
    /// `0x100118f0`, `ClientEmitScreenBloodEffect` `0x10011b50`).
    pub fn trigger_screen_blood_ex(&self, time_sec: f32, amount: f32, offset: [f32; 2]) {
        if self.impact_anims.screen_blood.is_some() {
            self.screen_blood_until.set(time_sec + 0.5);
            self.screen_blood_amount.set(amount.clamp(5.0, 10.0));
            self.screen_blood_offset.set(offset);
        }
    }

    /// Project a surface decal onto world BSP faces (`ClientProjectSurfaceMark` `0x1000ad30`,
    /// `ProjectClippedDecalOntoWorld` `0x10128cd0`).
    /// Project blood/oil splatter decals onto nearby walls behind `origin` along `dir` (84u,
    /// matching `ServerFireHitscanAndSpawnImpact` `0x1011b060`) and onto the floor below.
    pub fn splatter_blood_nearby(&mut self, origin: [f32; 3], dir: [f32; 3], is_oil: bool) {
        let kind = if is_oil { SurfaceMarkKind::Oil } else { SurfaceMarkKind::Blood };
        let mut seed = self.break_seed.get();
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let wall_rad = 10.0 + (((seed >> 16) % 20) as f32);
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let floor_rad = 10.0 + (((seed >> 16) % 20) as f32);
        self.break_seed.set(seed);
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if len > 1e-4 {
            let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
            let wall_end = [origin[0] + ndir[0] * 84.0, origin[1] + ndir[1] * 84.0, origin[2] + ndir[2] * 84.0];
            if let Ok(hit) = self.trace_world_box(origin, wall_end, [0.0; 3], [0.0; 3])
                && hit.fraction < 1.0
                && !hit.start_solid
            {
                let wall_hit = std::array::from_fn(|i| origin[i] + (wall_end[i] - origin[i]) * hit.fraction);
                self.project_surface_mark(wall_hit, hit.normal, wall_rad, kind, [1.0; 4]);
            }
        }
        let floor_end = [origin[0], origin[1], origin[2] - 84.0];
        if let Ok(hit) = self.trace_world_box(origin, floor_end, [0.0; 3], [0.0; 3])
            && hit.fraction < 1.0
            && !hit.start_solid
        {
            let floor_hit = std::array::from_fn(|i| origin[i] + (floor_end[i] - origin[i]) * hit.fraction);
            self.project_surface_mark(floor_hit, hit.normal, floor_rad, kind, [1.0; 4]);
        }
    }

    /// Spawn an expanding surface-aligned `HBExpWave.ses` ring on HyperBlaster impact
    /// (`ClientSpawnSpriteEffectAndSound` `0x10017e20`: flags `0x272`, `nSprite_kind = 2`,
    /// duration `0.25s`, start radius `1..5`, growth nibble `7` × `60fps` = `420 u/s`).
    pub fn spawn_hb_exp_wave(&self, origin: [f32; 3], normal: [f32; 3], time_sec: f32) {
        let Some((_, frames)) = self.impact_anims.hb_wave.as_ref() else { return; };
        let Some(&tex_id) = frames.first().filter(|&&id| id != 0) else { return; };
        let mut seed = self.break_seed.get().wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r0 = (seed >> 16) & 0x7fff;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r1 = (seed >> 16) & 0x7fff;
        self.break_seed.set(seed);
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let n = if len > 1e-4 {
            [normal[0] / len, normal[1] / len, normal[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let mut waves = self.hb_waves.borrow_mut();
        if waves.len() >= 128 {
            waves.remove(0);
        }
        waves.push(ExpandingSurfaceWave {
            origin,
            normal: n,
            rot_angle: (r0 as f32 / 32767.0) * std::f32::consts::TAU,
            tex_id,
            start_time: time_sec,
            duration: 0.25,
            start_radius: (r1 as f32 / 32767.0) * 4.0 + 1.0,
            grow_per_sec: 420.0,
            color: [0.988235, 0.988235, 0.988235, 1.0],
        });
    }

    /// Clip a rotated projection box around `(origin, normal, radius)` against opaque world BSP
    /// surfaces (`ClientProjectSurfaceMark` `0x1000ad30`), returning decal polygons in local mover/
    /// rotator space so marks and animated `nSprite_kind = 2` waves never extend into open air.
    pub(super) fn clip_surface_mark_polys(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        rot_angle: f32,
    ) -> Vec<SurfaceMarkPoly> {
        if radius <= 0.0 {
            return Vec::new();
        }
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let n = if len > 1e-4 {
            [normal[0] / len, normal[1] / len, normal[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let ref_up = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let rx = ref_up[1] * n[2] - ref_up[2] * n[1];
        let ry = ref_up[2] * n[0] - ref_up[0] * n[2];
        let rz = ref_up[0] * n[1] - ref_up[1] * n[0];
        let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
        let base_right = [rx / rlen, ry / rlen, rz / rlen];
        let base_up = [
            n[1] * base_right[2] - n[2] * base_right[1],
            n[2] * base_right[0] - n[0] * base_right[2],
            n[0] * base_right[1] - n[1] * base_right[0],
        ];
        // Rotate tangent basis around normal (ClientProjectSurfaceMark 0x1000ad30).
        let (rs, rc) = rot_angle.sin_cos();
        let right = [
            base_right[0] * rc + base_up[0] * rs,
            base_right[1] * rc + base_up[1] * rs,
            base_right[2] * rc + base_up[2] * rs,
        ];
        let up = [
            base_up[0] * rc - base_right[0] * rs,
            base_up[1] * rc - base_right[1] * rs,
            base_up[2] * rc - base_right[2] * rs,
        ];
        let extent = [
            right[0].abs() * radius + up[0].abs() * radius + n[0].abs() * 20.0,
            right[1].abs() * radius + up[1].abs() * radius + n[1].abs() * 20.0,
            right[2].abs() * radius + up[2].abs() * radius + n[2].abs() * 20.0,
        ];
        let box_min = [origin[0] - extent[0], origin[1] - extent[1], origin[2] - extent[2]];
        let box_max = [origin[0] + extent[0], origin[1] + extent[1], origin[2] + extent[2]];
        let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let planes: [([f32; 3], f32); 6] = [
            (right, dot3(right, origin) - radius),
            ([-right[0], -right[1], -right[2]], -dot3(right, origin) - radius),
            (up, dot3(up, origin) - radius),
            ([-up[0], -up[1], -up[2]], -dot3(up, origin) - radius),
            (n, dot3(n, origin) - 32.0),
            ([-n[0], -n[1], -n[2]], -dot3(n, origin) - 20.0),
        ];
        let clip_poly = |poly: Vec<[f32; 3]>, pn: [f32; 3], pd: f32| -> Vec<[f32; 3]> {
            let mut out = Vec::new();
            let count = poly.len();
            if count < 3 { return out; }
            for i in 0..count {
                let a = poly[i];
                let b = poly[(i + 1) % count];
                let da = dot3(pn, a) - pd;
                let db = dot3(pn, b) - pd;
                if da >= 0.0 {
                    out.push(a);
                }
                if (da >= 0.0) != (db >= 0.0) {
                    let t = (da / (da - db)).clamp(0.0, 1.0);
                    out.push([
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                    ]);
                }
            }
            out
        };
        let inv_2r = 0.5 / radius;
        let mut polygons: Vec<SurfaceMarkPoly> = Vec::new();
        let time_now = self.last_time.get();
        for surf in &self.surfaces {
            if surf.blend != SurfaceBlend::Opaque {
                continue;
            }
            if let Some(bidx) = surf.breakable
                && self.breakables.get(bidx).is_none_or(|b| b.broken)
            {
                continue;
            }
            let lift_shift = surf.mover.and_then(|midx| self.lifts.get(midx))
                .map_or([0.0; 3], Lift::translation);
            if surf.rotator.is_none() {
                let smin = [surf.bounds_min[0] + lift_shift[0], surf.bounds_min[1] + lift_shift[1], surf.bounds_min[2] + lift_shift[2]];
                let smax = [surf.bounds_max[0] + lift_shift[0], surf.bounds_max[1] + lift_shift[1], surf.bounds_max[2] + lift_shift[2]];
                if smax[0] < box_min[0] || smin[0] > box_max[0]
                    || smax[1] < box_min[1] || smin[1] > box_max[1]
                    || smax[2] < box_min[2] || smin[2] > box_max[2]
                {
                    continue;
                }
            }
            let xform_pos = |p: [f32; 3]| -> [f32; 3] {
                let mut v = [p[0] + lift_shift[0], p[1] + lift_shift[1], p[2] + lift_shift[2]];
                if let Some(rot) = surf.rotator.and_then(|ridx| self.rotators.get(ridx)) {
                    let rel = [v[0] - rot.origin[0], v[1] - rot.origin[1], v[2] - rot.origin[2]];
                    let r = rot.rotate_vector(rel, time_now, false);
                    v = [rot.origin[0] + r[0], rot.origin[1] + r[1], rot.origin[2] + r[2]];
                }
                v
            };
            for tri in surf.indices.chunks_exact(3) {
                let p0 = xform_pos(surf.vertices[tri[0] as usize].position);
                let p1 = xform_pos(surf.vertices[tri[1] as usize].position);
                let p2 = xform_pos(surf.vertices[tri[2] as usize].position);
                let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                // SLV surface indices are wound clockwise, so e2 x e1 points outward.
                let nx = e2[1] * e1[2] - e2[2] * e1[1];
                let ny = e2[2] * e1[0] - e2[0] * e1[2];
                let nz = e2[0] * e1[1] - e2[1] * e1[0];
                let nlen = (nx * nx + ny * ny + nz * nz).sqrt();
                if nlen <= 1e-4 { continue; }
                let fnm = [nx / nlen, ny / nlen, nz / nlen];
                if dot3(fnm, n) < 0.1 { continue; }
                let mut poly = vec![p0, p1, p2];
                for &(pn, pd) in &planes {
                    poly = clip_poly(poly, pn, pd);
                    if poly.len() < 3 { break; }
                }
                if poly.len() >= 3 {
                    poly.truncate(10);
                    let rot_ref = surf.rotator.and_then(|ridx| self.rotators.get(ridx));
                    let verts = poly
                        .into_iter()
                        .map(|p| {
                            let d = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
                            let u = dot3(d, right) * inv_2r + 0.5;
                            let v = dot3(d, up) * inv_2r + 0.5;
                            // Keep exact clipped world positions so adjacent curved-patch facets
                            // stay watertight; z-fighting is handled by GL_POLYGON_OFFSET_FILL.
                            let mut wp = p;
                            if let Some(rot) = rot_ref {
                                let local = rot.local_point(wp, time_now);
                                wp = [rot.origin[0] + local[0], rot.origin[1] + local[1], rot.origin[2] + local[2]];
                            }
                            if surf.mover.is_some() {
                                wp = [wp[0] - lift_shift[0], wp[1] - lift_shift[1], wp[2] - lift_shift[2]];
                            }
                            (wp, [u, v])
                        })
                        .collect();
                    polygons.push(SurfaceMarkPoly {
                        mover: surf.mover,
                        rotator: surf.rotator,
                        verts,
                    });
                }
            }
        }
        polygons
    }

    pub fn project_surface_mark(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        kind: SurfaceMarkKind,
        color: [f32; 4],
    ) {
        if radius <= 0.0 {
            return;
        }
        let mut seed = self.break_seed.get();
        let mut next_u32 = || -> u32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 16
        };
        let tex_id = match kind {
            SurfaceMarkKind::Bullet => self.impact_anims.mark_bullet,
            SurfaceMarkKind::Burn => self.impact_anims.mark_burn,
            SurfaceMarkKind::Blood => {
                if self.impact_anims.mark_blood.is_empty() { 0 }
                else { self.impact_anims.mark_blood[(next_u32() as usize) % self.impact_anims.mark_blood.len()] }
            }
            SurfaceMarkKind::Oil => {
                if self.impact_anims.mark_oil.is_empty() { 0 }
                else { self.impact_anims.mark_oil[(next_u32() as usize) % self.impact_anims.mark_oil.len()] }
            }
            SurfaceMarkKind::BloodFlow => self.impact_anims.mark_blood_flow,
            SurfaceMarkKind::OilFlow => {
                if self.impact_anims.mark_oil_flow != 0 {
                    self.impact_anims.mark_oil_flow
                } else {
                    self.impact_anims.mark_oil.first().copied().unwrap_or(0)
                }
            }
            SurfaceMarkKind::HyperBlaster => self.impact_anims.mark_hb,
        };
        let rot_angle = ((next_u32() & 0x7fff) as f32 / 32767.0) * std::f32::consts::TAU;
        self.break_seed.set(seed);
        if tex_id == 0 {
            return;
        }
        let polygons = self.clip_surface_mark_polys(origin, normal, radius, rot_angle);
        if polygons.is_empty() {
            return;
        }
        // Alpha-fade decals (BloodMark0, OilMark0, BloodFlow, OilFlow) use SRC_ALPHA ONE_MINUS_SRC_ALPHA
        // (dwFlags & 1 != 0); burn/bullet/HB marks use ZERO ONE_MINUS_SRC_COLOR and fade RGB.
        let fade_alpha_only = matches!(
            kind,
            SurfaceMarkKind::Blood
                | SurfaceMarkKind::Oil
                | SurfaceMarkKind::BloodFlow
                | SurfaceMarkKind::OilFlow
        );
        let mut marks = self.surface_marks.borrow_mut();
        if marks.len() >= 200 {
            marks.remove(0);
        }
        marks.push(SurfaceMark {
            origin,
            polygons,
            tex_id,
            color,
            spawn_time: self.last_time.get(),
            lifetime: 200.0,
            fade_alpha_only,
        });
    }

    /// Sample `SLightGrid` + active `dlights` (`SampleWorldAndDynamicLightingAtPoint` `0x20049420`).
    pub(super) fn sample_light_grid_and_dlights_scaled(
        &self,
        pos: [f32; 3],
        dlights: &[([f32; 3], f32, [f32; 3])],
        ambient_scale: f32,
        direct_scale: f32,
    ) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let (mut amb, mut dir_col, mut ldir) = if let Some(grid) = &self.light_grid {
            let mut idx = [0usize; 3];
            let mut step = [1usize; 3];
            let mut frac = [0.0f32; 3];
            for i in 0..3 {
                let v = (pos[i] - grid.origin[i]) * grid.inv_size[i];
                let fl = v.floor() as isize;
                frac[i] = (v - fl as f32).clamp(0.0, 1.0);
                if fl < 0 {
                    idx[i] = 0;
                    step[i] = if grid.dims[i] > 1 { 1 } else { 0 };
                } else if fl as usize >= grid.dims[i].saturating_sub(1) {
                    idx[i] = grid.dims[i].saturating_sub(1);
                    step[i] = 0;
                } else {
                    idx[i] = fl as usize;
                }
            }
            let sy = grid.dims[0];
            let sz = grid.dims[0] * grid.dims[1];
            let mut a = [0.0f32; 3];
            let mut d = [0.0f32; 3];
            let mut dv = [0.0f32; 3];
            let mut total_w = 0.0f32;
            for corner in 0..8usize {
                let mut w = 1.0f32;
                let mut ci = idx[0] + idx[1] * sy + idx[2] * sz;
                for (axis, &f) in frac.iter().enumerate() {
                    if (corner & (1 << axis)) != 0 {
                        w *= f;
                        ci += match axis { 0 => step[0], 1 => step[1] * sy, _ => step[2] * sz };
                    } else {
                        w *= 1.0 - f;
                    }
                }
                if let Some(p) = grid.points.get(ci)
                    && (p[0] as u16 + p[1] as u16 + p[2] as u16) != 0
                {
                    total_w += w;
                    for k in 0..3 {
                        a[k] += (p[k] as f32) * w;
                        d[k] += (p[k + 3] as f32) * w;
                    }
                    let lat = (p[6] as f32 / 255.0) * std::f32::consts::TAU;
                    let lng = (p[7] as f32 / 255.0) * std::f32::consts::TAU;
                    dv[0] += lng.cos() * lat.sin() * w;
                    dv[1] += lng.sin() * lat.sin() * w;
                    dv[2] += lat.cos() * w;
                }
            }
            if total_w > 0.0 && total_w < 0.99 {
                let inv = 1.0 / total_w;
                for k in 0..3 {
                    a[k] *= inv;
                    d[k] *= inv;
                }
            }
            // r_AmbientLightScale, r_DirectLightScale (normalized to 0..1)
            for k in 0..3 {
                a[k] = (a[k] * ambient_scale + 32.0) / 255.0;
                d[k] = (d[k] * direct_scale) / 255.0;
            }
            let dlen = (dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2]).sqrt();
            let dir_n = if dlen > 1e-4 {
                [dv[0] / dlen, dv[1] / dlen, dv[2] / dlen]
            } else {
                self.sun_dir
            };
            (a, d, dir_n)
        } else {
            ([0.35, 0.35, 0.35], [0.65, 0.65, 0.62], self.sun_dir)
        };
        let d_mag = (dir_col[0] * dir_col[0] + dir_col[1] * dir_col[1] + dir_col[2] * dir_col[2]).sqrt();
        let mut weighted_dir = [ldir[0] * d_mag, ldir[1] * d_mag, ldir[2] * d_mag];
        for &(lpos, lrad, lcol) in dlights {
            let d = [lpos[0] - pos[0], lpos[1] - pos[1], lpos[2] - pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let clamped = dist.max(16.0);
            let contrib = (lrad * lrad * 16.0) / (clamped * clamped) / 255.0;
            if dist > 1e-4 {
                for k in 0..3 {
                    dir_col[k] += lcol[k] * contrib;
                    weighted_dir[k] += (d[k] / dist) * contrib;
                }
            }
        }
        let wlen = (weighted_dir[0] * weighted_dir[0] + weighted_dir[1] * weighted_dir[1] + weighted_dir[2] * weighted_dir[2]).sqrt();
        if wlen > 1e-4 {
            ldir = [weighted_dir[0] / wlen, weighted_dir[1] / wlen, weighted_dir[2] / wlen];
        }
        for k in 0..3 {
            amb[k] = amb[k].clamp(0.0, 1.0);
            dir_col[k] = dir_col[k].clamp(0.0, 1.0);
        }
        (amb, dir_col, ldir)
    }

    pub fn gravity(&self) -> f32 {
        self.gravity
    }

    pub fn ground_surface_info(&self, feet: [f32; 3]) -> ([f32; 3], u32, Option<SurfaceMaterial>) {
        let start = [feet[0], feet[1], feet[2] + 2.0];
        let end = [feet[0], feet[1], feet[2] - 24.0];
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, 4.0];
        let mut best_frac = 1.0f32;
        let mut best_tex = None;
        let mut best_normal = [0.0, 0.0, 1.0];
        if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
            start, end, min, max, self.first_node, CONTENTS_SOLID_MASK,
        ) {
            if hit.fraction < best_frac {
                best_frac = hit.fraction;
                best_tex = tex;
                best_normal = hit.normal;
            }
        }
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max)
                && hit.fraction < best_frac
            {
                best_frac = hit.fraction;
                best_tex = None;
                best_normal = hit.normal;
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let ls = std::array::from_fn(|i| start[i] - shift[i]);
            let le = std::array::from_fn(|i| end[i] - shift[i]);
            if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
                ls, le, min, max, lift.first_node, CONTENTS_SOLID_MASK,
            ) {
                if hit.fraction < best_frac {
                    best_frac = hit.fraction;
                    best_tex = tex;
                    best_normal = hit.normal;
                }
            }
        }
        let tex_idx = best_tex.and_then(|ti| usize::try_from(ti).ok());
        let flags = tex_idx
            .and_then(|idx| self.surface_flags.get(idx).copied())
            .unwrap_or(0);
        let mat = tex_idx.and_then(|idx| self.surface_materials.get(idx).copied().flatten());
        (best_normal, flags, mat)
    }

    pub fn ground_surface_material(&self, feet: [f32; 3]) -> Option<SurfaceMaterial> {
        self.ground_surface_info(feet).2
    }

    pub fn take_rotator_sounds(&mut self) -> (Vec<(String, [f32; 3])>, Vec<(String, [f32; 3])>) {
        let one_shots = std::mem::take(&mut self.rotator_one_shots);
        let loops = self.rotators.iter().filter_map(|rot| {
            let path = if rot.active {
                rot.sounds.sound_run.as_ref()
            } else {
                rot.sounds.sound_idle.as_ref()
            }?;
            Some((path.clone(), rot.origin))
        }).collect();
        (one_shots, loops)
    }

    /// Advance each lift once, triggered by and carrying all living actors.
    pub fn step_lifts(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32) -> DoorSounds {
        if !dt.is_finite() || dt <= 0.0 { return DoorSounds::default(); }
        let collision = &self.collision;
        let first_node = self.first_node;
        let mut actors: Vec<(&mut [f32; 3], &mut [f32; 3])> = vec![(feet, velocity)];
        actors.extend(self.bots.iter_mut().filter(|bot| bot.health > 0)
            .map(|bot| (&mut bot.feet, &mut bot.velocity)));
        let mut sounds = DoorSounds::default();
        let mut triggered_targets: Vec<String> = Vec::new();
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                let set_leg_from = |lift: &mut Lift| {
                    let after_idx = (lift.waypoint_idx + 1) % lift.waypoints.len();
                    let cur_wp = lift.waypoints[lift.waypoint_idx].pos;
                    let next_wp = lift.waypoints[after_idx].pos;
                    let delta = [next_wp[0] - cur_wp[0], next_wp[1] - cur_wp[1], next_wp[2] - cur_wp[2]];
                    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt().max(1.0);
                    lift.direction = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
                    lift.distance = dist;
                    lift.offset = 0.0;
                };
                let depart_from_current = |lift: &mut Lift| {
                    let prev_idx = lift.waypoint_idx;
                    let next_idx = (prev_idx + 1) % lift.waypoints.len();
                    if lift.waypoints[next_idx].teleport {
                        let tp = lift.waypoints[next_idx].pos;
                        let step_delta = [
                            tp[0] - lift.waypoints[prev_idx].pos[0],
                            tp[1] - lift.waypoints[prev_idx].pos[1],
                            tp[2] - lift.waypoints[prev_idx].pos[2],
                        ];
                        lift.bounds_min = std::array::from_fn(|i| lift.bounds_min[i] + step_delta[i]);
                        lift.bounds_max = std::array::from_fn(|i| lift.bounds_max[i] + step_delta[i]);
                        lift.waypoint_idx = next_idx;
                    }
                    set_leg_from(lift);
                };
                let center = [
                    (lift.bounds_min[0] + lift.bounds_max[0]) * 0.5 + lift.direction[0] * lift.offset,
                    (lift.bounds_min[1] + lift.bounds_max[1]) * 0.5 + lift.direction[1] * lift.offset,
                    (lift.bounds_min[2] + lift.bounds_max[2]) * 0.5 + lift.direction[2] * lift.offset,
                ];
                if lift.waypoint_wait > 0.0 {
                    lift.waypoint_wait = (lift.waypoint_wait - dt).max(0.0);
                    if lift.waypoint_wait == 0.0 {
                        depart_from_current(lift);
                        if let Some(path) = &lift.sounds.sound_start {
                            sounds.one_shots.push((path.clone(), center));
                        }
                    } else if let Some(path) = &lift.sounds.sound_idle {
                        sounds.active_loops.push((path.clone(), center));
                    }
                } else {
                    let old = lift.offset;
                    lift.offset = (old + lift.speed * dt).min(lift.distance);
                    if lift.offset >= lift.distance {
                        let prev_idx = lift.waypoint_idx;
                        let dest_idx = (prev_idx + 1) % lift.waypoints.len();
                        let step_delta = [
                            lift.waypoints[dest_idx].pos[0] - lift.waypoints[prev_idx].pos[0],
                            lift.waypoints[dest_idx].pos[1] - lift.waypoints[prev_idx].pos[1],
                            lift.waypoints[dest_idx].pos[2] - lift.waypoints[prev_idx].pos[2],
                        ];
                        lift.bounds_min = std::array::from_fn(|i| lift.bounds_min[i] + step_delta[i]);
                        lift.bounds_max = std::array::from_fn(|i| lift.bounds_max[i] + step_delta[i]);
                        lift.waypoint_idx = dest_idx;
                        let wait = lift.waypoints[dest_idx].wait;
                        if wait > 0.0 {
                            lift.offset = 0.0;
                            lift.waypoint_wait = wait;
                            if let Some(path) = &lift.sounds.sound_stop {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        } else {
                            depart_from_current(lift);
                            if let Some(path) = &lift.sounds.sound_start {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        }
                    } else if let Some(path) = &lift.sounds.sound_run {
                        sounds.active_loops.push((path.clone(), center));
                    }
                }
                continue;
            }
            let top = lift.bounds_max[2] - 1.0 + lift.offset;
            let trigger = actors.iter().any(|(feet, _)| feet[0] + PLAYER_RADIUS >= lift.trigger_min[0]
                && feet[0] - PLAYER_RADIUS <= lift.trigger_max[0]
                && feet[1] + PLAYER_RADIUS >= lift.trigger_min[1]
                && feet[1] - PLAYER_RADIUS <= lift.trigger_max[1]
                && feet[2] <= lift.trigger_max[2]
                && feet[2] + PLAYER_HEIGHT >= lift.trigger_min[2]);
            let waiting = matches!(lift.phase, LiftPhase::Waiting(_));
            let previous_phase = lift.phase;
            match lift.phase {
                LiftPhase::Bottom if trigger => lift.phase = LiftPhase::Up,
                LiftPhase::Down if trigger && lift.automatic => lift.phase = LiftPhase::Up,
                LiftPhase::Waiting(_) if trigger && lift.automatic => lift.phase = LiftPhase::Waiting(3.0),
                LiftPhase::Waiting(t) if t <= dt => lift.phase = LiftPhase::Down,
                LiftPhase::Waiting(t) => lift.phase = LiftPhase::Waiting(t - dt),
                _ => {}
            }
            let old = lift.offset;
            match lift.phase {
                LiftPhase::Up => {
                    lift.offset = (old + lift.speed * dt).min(lift.distance);
                    if lift.offset >= lift.distance { lift.phase = LiftPhase::Waiting(3.0); }
                }
                LiftPhase::Down if !waiting => {
                    lift.offset = (old - lift.speed * dt).max(0.0);
                    if lift.offset <= 0.0 { lift.phase = LiftPhase::Bottom; }
                }
                _ => {}
            }
            let (bounds_min, bounds_max, direction) = (lift.bounds_min, lift.bounds_max, lift.direction);
            let motion = |feet: &[f32; 3], velocity: &[f32; 3], offset: f32| {
                let overlaps = feet[0] + PLAYER_RADIUS >= bounds_min[0]
                    && feet[0] - PLAYER_RADIUS <= bounds_max[0]
                    && feet[1] + PLAYER_RADIUS >= bounds_min[1]
                    && feet[1] - PLAYER_RADIUS <= bounds_max[1];
                let riding = direction == [0.0, 0.0, 1.0] && overlaps && velocity[2] <= 0.0
                    && feet[2] >= top - 2.0 && feet[2] <= top - 0.7;
                let caught = direction == [0.0, 0.0, 1.0] && overlaps && offset > old
                    && feet[2] >= top - 2.0 && feet[2] <= top + offset - old;
                let z = if riding { feet[2] + offset - old } else { feet[2].max(top - 0.95 + offset - old) };
                (riding || caught, z)
            };
            // Do not carry a rider into static world geometry. The preview
            // reverses instead of modeling the original crush/damage behavior.
            if lift.offset > old {
                let blocked = actors.iter().any(|(feet, velocity)| {
                    let (carried, carried_z) = motion(feet, velocity, lift.offset);
                    carried && [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dx|
                    [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dy| {
                        let point = [feet[0] + dx, feet[1] + dy, carried_z + PLAYER_HEIGHT - 1.0];
                        collision.find_point_leaf(point, first_node).ok()
                            .and_then(|leaf| collision.point_contents_in_leaf(leaf, point).ok())
                            .is_some_and(|contents| contents & CONTENTS_SOLID_MASK != 0)
                    }))
                });
                if blocked {
                    lift.offset = old;
                    lift.phase = LiftPhase::Down;
                }
            }
            for (feet, velocity) in &mut actors {
                let (carried, carried_z) = motion(feet, velocity, lift.offset);
                if carried {
                    feet[2] = carried_z;
                    velocity[2] = 0.0;
                }
            }
            let center = std::array::from_fn(|i| {
                (lift.bounds_min[i] + lift.bounds_max[i]) * 0.5 + lift.direction[i] * lift.offset
            });
            let was_moving = matches!(previous_phase, LiftPhase::Up | LiftPhase::Down);
            let moving = matches!(lift.phase, LiftPhase::Up | LiftPhase::Down);
            let moved = lift.offset != old;
            // Automatic sliding doors dispatch start on opening from Bottom and stop on closing to Bottom.
            // Triggered elevators/platforms (!lift.automatic) also dispatch start/stop at the top endpoint.
            let started_now = (previous_phase == LiftPhase::Bottom && (moving || moved))
                || (!lift.automatic && waiting && matches!(lift.phase, LiftPhase::Down));
            let stopped_now = (lift.phase == LiftPhase::Bottom && (was_moving || moved))
                || (!lift.automatic && previous_phase == LiftPhase::Up && matches!(lift.phase, LiftPhase::Waiting(_)));
            sounds.started |= started_now;
            sounds.moving |= moving;
            sounds.stopped |= stopped_now;
            if started_now {
                if let Some(path) = &lift.sounds.sound_start {
                    sounds.one_shots.push((path.clone(), center));
                }
            }
            if stopped_now {
                if let Some(path) = &lift.sounds.sound_stop {
                    sounds.one_shots.push((path.clone(), center));
                }
            }
            let loop_sound = if moving {
                lift.sounds.sound_run.as_ref()
            } else {
                lift.sounds.sound_idle.as_ref()
            };
            if let Some(path) = loop_sound {
                sounds.active_loops.push((path.clone(), center));
            }
            let door_open = match lift.phase {
                LiftPhase::Bottom => (lift.spawnflags & 1) != 0,
                _ => true,
            };
            if door_open != lift.portal_open {
                lift.portal_open = door_open;
                if let Some((a1, a2)) = lift.portal_areas {
                    self.area_portals.set_portal(a1, a2, door_open);
                }
            }
            if let Some(target) = &lift.target {
                let sf = lift.spawnflags;
                let fire_open_start = started_now && lift.phase == LiftPhase::Up && ((sf & 0x8000 != 0) || (sf & 0xf000 == 0));
                let fire_close_start = started_now && lift.phase == LiftPhase::Down && (sf & 0x4000 != 0);
                let fire_open_end = stopped_now && matches!(lift.phase, LiftPhase::Waiting(_)) && (sf & 0x2000 != 0);
                let fire_close_end = stopped_now && lift.phase == LiftPhase::Bottom && (sf & 0x1000 != 0);
                if fire_open_start || fire_close_start || fire_open_end || fire_close_end {
                    triggered_targets.push(target.clone());
                }
            }
        }
        for target in triggered_targets {
            self.trigger_targets(&target);
        }
        sounds
    }

    pub fn point_solid(&self, point: [f32; 3]) -> bool {
        (self.point_contents(point) & CONTENTS_SOLID_MASK) != 0
    }

    /// Damage an unbroken `func_breakable` along a ray, toggling any targeted `light` styles on break.
    pub fn damage_breakable_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool)> {
        if damage <= 0 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let mut best: Option<(usize, f32)> = None;
        for (idx, brk) in self.breakables.iter().enumerate() {
            if brk.broken { continue; }
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                if dir[axis].abs() < 1e-6 {
                    if start[axis] < brk.bounds_min[axis] || start[axis] > brk.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / dir[axis];
                    let mut t1 = (brk.bounds_min[axis] - start[axis]) * inv;
                    let mut t2 = (brk.bounds_max[axis] - start[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && best.is_none_or(|(_, bt)| tmin < bt) {
                best = Some((idx, tmin));
            }
        }
        let (idx, t) = best?;
        if self.trace_ray(start, dir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + dir[0] * t, start[1] + dir[1] * t, start[2] + dir[2] * t];
        let brk = &mut self.breakables[idx];
        brk.health -= damage as f32;
        let broke_now = brk.health <= 0.0;
        let center = [
            (brk.bounds_min[0] + brk.bounds_max[0]) * 0.5,
            (brk.bounds_min[1] + brk.bounds_max[1]) * 0.5,
            (brk.bounds_min[2] + brk.bounds_max[2]) * 0.5,
        ];
        let debris_count = brk.debris_count.min(16);
        let mut break_target: Option<String> = None;
        if broke_now {
            brk.broken = true;
            brk.respawn_timer = brk.respawn_time;
            self.last_break_sound = brk.sound_start.clone();
            break_target = brk.target.clone();
        }
        if broke_now && debris_count > 0 {
            let spawn_origin = if self.point_solid(center) {
                [hit_pos[0] - dir[0] * 4.0, hit_pos[1] - dir[1] * 4.0, hit_pos[2] - dir[2] * 4.0]
            } else {
                center
            };
            // ClientSpawnRandomizedModelFragments (0x100178f0) + ClientSpawnType6ModelFragment (0x100176b0).
            self.spawn_randomized_fragments(spawn_origin, debris_count, |_| DebrisKind::Debris);
        }
        if let Some(target) = break_target {
            self.trigger_targets(&target);
        }
        Some((hit_pos, broke_now))
    }

    /// Damage a shootable `func_button` (`health > 0`) along a ray (`ButtonKilledCallback` `0x1006d190`).
    pub fn damage_button_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<[f32; 3]> {
        if damage <= 0 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let mut best: Option<(usize, f32)> = None;
        for (idx, trig) in self.effect_triggers.iter().enumerate() {
            if !trig.is_button || trig.max_health <= 0.0 {
                continue;
            }
            if trig.once && trig.fired {
                continue;
            }
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                if dir[axis].abs() < 1e-6 {
                    if start[axis] < trig.bounds_min[axis] || start[axis] > trig.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / dir[axis];
                    let mut t1 = (trig.bounds_min[axis] - start[axis]) * inv;
                    let mut t2 = (trig.bounds_max[axis] - start[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && best.is_none_or(|(_, bt)| tmin < bt) {
                best = Some((idx, tmin));
            }
        }
        let (idx, t) = best?;
        if self.trace_ray(start, dir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + dir[0] * t, start[1] + dir[1] * t, start[2] + dir[2] * t];
        let now = self.rotator_time;
        let trig = &mut self.effect_triggers[idx];
        trig.health -= damage as f32;
        if trig.health <= 0.0 {
            trig.health = trig.max_health;
            if now >= trig.next_fire_time {
                if trig.once {
                    trig.fired = true;
                } else {
                    trig.next_fire_time = now + trig.wait;
                }
                let target = trig.target.clone();
                let delay = trig.delay;
                let button_lift = trig.button_lift;
                if let Some(lift_idx) = button_lift
                    && let Some(lift) = self.lifts.get_mut(lift_idx)
                    && matches!(lift.phase, LiftPhase::Bottom | LiftPhase::Down)
                {
                    lift.phase = LiftPhase::Up;
                }
                if delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target,
                        fire_time: now + delay,
                    });
                } else {
                    self.trigger_targets(&target);
                }
            }
        }
        Some(hit_pos)
    }

    /// World-space `BarrelEnd` tag origin on the active first-person viewmodel (`0x26`/`0x53`),
    /// falling back to the standard forward-and-down muzzle offset if no `BarrelEnd` bone exists.
    pub fn view_weapon_barrel_world_pos(
        &self,
        active_weapon: usize,
        eye_pos: [f32; 3],
        cam_fwd: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        fov: f32,
        aspect: f32,
        fire_elapsed: Option<f32>,
        release_elapsed: Option<f32>,
        shotgun_reload: bool,
    ) -> [f32; 3] {
        if let Some(Some(hand)) = self.hand_models.get(active_weapon)
            && let Some(view) = &hand.view
            && let Some(skel) = &view.mesh.skeleton
            && let Some(idx) = skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"BarrelEnd"))
                .or_else(|| {
                    let fallback: &[u8] = match active_weapon {
                        7 | 8 => b"Basebone2",
                        1 => b"Gun_bone2",
                        _ => return None,
                    };
                    skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(fallback))
                })
        {
            let posed_local = view_weapon_posed_matrices(view, active_weapon, fire_elapsed, release_elapsed, shotgun_reload)
                .and_then(|matrices| matrices.get(idx).map(|m| [m[12], m[13], m[14]]));
            if let Some(local) = posed_local.or_else(|| skel.positions.get(idx).copied()) {
                let vx = -local[1];
                let vy = local[0];
                let vz = local[2] + view_weapon_fov_drop(fov, aspect);
                return [
                    eye_pos[0] + cam_right[0] * vx + cam_fwd[0] * vy + cam_up[0] * vz,
                    eye_pos[1] + cam_right[1] * vx + cam_fwd[1] * vy + cam_up[1] * vz,
                    eye_pos[2] + cam_right[2] * vx + cam_fwd[2] * vy + cam_up[2] * vz,
                ];
            }
        }
        [
            eye_pos[0] + cam_fwd[0] * 14.0 - cam_up[0] * 4.0,
            eye_pos[1] + cam_fwd[1] * 14.0 - cam_up[1] * 4.0,
            eye_pos[2] + cam_fwd[2] * 14.0 - cam_up[2] * 4.0,
        ]
    }

    pub fn step_breakables(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        for brk in &mut self.breakables {
            if brk.broken && brk.respawn_time > 0.0 {
                brk.respawn_timer -= dt;
                if brk.respawn_timer <= 0.0 {
                    brk.broken = false;
                    brk.health = brk.max_health;
                    brk.respawn_timer = 0.0;
                }
            }
        }
    }

    /// Break a shootable flare surface near `hit_pos` for 20 seconds, matching
    /// `ClientTriggerSurfaceEffectAtPoint` (`0x1000ab60`).
    pub fn trigger_surface_flare_at_point(&mut self, hit_pos: [f32; 3], radius: f32, time_sec: f32) -> bool {
        if !radius.is_finite() || radius <= 0.0 || !time_sec.is_finite() {
            return false;
        }
        let max_dist_sq = (radius * 2.0) * (radius * 2.0);
        let mut hit_any = false;
        for (surf_idx, surf) in self.surfaces.iter_mut().enumerate() {
            let _ = surf_idx;
            if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                continue;
            }
            let Some(flare) = &mut surf.flare else { continue };
            if flare.no_break {
                continue;
            }
            if flare.fade_start_time > 0.0 && time_sec >= flare.fade_start_time && time_sec < flare.fade_end_time {
                continue;
            }
            let dx = flare.center[0] - hit_pos[0];
            let dy = flare.center[1] - hit_pos[1];
            let dz = flare.center[2] - hit_pos[2];
            if dx * dx + dy * dy + dz * dz < max_dist_sq {
                flare.fade_start_time = time_sec;
                flare.fade_end_time = time_sec + 20.0;
                self.lightmaps_dirty.set(true);
                hit_any = true;

                let mut pos = flare.center;
                for i in 0..3 { pos[i] += flare.normal[i] * flare.offset; }
                self.break_flashes.borrow_mut().push(BreakFlash {
                    texture_id: flare.texture_id,
                    center: pos,
                    color: flare.color,
                    scale: flare.scale,
                    start_time: time_sec,
                });
                if let Some((cfg, tex)) = &self.break_spray {
                    let seed = self.break_seed.get().wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    self.break_seed.set(seed);
                    let n = flare.normal;
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                    let f = [n[0] / len, n[1] / len, n[2] / len];
                    let mut r = [-f[1], f[0], 0.0];
                    let rl = (r[0] * r[0] + r[1] * r[1]).sqrt();
                    r = if rl < 1e-4 { [0.0, 1.0, 0.0] } else { [r[0] / rl, r[1] / rl, 0.0] };
                    let u = [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]];
                    let mut spray = ParticleSprayInstance::new(pos, 0.0, cfg.clone(), seed);
                    spray.texture_id = *tex;
                    spray.basis = Some([f, r, u]);
                    spray.dlight_start_time = Some(time_sec);
                    self.particle_sprays.borrow_mut().push(spray);
                }
            }
        }
        hit_any
    }

    /// Advance 20-second flare break/recovery fades and mark lightmaps dirty while transitioning.
    pub fn step_surface_flares(&mut self, time_sec: f32) {
        if !time_sec.is_finite() {
            return;
        }
        for surf in &mut self.surfaces {
            let Some(flare) = &mut surf.flare else { continue };
            if flare.fade_start_time <= 0.0 {
                continue;
            }
            if time_sec >= flare.fade_end_time {
                flare.fade_start_time = 0.0;
                flare.fade_end_time = 0.0;
                self.lightmaps_dirty.set(true);
            }
        }
    }

    /// Raycast against solid world geometry (BSP brushes, curved patches, lifts, and rotators),
    /// returning the first impact point if hit.
    pub fn trace_ray(&self, start: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<[f32; 3]> {
        if !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let end = [
            start[0] + dir[0] * max_dist,
            start[1] + dir[1] * max_dist,
            start[2] + dir[2] * max_dist,
        ];
        if let Ok(hit) = self.trace_world_box(start, end, [0.0; 3], [0.0; 3])
            && hit.fraction < 1.0
        {
            return Some([
                start[0] + (end[0] - start[0]) * hit.fraction,
                start[1] + (end[1] - start[1]) * hit.fraction,
                start[2] + (end[2] - start[2]) * hit.fraction,
            ]);
        }
        None
    }

    /// Returns `true` if a swept trace from `start` to `end` hits a `SURF_SKY` brush surface.
    pub fn trace_world_sky_hit(&self, start: [f32; 3], end: [f32; 3]) -> bool {
        self.collision
            .trace_world_brush_texture_info(
                start, end, [-1.0; 3], [1.0; 3], self.first_node, CONTENTS_SOLID_MASK,
            )
            .ok()
            .and_then(|(hit, tex)| {
                (hit.fraction < 1.0 && !hit.start_solid)
                    .then_some(tex)
                    .flatten()
                    .and_then(|ti| usize::try_from(ti).ok())
                    .and_then(|idx| self.sky_texture_infos.get(idx).copied())
            })
            .unwrap_or(false)
    }

    pub(super) fn resolve_spawn_feet(&self, raw: [f32; 3]) -> [f32; 3] {
        let mut feet = raw;
        for _ in 0..16 {
            if !self.box_solid(feet, PLAYER_RADIUS, PLAYER_HEIGHT) {
                break;
            }
            feet[2] += 8.0;
        }
        feet
    }

    pub fn box_contents(&self, feet: [f32; 3], radius: f32, height: f32) -> u32 {
        self.box_contents_except_rotator(feet, radius, height, None)
    }

    pub(super) fn box_contents_except_rotator(&self, feet: [f32; 3], radius: f32, height: f32, excluded: Option<usize>) -> u32 {
        let min = [feet[0] - radius, feet[1] - radius, feet[2] + 1.0];
        let max = [feet[0] + radius, feet[1] + radius, feet[2] + height - 1.0];
        let mut contents = self.collision.box_contents(min, max, self.first_node).unwrap_or(0);
        if self.patch_collision.iter().any(|patch| patch.overlaps(min, max)) {
            contents |= 1;
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let local_min = std::array::from_fn(|i| min[i] - shift[i]);
            let local_max = std::array::from_fn(|i| max[i] - shift[i]);
            if (0..3).all(|i| local_max[i] > lift.bounds_min[i] && local_min[i] < lift.bounds_max[i]) {
                contents |= self.collision.box_contents(local_min, local_max, lift.first_node).unwrap_or(0);
            }
        }
        for (index, rot) in self.rotators.iter().enumerate() {
            if excluded == Some(index) { continue; }
            contents |= rotator_box_contents(&self.collision, rot, min, max, self.rotator_time);
        }
        contents
    }

    pub fn box_solid(&self, feet: [f32; 3], radius: f32, height: f32) -> bool {
        (self.box_contents(feet, radius, height) & CONTENTS_SOLID_MASK) != 0
    }

    /// Combined preview trace; rotating boxes are conservatively enclosed in
    /// local space and generated patch facet bevels are approximate.
    pub(super) fn trace_player_box(&self, start: [f32; 3], end: [f32; 3], actors: &[[f32; 3]])
        -> Result<crate::renderer::formats::slv::BrushTrace, crate::renderer::formats::slv::SlvError>
    {
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0];
        let mut result = self.trace_world_box(start, end, min, max)?;
        for &feet in actors {
            if let Some(hit) = trace_actor_box(start, end, feet) {
                result.start_solid |= hit.start_solid;
                result.all_solid |= hit.all_solid;
                if hit.fraction < result.fraction {
                    result.fraction = hit.fraction;
                    result.normal = hit.normal;
                }
            }
        }
        Ok(result)
    }

    /// Sweep an axis-aligned box through the same approximate world geometry as players.
    pub fn trace_world_box(&self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3])
        -> Result<crate::renderer::formats::slv::BrushTrace, crate::renderer::formats::slv::SlvError>
    {
        let mut result = self.collision.trace_world_brushes(start, end, min, max, self.first_node, CONTENTS_SOLID_MASK)?;
        let mut merge = |hit: crate::renderer::formats::slv::BrushTrace| {
            result.start_solid |= hit.start_solid;
            result.all_solid |= hit.all_solid;
            if hit.fraction < result.fraction {
                result.fraction = hit.fraction;
                result.normal = hit.normal;
            }
        };
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max) {
                merge(crate::renderer::formats::slv::BrushTrace {
                    fraction: hit.fraction, normal: hit.normal, start_solid: false, all_solid: false,
                });
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let local_start = std::array::from_fn(|i| start[i] - shift[i]);
            let local_end = std::array::from_fn(|i| end[i] - shift[i]);
            merge(self.collision.trace_world_brushes(local_start, local_end, min, max, lift.first_node, CONTENTS_SOLID_MASK)?);
        }
        for rot in &self.rotators {
            let mut local_min = [f32::INFINITY; 3];
            let mut local_max = [f32::NEG_INFINITY; 3];
            for corner in 0..8 {
                let offset = std::array::from_fn(|i| if corner & (1 << i) == 0 { min[i] } else { max[i] });
                let rotated = rot.rotate_vector(offset, self.rotator_time, true);
                for i in 0..3 {
                    local_min[i] = local_min[i].min(rotated[i]);
                    local_max[i] = local_max[i].max(rotated[i]);
                }
            }
            let local_start = rot.local_point(start, self.rotator_time);
            let local_end = rot.local_point(end, self.rotator_time);
            let mut hit = self.collision.trace_world_brushes(local_start, local_end, local_min, local_max,
                rot.first_node, CONTENTS_SOLID_MASK)?;
            hit.normal = rot.rotate_vector(hit.normal, self.rotator_time, false);
            merge(hit);
        }
        Ok(result)
    }

    /// Step player physics with gravity, jumping, ladder climbing, step-up, and BSP collision (SLV Z-up).
    pub fn step_player(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        _sprint: bool,
        pitch_deg: f32,
        dt: f32,
    ) {
        let actors: Vec<_> = self.bots.iter().filter(|bot| bot.health > 0).map(|bot| bot.feet).collect();
        self.step_player_with_actors(feet, velocity, on_ground, wish_xy, jump, _sprint, pitch_deg, dt, &actors);
    }

    pub(super) fn step_player_with_actors(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        _sprint: bool,
        pitch_deg: f32,
        dt: f32,
        actors: &[[f32; 3]],
    ) {
        let on_ladder = (self.box_contents(*feet, PLAYER_RADIUS + 4.0, PLAYER_HEIGHT) & CONTENTS_LADDER) != 0;
        if on_ladder {
            velocity[0] = wish_xy[0] * 200.0;
            velocity[1] = wish_xy[1] * 200.0;
        } else {
            if jump && *on_ground {
                velocity[2] += self.movement.jump_speed;
                *on_ground = false;
            }
            if *on_ground {
                let below = [feet[0], feet[1], feet[2] - 0.25];
                let normal = self.trace_player_box(*feet, below, actors).ok()
                    .filter(|hit| !hit.all_solid && hit.fraction < 1.0 && hit.normal[2] >= 0.7)
                    .map_or([0.0, 0.0, 1.0], |hit| hit.normal);
                apply_ground_friction(velocity, normal, self.movement, dt);
            }
            let (speed, acceleration) = if *on_ground {
                (self.movement.player_speed.min(self.movement.max_speed), self.movement.acceleration)
            } else {
                (self.movement.player_speed.min(self.movement.max_air_speed), self.movement.air_acceleration)
            };
            if wish_xy[0] != 0.0 || wish_xy[1] != 0.0 {
                accelerate_horizontal(velocity, wish_xy, speed, acceleration, dt);
            }
        }

        if on_ladder {
            let moving = wish_xy[0].abs() > 0.05 || wish_xy[1].abs() > 0.05;
            if jump || (moving && pitch_deg >= -25.0) {
                velocity[2] = 220.0;
            } else if moving && pitch_deg < -25.0 {
                velocity[2] = -220.0;
            } else {
                velocity[2] = 0.0;
            }
            *on_ground = false;
        }

        // Sweep as a single vector, allowing the candidate slide solver to
        // preserve tangential velocity rather than blocking each axis in turn.
        // Keep the sampled fallback for invalid/unavailable collision data.
        // Use the same vertical inset (1.0..PLAYER_HEIGHT-1.0) as trace_player_box
        // so standing flush on a floor does not falsely trigger sideways unstuck.
        if self.trace_player_box(*feet, *feet, actors).is_ok_and(|h| h.all_solid) {
            'unstuck: for dist in [1.0f32, 2.0, 4.0] {
                for (dx, dy, dz) in [
                    (0.0, 0.0, dist),
                    (dist, 0.0, 0.0), (-dist, 0.0, 0.0), (0.0, dist, 0.0), (0.0, -dist, 0.0),
                    (dist, dist, 0.0), (-dist, dist, 0.0), (dist, -dist, 0.0), (-dist, -dist, 0.0),
                ] {
                    let cand = [feet[0] + dx, feet[1] + dy, feet[2] + dz];
                    if self.trace_player_box(cand, cand, actors).is_ok_and(|h| !h.all_solid) {
                        *feet = cand;
                        break 'unstuck;
                    }
                }
            }
        }
        let mut swept_feet = *feet;
        let mut swept_velocity = *velocity;
        let mut trace_failed = false;
        let mut trace = |start, end| match self.trace_player_box(start, end, actors) {
            Ok(hit) => hit,
            Err(_) => {
                trace_failed = true;
                crate::renderer::formats::slv::BrushTrace {
                    fraction: 0.0, normal: [0.0; 3], start_solid: true, all_solid: true,
                }
            }
        };
        let probe = [feet[0], feet[1], feet[2] - 0.25];
        let ground = trace(*feet, probe);
        let ground_plane = (ground.fraction < 1.0 && !ground.all_solid).then_some(ground.normal);
        if *on_ground && !on_ladder {
            if let Some(normal) = ground_plane.filter(|n| n[2] >= 0.7) {
                project_ground_velocity(&mut swept_velocity, normal);
                // Collision overbounce can leave a tiny separating velocity.
                // A grounded actor must not accumulate it into recurring hops.
                // Real jumps cleared on_ground above and are not affected.
                let separating = (0..3).map(|i| swept_velocity[i] * normal[i]).sum::<f32>();
                if separating > 0.0 && separating <= 10.0 {
                    for i in 0..3 { swept_velocity[i] -= separating * normal[i]; }
                }
            }
        }
        let gravity = if on_ladder || *on_ground { 0.0 } else { self.gravity };
        step_slide_candidate(&mut swept_feet, &mut swept_velocity, dt, gravity, ground_plane, &mut trace);
        let probe = [swept_feet[0], swept_feet[1], swept_feet[2] - 0.25];
        let ground = trace(swept_feet, probe);
        if !trace_failed && !ground.all_solid {
            if !jump
                && !on_ladder
                && (*on_ground || velocity[2] <= 0.0)
                && swept_velocity[2] > 0.0
            {
                if ground.fraction < 1.0 && ground.normal[2] >= 0.7 && ground.normal[2] < 0.99 {
                    project_ground_velocity(&mut swept_velocity, ground.normal);
                    if swept_velocity[2] > 0.0 {
                        // Un-project along the slope normal back to Z=0 so clearing Z
                        // does not repeatedly shrink the up-slope axis and drift sideways.
                        let speed = (swept_velocity[0] * swept_velocity[0]
                            + swept_velocity[1] * swept_velocity[1]
                            + swept_velocity[2] * swept_velocity[2])
                            .sqrt();
                        let k = -swept_velocity[2] / ground.normal[2];
                        let hx = swept_velocity[0] + k * ground.normal[0];
                        let hy = swept_velocity[1] + k * ground.normal[1];
                        let hlen = (hx * hx + hy * hy).sqrt();
                        if hlen > 1e-4 {
                            let s = speed / hlen;
                            swept_velocity = [hx * s, hy * s, 0.0];
                        } else {
                            swept_velocity[2] = 0.0;
                        }
                    }
                } else if ground.fraction >= 1.0 || ground.normal[2] >= 0.99 {
                    swept_velocity[2] = 0.0;
                }
            }
            let was_on_ground = *on_ground;
            *feet = swept_feet;
            *velocity = swept_velocity;
            let separating = swept_velocity[2] > 0.0 &&
                (0..3).map(|i| swept_velocity[i] * ground.normal[i]).sum::<f32>() > 10.0;
            *on_ground = !on_ladder && ground.fraction < 1.0 && ground.normal[2] >= 0.7 && !separating;
            if !was_on_ground && *on_ground && wish_xy == [0.0, 0.0] {
                if velocity[0].hypot(velocity[1]) <= 20.0 {
                    velocity[0] = 0.0;
                    velocity[1] = 0.0;
                } else {
                    apply_ground_friction(velocity, ground.normal, self.movement, dt);
                }
            }
            velocity[2] += gravity_trigger_velocity_delta(&self.gravity_triggers, *feet, self.gravity, dt);
            return;
        }

        const STEP_HEIGHT: f32 = 18.0;
        let solid = |pos| self.box_solid(pos, PLAYER_RADIUS, PLAYER_HEIGHT)
            || actors.iter().any(|&actor| trace_actor_box(pos, pos, actor).is_some_and(|hit| hit.all_solid));
        // Horizontal X/Y movement with step-up for stairs/ramps
        for axis in [0usize, 1usize] {
            let delta = velocity[axis] * dt;
            if delta.abs() < 1e-5 {
                continue;
            }
            // Substep horizontal movement too: a long frame must not skip
            // completely past a narrow rail or post.
            let steps = (delta.abs() / 4.0).ceil().max(1.0) as usize;
            for _ in 0..steps {
                let mut candidate = *feet;
                candidate[axis] += delta / steps as f32;
                if !solid(candidate) {
                    *feet = candidate;
                } else if *on_ground {
                    if let Some(stepped) = try_sampled_step(*feet, axis, delta / steps as f32, STEP_HEIGHT,
                        solid) {
                        *feet = stepped;
                    } else {
                        velocity[axis] = 0.0;
                        break;
                    }
                } else {
                    velocity[axis] = 0.0;
                    break;
                }
            }
        }

        // Vertical Z movement (sub-stepped so fast falls cannot tunnel or half-sink into thin bridges)
        // The airborne slide path uses average vertical velocity for displacement.
        let end_z_velocity = if on_ladder || *on_ground { velocity[2] } else { velocity[2] - self.gravity * dt };
        let dz = (velocity[2] + end_z_velocity) * 0.5 * dt;
        velocity[2] = end_z_velocity;
        let steps = (dz.abs() / 4.0).ceil().max(1.0) as usize;
        let step_dz = dz / (steps as f32);
        let mut hit_vertical = false;
        for _ in 0..steps {
            let mut vert = *feet;
            vert[2] += step_dz;
            if !solid(vert) {
                *feet = vert;
            } else {
                hit_vertical = true;
                break;
            }
        }
        if !hit_vertical {
            let ground_probe = [feet[0], feet[1], feet[2] - 2.0];
            *on_ground = velocity[2] <= 0.0 && solid(ground_probe);
        } else if velocity[2] < 0.0 {
            *on_ground = true;
            velocity[2] = 0.0;
        } else {
            velocity[2] = 0.0;
        }
        velocity[2] += gravity_trigger_velocity_delta(&self.gravity_triggers, *feet, self.gravity, dt);
    }

    /// Matches OG `CEntity::ItemDropToWorld` (`0x100646a0`): sweeps the item bounds
    /// 2000 units downward against world brushes, curved patches, lifts (doors/plats),
    /// and rotating brushes. Only moves if not start-solid and the trace hits.
    pub(super) fn drop_pickup_to_world_and_objects(
        &self,
        origin: [f32; 3],
        mins: [f32; 3],
        maxs: [f32; 3],
    ) -> [f32; 3] {
        let end = [origin[0], origin[1], origin[2] - 2000.0];
        if let Ok(hit) = self.trace_world_box(origin, end, mins, maxs)
            && !hit.start_solid
            && hit.fraction < 1.0
        {
            return [origin[0], origin[1], origin[2] - 2000.0 * hit.fraction];
        }
        origin
    }

    /// Drops an active non-pistol weapon pickup on death (`DropPlayerActiveWeaponOnDeath` `0x10116b90`,
    /// `SpawnDroppedItemEntity` `0x10118d00`) with a 45.0s despawn timer.
    pub fn drop_weapon_at(&mut self, feet: [f32; 3], weapon_idx: usize, ammo_amount: i32) {
        if weapon_idx == 0 || weapon_idx >= 9 || ammo_amount <= 0 {
            return;
        }
        let model_index = self.pickups.iter()
            .find(|p| matches!(p.kind, PickupKind::Weapon { weapon_idx: w, .. } if w == weapon_idx))
            .map(|p| p.model_index)
            .unwrap_or(usize::MAX);
        let origin = self.drop_pickup_to_world_and_objects(
            [feet[0], feet[1], feet[2] + 40.0],
            [-15.0, -15.0, -15.0],
            [15.0, 15.0, 15.0],
        );
        self.pickups.push(PickupItem {
            origin,
            yaw: 0.0,
            kind: PickupKind::Weapon { weapon_idx, ammo_amount },
            model_index,
            respawn_timer: 0.0,
            despawn_timer: Some(45.0),
            drop_to_floor: false,
            mins: [-15.0, -15.0, -15.0],
            maxs: [15.0, 15.0, 15.0],
        });
    }

    pub fn step_pickups(
        &mut self,
        feet: [f32; 3],
        health: i32,
        armor: i32,
        dt: f32,
    ) -> Vec<PickupKind> {
        let mut collected = Vec::new();
        let (mut player_health, mut player_armor) = (health, armor);
        for p in &mut self.pickups {
            if let Some(ref mut despawn) = p.despawn_timer {
                *despawn = (*despawn - dt).max(0.0);
                if *despawn <= 0.0 {
                    continue;
                }
            }
            if p.respawn_timer > 0.0 {
                p.respawn_timer = (p.respawn_timer - dt).max(0.0);
                if p.respawn_timer == 0.0 && matches!(p.kind, PickupKind::Powerup(_)) {
                    self.powerup_respawned = true;
                }
                continue;
            }
            // Match OG `CWorld::ServerWorldQueryAreaObjects` (`0x10059360`) /
            // `ServerWorldCollectAreaObjectsRecursive` (`0x10059230`) inclusive 3D AABB
            // overlap against the item's `aMins`/`aMaxs` set on spawn (`0x10064440`).
            let p_min = [
                p.origin[0] + p.mins[0],
                p.origin[1] + p.mins[1],
                p.origin[2] + p.mins[2],
            ];
            let p_max = [
                p.origin[0] + p.maxs[0],
                p.origin[1] + p.maxs[1],
                p.origin[2] + p.maxs[2],
            ];
            let overlaps = |feet: [f32; 3]| {
                let actor_min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
                let actor_max = [
                    feet[0] + PLAYER_RADIUS,
                    feet[1] + PLAYER_RADIUS,
                    feet[2] + PLAYER_HEIGHT,
                ];
                p_min[0] <= actor_max[0]
                    && actor_min[0] <= p_max[0]
                    && p_min[1] <= actor_max[1]
                    && actor_min[1] <= p_max[1]
                    && p_min[2] <= actor_max[2]
                    && actor_min[2] <= p_max[2]
            };
            let can_take = |health: i32, armor: i32| match p.kind {
                    PickupKind::Health { overheal, .. } => {
                        let cap = if overheal { 200 } else { 100 };
                        health < cap
                    }
                    PickupKind::Armor { max_armor, .. } => armor < max_armor,
                    PickupKind::Weapon { .. } | PickupKind::Ammo { .. } | PickupKind::Powerup(_) | PickupKind::Medipack => true,
                };
            if overlaps(feet) && can_take(player_health, player_armor) {
                match p.kind {
                    PickupKind::Health { amount, overheal } => player_health = (player_health + amount).min(if overheal { 200 } else { 100 }),
                    PickupKind::Armor { amount, max_armor } => player_armor = (player_armor + amount).min(max_armor),
                    _ => {}
                }
                if p.despawn_timer.is_some() {
                    p.despawn_timer = Some(0.0);
                } else {
                    p.respawn_timer = p.kind.respawn_delay();
                }
                collected.push(p.kind);
            } else if let Some(bot) = self.bots.iter_mut().find(|bot|
                bot.health > 0 && overlaps(bot.feet) && can_take(bot.health, bot.armor)) {
                bot.take_pickup(p.kind);
                if p.despawn_timer.is_some() {
                    p.despawn_timer = Some(0.0);
                } else {
                    p.respawn_timer = p.kind.respawn_delay();
                }
            }
        }
        self.pickups.retain(|p| !matches!(p.despawn_timer, Some(t) if t <= 0.0));
        collected
    }

    pub fn player_overlaps(&self, feet: [f32; 3], b_min: [f32; 3], b_max: [f32; 3]) -> bool {
        let p_min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
        let p_max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT];
        p_min[0] <= b_max[0]
            && p_max[0] >= b_min[0]
            && p_min[1] <= b_max[1]
            && p_max[1] >= b_min[1]
            && p_min[2] <= b_max[2]
            && p_max[2] >= b_min[2]
    }

    pub fn check_teleport(&self, feet: [f32; 3]) -> Option<&TeleportTrigger> {
        self.teleports
            .iter()
            .find(|tp| self.player_overlaps(feet, tp.bounds_min, tp.bounds_max))
    }

    /// Segment-vs-expanded-AABB test for projectiles entering `trigger_teleport`
    /// (`TeleportEntityToTarget` `0x1006b420`), preventing fast projectiles from
    /// tunneling through thin teleport brushes.
    pub fn check_teleport_segment(
        &self,
        start: [f32; 3],
        end: [f32; 3],
        half_extent: f32,
    ) -> Option<&TeleportTrigger> {
        let dir = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
        self.teleports.iter().find(|tp| {
            let mut tmin = 0.0f32;
            let mut tmax = 1.0f32;
            for i in 0..3 {
                let bmin = tp.bounds_min[i] - half_extent;
                let bmax = tp.bounds_max[i] + half_extent;
                if dir[i].abs() < 1e-6 {
                    if start[i] < bmin || start[i] > bmax {
                        return false;
                    }
                } else {
                    let inv = 1.0 / dir[i];
                    let mut t1 = (bmin - start[i]) * inv;
                    let mut t2 = (bmax - start[i]) * inv;
                    if t1 > t2 {
                        std::mem::swap(&mut t1, &mut t2);
                    }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        return false;
                    }
                }
            }
            true
        })
    }

    pub fn check_jumppad(&self, feet: [f32; 3]) -> Option<&JumpPadTrigger> {
        self.jumppads
            .iter()
            .find(|jp| self.player_overlaps(feet, jp.bounds_min, jp.bounds_max))
    }

    pub fn check_hurt(&self, feet: [f32; 3]) -> Option<(i32, f32)> {
        if let Some(hurt) = self
            .hurts
            .iter()
            .find(|h| h.active && self.player_overlaps(feet, h.bounds_min, h.bounds_max))
        {
            return Some((hurt.damage, hurt.interval));
        }
        let contents = self.box_contents(feet, PLAYER_RADIUS, PLAYER_HEIGHT);
        if (contents & CONTENTS_LAVA) != 0 {
            return Some((30, 0.5));
        }
        if (contents & CONTENTS_SLIME) != 0 {
            return Some((10, 0.5));
        }
        None
    }

    /// Computes CTF flag placement, rotation, first-person visibility, and dynamic light
    /// matching `CSFlagObject::InitializeFlagOnSpawn` (0x10064df0),
    /// `ClientEmitPlayerFlagTrailEffects` (0x1000efe0), and
    /// `CCObject::QueueClientFrameMediaObject` (0x1000f210).
    pub fn ctf_flag_visuals(&self, ctf: &crate::engine::ctf::CtfMatch, time_sec: f32) -> [CtfFlagVisual; 2] {
        use crate::engine::ctf::{FlagState, Team};
        [Team::Blue, Team::Red].map(|team| {
            let idx = team.index();
            let dlight_color = if team == Team::Blue { [0.2, 0.2, 1.0] } else { [1.0, 0.2, 0.2] };
            let dlight_radius = 200.0 + ((time_sec * 60.0).max(0.0) as u32 & 0x1f) as f32;
            match ctf.flags[idx] {
                FlagState::Home => CtfFlagVisual {
                    origin: ctf.bases[idx],
                    yaw: (time_sec * -130.0).rem_euclid(360.0),
                    visible_in_first_person: true,
                    dlight: None,
                },
                FlagState::Dropped { position, .. } => CtfFlagVisual {
                    origin: position,
                    yaw: (time_sec * -130.0).rem_euclid(360.0),
                    visible_in_first_person: true,
                    dlight: None,
                },
                FlagState::Carried { actor, last_position, .. } => {
                    if actor == 0 {
                        CtfFlagVisual {
                            origin: last_position,
                            yaw: 0.0,
                            visible_in_first_person: false,
                            dlight: Some((
                                [last_position[0], last_position[1], last_position[2] + 25.0],
                                dlight_radius,
                                dlight_color,
                            )),
                        }
                    } else if let Some(bot) = self.bots.get(actor - 1) {
                        let rad = bot.yaw.to_radians();
                        CtfFlagVisual {
                            origin: [
                                bot.feet[0] - rad.cos() * 10.0,
                                bot.feet[1] - rad.sin() * 10.0,
                                bot.feet[2] + 16.0,
                            ],
                            yaw: (bot.yaw + 45.0).rem_euclid(360.0),
                            visible_in_first_person: true,
                            dlight: Some((
                                [bot.feet[0], bot.feet[1], bot.feet[2] + 25.0],
                                dlight_radius,
                                dlight_color,
                            )),
                        }
                    } else {
                        CtfFlagVisual {
                            origin: last_position,
                            yaw: 0.0,
                            visible_in_first_person: true,
                            dlight: Some((
                                [last_position[0], last_position[1], last_position[2] + 25.0],
                                dlight_radius,
                                dlight_color,
                            )),
                        }
                    }
                }
            }
        })
    }

}
