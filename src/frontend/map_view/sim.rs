use std::os::raw::c_int;
use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;

use super::gl::*;
use super::types::*;
use super::*;
use super::loader::*;
#[cfg(test)]
pub(super) use super::sim_bots::*;

/// Result of a unified `ServerFireHitscanAndSpawnImpact` (`0x1011b060`) closest-hit trace.
#[derive(Clone, Copy, Debug)]
pub struct HitscanHit {
    pub pos: [f32; 3],
    pub blood: bool,
    pub oil: bool,
    pub hit_actor: bool,
    pub broke_now: bool,
    pub hit_unbroken_breakable: bool,
}

/// Closest-point squared distance from `origin` to axis-aligned box `[mins, maxs]`
/// (`ApplyRadiusDamageToEntities` `0x10113e50`). Returns `(center, closest_point, dist_sq)`.
pub(super) fn aabb_closest_point(origin: [f32; 3], mins: [f32; 3], maxs: [f32; 3]) -> ([f32; 3], [f32; 3], f32) {
    let mut center = [0.0f32; 3];
    let mut closest = [0.0f32; 3];
    let mut dist_sq = 0.0f32;
    for axis in 0..3 {
        center[axis] = (mins[axis] + maxs[axis]) * 0.5;
        closest[axis] = origin[axis].clamp(mins[axis], maxs[axis]);
        let d = origin[axis] - closest[axis];
        dist_sq += d * d;
    }
    (center, closest, dist_sq)
}

pub(super) fn aabb_closest_point_dist_sq(origin: [f32; 3], mins: [f32; 3], maxs: [f32; 3]) -> ([f32; 3], f32) {
    let (center, _, dist_sq) = aabb_closest_point(origin, mins, maxs);
    (center, dist_sq)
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
            crate::frontend::gl_backend::has_extension("GL_EXT_texture_filter_anisotropic")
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
                    let has_mips = {
                        let mut mip1_w: c_int = 0;
                        glGetTexLevelParameteriv(GL_TEXTURE_2D, 1, 0x1000, &mut mip1_w);
                        mip1_w > 0
                    };
                    if has_mips { min_filter } else { mag_filter }
                };
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, effective_min);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, mag_filter);
                if supports_aniso {
                    glTexParameterf(
                        GL_TEXTURE_2D,
                        GL_TEXTURE_MAX_ANISOTROPY_EXT,
                        if is_procedural { 1.0 } else { aniso },
                    );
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

    /// Dedicated play starts at server time 1.1 with 0.3 s of rotation.
    /// Hold the pose between simulation steps, including paused renders.
    fn set_brush_server_time(&mut self, server_time: f32) {
        for rot in &mut self.rotators {
            rot.simulation_time = Some((server_time - 0.8).max(0.));
        }
    }

    /// Approximate player touch dispatch and moving-brush contact. Returns
    /// damage for an unresolved push, rate-limited independently of hazards.
    pub fn step_rotators(&mut self, feet: &mut [f32; 3], dt: f32) -> i32 {
        if !dt.is_finite() || dt <= 0.0 { return 0; }
        self.step_rotators_og_triggers(*feet);
        self.step_rotators_og_motion(feet, dt)
    }

    /// OG frame-order trigger pass for `rotator_triggers` / `pending_triggers` / `effect_triggers`
    /// (runs after player movement, matching `TriggerEntityAreaTouches`).
    pub fn step_rotators_og_triggers(&mut self, feet: [f32; 3]) {
        let actor_in_box = |p: [f32; 3], bmin: [f32; 3], bmax: [f32; 3]| {
            (0..2).all(|i| p[i] + PLAYER_RADIUS >= bmin[i] && p[i] - PLAYER_RADIUS <= bmax[i])
                && p[2] + PLAYER_HEIGHT >= bmin[2]
                && p[2] <= bmax[2]
        };
        let any_actor_in_box = |bmin: [f32; 3], bmax: [f32; 3]| {
            actor_in_box(feet, bmin, bmax)
                || self.bots.iter().any(|b| b.health > 0 && actor_in_box(b.feet, bmin, bmax))
        };
        for trigger in &mut self.rotator_triggers {
            let inside = any_actor_in_box(trigger.bounds_min, trigger.bounds_max);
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
            let inside = any_actor_in_box(trigger.bounds_min, trigger.bounds_max);
            // Match OG `trigger_multiple` touch semantics: any alive actor (player or bot)
            // inside the trigger volume fires it whenever the `wait` cooldown has elapsed.
            let ready = if trigger.once {
                !trigger.fired
            } else {
                !trigger.inside || trigger.wait > 0.0
            };
            if inside && ready && now >= trigger.next_fire_time {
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
    }

    /// OG frame-order motion pass for rotators, corpses, and gravity controls
    /// (runs before player movement).
    pub fn step_rotators_og_motion(&mut self, feet: &mut [f32; 3], dt: f32) -> i32 {
        if !dt.is_finite() || dt <= 0.0 { return 0; }
        let now_corpse = self.rotator_time;
        self.player_corpses.retain(|c| now_corpse < c.despawn_time);
        self.step_player_corpses(dt);
        update_gravity_controls(&mut self.gravity_controls, &mut self.gravity_triggers, *feet);
        self.rotator_damage_cooldown = (self.rotator_damage_cooldown - dt).max(0.0);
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
                    let previous = (rot.simulation_time.unwrap_or(time) - dt).max(rot.changed_at);
                    (false, rot.angle_at(previous), rot.angle(time))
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
                    rot.changed_at = rot.simulation_time.unwrap_or(time);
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

fn player_effective_nomipmaps(
    default_effector: &[u8],
    team_game: bool,
    team: Option<&[u8]>,
    scripts: Option<&EffectorScriptIndex>,
) -> bool {
    let color = match (team_game, team) {
        (true, Some(b"1")) => Some("blue"),
        (true, Some(b"2")) => Some("red"),
        _ => None,
    };
    if let Some(color) = color
        && let Ok(default) = std::str::from_utf8(default_effector)
        && let Some((model, _)) = default.rsplit_once('_')
    {
        let candidate = format!("{model}_{color}0");
        if scripts.and_then(|s| s.get(&candidate)).is_some() {
            return effector_has_nomipmaps(candidate.as_bytes(), scripts);
        }
    }
    effector_has_nomipmaps(default_effector, scripts)
}

pub(super) fn load_player_model_for_team_layered<F>(
    layers: &crate::engine::custom_maps::DataLayers,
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
    let smd_path = layers.find_relative_file_ci(&["models", "players", &filename])?;
    let meta = std::fs::metadata(&smd_path).ok()?;
    let cache_key = (
        smd_path.clone(),
        meta.len(),
        meta.modified().ok(),
        layers.roots.clone(),
    );
    type ModelTemplate = (
        crate::renderer::formats::smd::SmdModelData,
        Vec<crate::renderer::formats::sma::Action>,
        Option<usize>,
        Vec<Option<usize>>,
        bool,
    );
    type ModelCache = std::collections::HashMap<
        (std::path::PathBuf, u64, Option<std::time::SystemTime>, Vec<std::path::PathBuf>),
        std::sync::Arc<ModelTemplate>,
    >;
    static MODEL_CACHE: std::sync::OnceLock<std::sync::Mutex<ModelCache>> =
        std::sync::OnceLock::new();
    let cache = MODEL_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let template = if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(&cache_key)
    {
        std::sync::Arc::clone(hit)
    } else {
        let bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let weapon_bone = mesh.skeleton.as_ref()
            .and_then(|s| player_weapon_bone_layered(layers, model, &s.bone_names));
        let mut vertex_group = vec![None; mesh.vertices.len()];
        if let Some(skel) = mesh.skeleton.as_ref() {
            let bone_groups = player_alias_groups_layered(layers, model, &skel.bone_names);
            let vg_len = vertex_group.len();
            for (bone_idx, &(start, count)) in skel.vertex_ranges.iter().enumerate() {
                let group = bone_groups.get(bone_idx).copied().flatten();
                if group.is_some() {
                    let start = start.min(vg_len);
                    let end = start.saturating_add(count).min(vg_len);
                    for slot in &mut vertex_group[start..end] {
                        *slot = group;
                    }
                }
            }
        }
        let is_robotic = is_robotic_player_model(model);
        let actions = player_animation_actions_layered(layers, model);
        let arc = std::sync::Arc::new((mesh, actions, weapon_bone, vertex_group, is_robotic));
        if let Ok(mut guard) = cache.lock() {
            guard.insert(cache_key, std::sync::Arc::clone(&arc));
        }
        arc
    };
    let (mesh, actions, weapon_bone, vertex_group, is_robotic) = (*template).clone();
    let cull_mode = scripts.and_then(|index| index.get(std::str::from_utf8(&mesh.default_effector).ok()?))
        .and_then(|tokens| super::loader_materials::effector_cull_mode(tokens)).unwrap_or(2);
    let texture_id = player_team_texture_name(&mesh.default_effector, team_game, team, scripts)
        .and_then(|name| upload_texture(&name))
        .filter(|&id| id != 0)
        .or_else(|| resolve_smd_texture_name(&mesh.default_effector, scripts)
            .and_then(|name| upload_texture(&name)))
        .unwrap_or(0);
    Some((
        LoadedBotModel {
            model: LoadedPickupModel { mesh, texture_id, lighting_diffuse: true, cull_mode },
            actions,
            weapon_bone,
            vertex_group,
            is_robotic,
        },
        texture_id,
    ))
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
        upload_texture: F,
    ) -> bool
    where
        F: FnMut(&[u8]) -> Option<u32>,
    {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.load_local_player_model_with_layers(&layers, model, team_game, team, upload_texture)
    }

    pub fn load_local_player_model_with_layers<F>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        model: &[u8],
        team_game: bool,
        team: Option<&[u8]>,
        mut upload_texture: F,
    ) -> bool
    where
        F: FnMut(&[u8]) -> Option<u32>,
    {
        let scripts = EffectorScriptIndex::scan_directories(&layers.roots).ok();
        let Some((loaded_model, texture_id)) = load_player_model_for_team_layered(
            layers,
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
            if player_effective_nomipmaps(&loaded_model.model.mesh.default_effector, team_game, team, scripts.as_ref())
                && !self.no_mipmaps_textures.contains(&texture_id)
            {
                self.no_mipmaps_textures.push(texture_id);
            }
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
        upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.spawn_bot_previews_with_layers(&layers, roster, team_game, upload_texture)
    }

    pub fn spawn_bot_previews_with_layers<F>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        mut upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        self.bots.clear();
        self.bot_models.clear();
        self.bot_patrol_graph.clear();
        self.bot_refpoint_clusters.clear();
        self.reload_navigation(layers, true);
        self.append_bots(layers, roster, team_game, &mut upload_texture)
    }

    pub fn spawn_bots_og_rules<F>(
        &mut self,
        data: &Path,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        use_team_spawns: bool,
        upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.spawn_bots_og_rules_with_layers(&layers, roster, team_game, use_team_spawns, upload_texture)
    }

    pub fn spawn_bots_og_rules_with_layers<F>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        use_team_spawns: bool,
        mut upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        self.bots.clear();
        self.bot_models.clear();
        self.bot_patrol_graph.clear();
        self.bot_refpoint_clusters.clear();
        self.reload_navigation(layers, true);
        self.append_bots_with_selection(
            layers,
            roster,
            team_game,
            BotSpawnSelection::OgRules { use_team_spawns },
            &mut upload_texture,
        )
    }

    pub(crate) fn reload_navigation(&mut self, layers: &crate::engine::custom_maps::DataLayers, frames: bool) -> usize {
        let nav_stem = format!("{}_rmp", self.name);
        let Some((nav_path, nav_len, nav_mtime, nav_bytes)) =
            read_map_or_7z_ci_layered_arc(layers, "BotMaps", &nav_stem)
        else {
            return 0;
        };
        type NavCacheVal = (
            Vec<crate::engine::bot_logic::PatrolPoint>,
            Vec<crate::engine::bot_logic::RefPointCluster>,
        );
        type NavCacheMap = std::collections::HashMap<
            (std::path::PathBuf, u64, Option<std::time::SystemTime>, bool),
            std::sync::Arc<NavCacheVal>,
        >;
        static NAV_CACHE: std::sync::OnceLock<std::sync::Mutex<NavCacheMap>> =
            std::sync::OnceLock::new();
        let key = (nav_path, nav_len, nav_mtime, frames);
        let cache = NAV_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        let parsed = if let Ok(guard) = cache.lock()
            && let Some(hit) = guard.get(&key)
        {
            std::sync::Arc::clone(hit)
        } else {
            let Some((graph, clusters)) =
                crate::engine::bot_logic::patrol_graph_and_clusters_with_frames(&nav_bytes, frames)
                    .filter(|(g, _)| !g.is_empty())
            else {
                return 0;
            };
            let arc = std::sync::Arc::new((graph, clusters));
            if let Ok(mut guard) = cache.lock() {
                guard.insert(key, std::sync::Arc::clone(&arc));
            }
            arc
        };
        self.bot_patrol_graph = parsed.0.clone();
        self.bot_refpoint_clusters = parsed.1.clone();
        for bot in &mut self.bots {
            bot.patrol_index = 0;
            bot.patrol_target = None;
            bot.patrol_previous = None;
        }
        self.refresh_navigation();
        self.bot_patrol_graph.len()
    }

    pub(crate) fn refresh_navigation(&mut self) {
        // Wire live teleport triggers directly as directed waypoint edges so bots deliberately
        // route through teleporters, and cross-check active trigger_hurt volumes.
        if !self.bot_patrol_graph.is_empty() {
            let graph = &mut self.bot_patrol_graph;
            let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
            };
            for tp in &self.teleports {
                let Some(dest_idx) = graph
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist_sq(a.origin, tp.dest_origin).total_cmp(&dist_sq(b.origin, tp.dest_origin)))
                    .map(|(i, _)| i)
                else {
                    continue;
                };
                let margin = 48.0;
                for i in 0..graph.len() {
                    let p = graph[i].origin;
                    let in_tp = (0..3).all(|axis| {
                        p[axis] >= tp.bounds_min[axis] - margin && p[axis] <= tp.bounds_max[axis] + margin
                    });
                    if in_tp && i != dest_idx && !graph[i].neighbors.contains(&dest_idx) {
                        graph[i].has_teleport = true;
                        graph[i].neighbors.push(dest_idx);
                    }
                }
            }
            for jp in &self.jumppads {
                if jp.continuous_push {
                    continue;
                }
                let center = [
                    (jp.bounds_min[0] + jp.bounds_max[0]) * 0.5,
                    (jp.bounds_min[1] + jp.bounds_max[1]) * 0.5,
                    (jp.bounds_min[2] + jp.bounds_max[2]) * 0.5,
                ];
                let g = self.gravity.max(100.0);
                // Sample ballistic landing estimate after the ascending leg (`t = max(0.5, 1.5 * vz / g)`).
                let t = (1.5 * jp.velocity[2].max(0.0) / g).max(0.5);
                let land = [
                    center[0] + jp.velocity[0] * t,
                    center[1] + jp.velocity[1] * t,
                    center[2] + jp.velocity[2] * t - 0.5 * g * t * t,
                ];
                let Some(dest_idx) = graph
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist_sq(a.origin, land).total_cmp(&dist_sq(b.origin, land)))
                    .map(|(i, _)| i)
                else {
                    continue;
                };
                let margin = 48.0;
                for i in 0..graph.len() {
                    let p = graph[i].origin;
                    let in_jp = (0..3).all(|axis| {
                        p[axis] >= jp.bounds_min[axis] - margin && p[axis] <= jp.bounds_max[axis] + margin
                    });
                    if in_jp && i != dest_idx && !graph[i].neighbors.contains(&dest_idx) {
                        graph[i].has_jumppad = true;
                        graph[i].neighbors.push(dest_idx);
                    }
                }
            }
            for pt in graph.iter_mut() {
                if !pt.has_trigger_hurt {
                    pt.has_trigger_hurt = self.hurts.iter().any(|h| {
                        h.active && h.damage > 0 && (0..3).all(|a| {
                            pt.origin[a] >= h.bounds_min[a] && pt.origin[a] <= h.bounds_max[a]
                        })
                    });
                }
            }
        }
    }

    pub(crate) fn remove_local_bot(&mut self, index: usize) {
        self.bots.remove(index);
        self.bot_models.remove(index);
        for corpse in &mut self.player_corpses {
            corpse.bot_model_index = corpse.bot_model_index.and_then(|i|
                if i == index { None } else { Some(i - usize::from(i > index)) });
        }
    }

    pub(crate) fn load_lab_actor(&mut self, layers: &crate::engine::custom_maps::DataLayers,
        entry: &crate::engine::bot_logic::BotRosterEntry,
        mut upload: impl FnMut(&[u8]) -> Option<u32>) -> Option<super::LabActor> {
        let count = self.bots.len();
        for warning in self.append_bots_with_selection(layers, std::slice::from_ref(entry),
            false, BotSpawnSelection::Lab, &mut upload) {
            eprintln!("EffectLab: {warning}");
        }
        (self.bots.len() > count).then(|| self.detach_lab_actor())
    }

    pub(crate) fn append_bots(&mut self, layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry], team_game: bool,
        mut upload_texture: impl FnMut(&[u8]) -> Option<u32>) -> Vec<String> {
        self.append_bots_with_selection(
            layers,
            roster,
            team_game,
            BotSpawnSelection::PreviewFurthestFromPlayer,
            &mut upload_texture,
        )
    }

    fn append_bots_with_selection(&mut self, layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry], team_game: bool,
        selection: BotSpawnSelection,
        mut upload_texture: impl FnMut(&[u8]) -> Option<u32>) -> Vec<String> {
        let scripts = EffectorScriptIndex::scan_directories(&layers.roots).ok();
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
        let mut team_used_counts: [Vec<u32>; 2] = [
            vec![0; self.og_team_spawns[0].len()],
            vec![0; self.og_team_spawns[1].len()],
        ];
        let mut spawn_rng: u32 = self.rotator_time.to_bits() ^ 0x1011_46c0;
        let occupied_og = |p: [f32; 3], used: &[[f32; 3]]| {
            // Exact OG `CheckSpawnPointOccupied` (`0x10114600`, `0x10188af0` bounds `[-15,-15,0]..[15,15,64]`
            // vs actor hull `[-16,-16,0]..[16,16,64]`).
            used.iter().any(|other| {
                (p[0] - other[0]).abs() < 31.0
                    && (p[1] - other[1]).abs() < 31.0
                    && p[2] < other[2] + 64.0
                    && p[2] + 64.0 > other[2]
            })
        };
        let mut warnings = Vec::new();
        let mut used: Vec<_> = self.bots.iter().map(|b| b.feet).collect();
        for entry in roster {
            let index = used.len();
            let spawn: Option<([f32; 3], f32)> = match selection {
                BotSpawnSelection::Lab => Some((self.spawn_pos, 270.0)),
                BotSpawnSelection::PreviewFurthestFromPlayer => {
                    let preferred = if team_game {
                        match entry.option(b"t") { Some(b"1") => Some(0), Some(b"2") => Some(1), _ => None }
                    } else { None };
                    let available = |p: &[f32; 3]| used.iter().all(|other: &[f32; 3]|
                        (0..3).map(|i| (p[i] - other[i]).powi(2)).sum::<f32>() > 32.0 * 32.0);
                    preferred.and_then(|team| self.team_spawns[team].iter()
                        .find(|(p, _)| available(p) && (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>() > 32.0 * 32.0))
                        .or_else(|| distinct.iter().find(|(p, _)| available(p)))
                        .copied()
                }
                BotSpawnSelection::OgRules { use_team_spawns } => {
                    let team_choice = if use_team_spawns {
                        let ti = match entry.option(b"t") {
                            Some(b"1") => Some(0),
                            Some(b"2") => Some(1),
                            _ => None,
                        };
                        ti.filter(|&t| !self.og_team_spawns[t].is_empty()).map(|t| {
                            let list = &self.og_team_spawns[t];
                            let counts = &mut team_used_counts[t];
                            // Exact OG `CtfSelectTeamSpawnPoint` (`0x10006a80`): first never-used
                            // spawn (`flStyle == 0`), else least-recently-used unoccupied, else `[0]`.
                            let pick = counts
                                .iter()
                                .position(|&c| c == 0)
                                .or_else(|| {
                                    list.iter()
                                        .enumerate()
                                        .filter(|(_, (p, _))| !occupied_og(*p, &used))
                                        .min_by_key(|(i, _)| counts[*i])
                                        .map(|(i, _)| i)
                                })
                                .unwrap_or(0);
                            counts[pick] = counts[pick].saturating_add(1);
                            list[pick]
                        })
                    } else {
                        None
                    };
                    team_choice.or_else(|| {
                        if !self.og_dm_spawns.is_empty() {
                            // Exact 2-pass OG DM spawn selection:
                            // 1) `SpawnBotFromConsoleCommand` (`0x101424a0:721`) calls
                            //    `SelectFallbackPlayerSpawnPoint(1)` (`0x101146c0`).
                            let cands1: Vec<([f32; 3], f32)> = self
                                .og_dm_spawns
                                .iter()
                                .copied()
                                .filter(|&(p, _)| !occupied_og(p, &used))
                                .take(128)
                                .collect();
                            let first = if !cands1.is_empty() {
                                let pick = (super::types::lcg_rand_i32(&mut spawn_rng) as usize) % cands1.len();
                                cands1[pick]
                            } else {
                                self.og_dm_spawns[0]
                            };
                            // 2) `RespawnClientEntity` (`0x10117a80`) sets `ps->aStats[0] = 100`
                            //    and calls `SelectFallbackPlayerSpawnPoint(1)` BEFORE
                            //    `pfnUnlinkFromWorld`, so `CheckSpawnPointOccupied` (`0x10114600`)
                            //    excludes the bot's own Pass 1 spawn `first.0`.
                            let cands2: Vec<([f32; 3], f32)> = self
                                .og_dm_spawns
                                .iter()
                                .copied()
                                .filter(|&(p, _)| {
                                    !occupied_og(p, &used)
                                        && !occupied_og(p, std::slice::from_ref(&first.0))
                                })
                                .take(128)
                                .collect();
                            if !cands2.is_empty() {
                                let pick = (super::types::lcg_rand_i32(&mut spawn_rng) as usize) % cands2.len();
                                Some(cands2[pick])
                            } else {
                                Some(first)
                            }
                        } else {
                            self.bot_spawns.first().copied().or(Some((self.spawn_pos, self.spawn_yaw)))
                        }
                    })
                }
            };
            let Some((feet, yaw)) = spawn else {
                warnings.push(format!("No distinct spawn for bot {}", String::from_utf8_lossy(&entry.logic)));
                continue;
            };
            let safe_name = |v: &[u8]| !v.is_empty() && v.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
            if !safe_name(&entry.logic) {
                warnings.push("Invalid bot logic name".to_string());
                continue;
            }
            let logic_stem = String::from_utf8_lossy(&entry.logic);
            let logic_name = format!("{logic_stem}.map");
            let ini_name = format!("{logic_stem}.ini");
            let Some((script_path, script_len, script_mtime, script_bytes)) =
                read_map_or_7z_ci_layered_arc(layers, "Scripts", &logic_stem)
            else {
                warnings.push(format!("Cannot load bot logic {logic_name}"));
                continue;
            };
            let ini_sig = layers
                .roots
                .iter()
                .find_map(|root| find_relative_file_ci(root, &["Scripts", &ini_name]))
                .and_then(|p| {
                    let meta = std::fs::metadata(&p).ok()?;
                    Some((p, meta.len(), meta.modified().ok()))
                });
            type ScriptCacheVal = (
                Vec<crate::engine::bot_logic::LogicEntity>,
                crate::engine::bot_logic::BotIdealProfile,
                crate::engine::bot_logic::BotSayBank,
            );
            type ScriptCacheKey = (
                std::path::PathBuf,
                u64,
                Option<std::time::SystemTime>,
                Option<(std::path::PathBuf, u64, Option<std::time::SystemTime>)>,
            );
            static SCRIPT_CACHE: std::sync::OnceLock<
                std::sync::Mutex<std::collections::HashMap<ScriptCacheKey, std::sync::Arc<ScriptCacheVal>>>,
            > = std::sync::OnceLock::new();
            let s_key = (script_path, script_len, script_mtime, ini_sig.clone());
            let s_cache = SCRIPT_CACHE
                .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
            let script_data = if let Ok(guard) = s_cache.lock()
                && let Some(hit) = guard.get(&s_key)
            {
                std::sync::Arc::clone(hit)
            } else {
                let Ok(logic) = crate::engine::bot_logic::parse(&script_bytes) else {
                    warnings.push(format!("Cannot load bot logic {logic_name}"));
                    continue;
                };
                let ideal_profile = crate::engine::bot_logic::BotIdealProfile::from_entities(&logic);
                let say_bank = ini_sig
                    .as_ref()
                    .and_then(|(p, _, _)| std::fs::read(p).ok())
                    .map(|bytes| crate::engine::bot_logic::BotSayBank::parse_ini(&bytes))
                    .unwrap_or_default();
                let arc = std::sync::Arc::new((logic, ideal_profile, say_bank));
                if let Ok(mut guard) = s_cache.lock() {
                    guard.insert(s_key, std::sync::Arc::clone(&arc));
                }
                arc
            };
            let model = entry.option(b"m").unwrap_or(&entry.logic);
            let loaded = load_player_model_for_team_layered(
                layers,
                model,
                team_game,
                entry.option(b"t"),
                scripts.as_ref(),
                &mut upload_texture,
            ).or_else(|| {
                // OG still spawns bots whose script name (e.g. `Mario`, `Gregor`) has no matching
                // `models/players/<name>.smd` when `m=` is omitted, falling back to `soldier`.
                load_player_model_for_team_layered(
                    layers,
                    b"soldier",
                    team_game,
                    entry.option(b"t"),
                    scripts.as_ref(),
                    &mut upload_texture,
                )
            });
            let Some((loaded_model, texture_id)) = loaded else {
                warnings.push(format!("Cannot load bot model {}", String::from_utf8_lossy(model)));
                continue;
            };
            if texture_id != 0 && !self.owned_textures.contains(&texture_id) { self.owned_textures.push(texture_id); }
            if texture_id != 0
                && player_effective_nomipmaps(
                    &loaded_model.model.mesh.default_effector,
                    team_game,
                    entry.option(b"t"),
                    scripts.as_ref(),
                )
                && !self.no_mipmaps_textures.contains(&texture_id)
            {
                self.no_mipmaps_textures.push(texture_id);
            }
            self.bot_models.push(Some(loaded_model));
            let (logic, ideal_profile, say_bank) = (*script_data).clone();
            let spawn_time = self.rotator_time;
            let bname = String::from_utf8_lossy(entry.option(b"n").unwrap_or(&entry.logic));
            let blogic = String::from_utf8_lossy(&entry.logic);
            let bteam = entry.option(b"t").and_then(|v| std::str::from_utf8(v).ok()).unwrap_or("0");
            let bskill = entry.option(b"s").and_then(|v| std::str::from_utf8(v).ok()).unwrap_or("0");
            crate::frontend::log_line(&format!(
                "[AI_SPAWN] bot={} name={bname} logic={blogic} team={bteam} skill={bskill} pos=({:.0},{:.0},{:.0})",
                self.bots.len(), feet[0], feet[1], feet[2]
            ));
            self.bots.push(BotActor { roster: entry.clone(), logic, ideal_profile, feet, yaw, health: 100, armor: 0,
                knockback_time: 0.,
                landing_time: 0.,
                owned_weapons: [true, false, false, false, false, false, false, false, false],
                ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0], frags: 0, deaths: 0,
                respawn_timer: 0.0, velocity: [0.0; 3], on_ground: false, partial_ground: false, fire_cooldown: 0.5, fire_burst_elapsed: 0.0, fire_pause_remaining: 0.0, fire_animation_remaining: 0.0, aiming: false, aim_pitch: 0.0, switch_animation_remaining: 0.0, reload_sound_timer: None, hyperblaster_stop_timer: None,
                active_weapon: 0, crouching: false, pain_animation_remaining: 0.0, anim: PlayerAnimState::new(0, yaw), death_variant: 0, death_raw_health: 0,
                pending_voice: None, gibbed_now: false, gibbed: false, drop_weapon_pending: false,
                water_level: 0, air_timer: 20.0, drown_tick_timer: 0.0, underwater_sound_timer: 0.0,
                step_sound_cooldown: 0.0, bob_cycle: 0.0, pain_voice_cooldown: 0.0,
                patrol_index: index, stuck_time: 0.0,
                patrol_target: None, patrol_previous: None, patrol_turn: index,
                dom_recent_points: [None; 3], dom_recent_cursor: 0, dom_active_point: None,
                dom_last_failed_point: None,
                last_enemy_pos: None, last_enemy_lost_time: 0.0,
                ctf_defend_returning: false, ctf_defend_timer: 0.0,
                ctf_carrier_defend_target: None,
                item_states: std::collections::HashMap::new(),
                visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
                active_pickup_target: None,
                find_item_think_timer: 0.0,
                active_nav_path: Vec::new(),
                nav_path_cursor: 0,
                nav_path_target: None,
                walk_recent_clusters: Vec::new(),
                walk_timeout: 0.0,
                combat_target: None,
                combat_target_elapsed: 2.0,
                fighting_pros_target: None,
                ai: BotAiRuntimeState { say_bank, spawn_time, ..Default::default() },
                strafe_side: (index & 1) != 0, deviation: Default::default(),
                teleport_cooldown: 0.0, jumppad_cooldown: 0.0, hurt_cooldown: 0.0,
                respawn_button_state: 0,
                hit_location_damage: [0; 4],
                hit_location_bleed: [0; 4],
                bleed_drop_timer: 0.0,
                bleed_accum: 0.0,
                body_group_damage: [0.0; 8],
                body_group_levels: [0; 8],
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

    /// Trace line-of-sight for radius damage matching `CheckDamageTraceToEntity` (`0x101129d0`):
    /// tests the center ray first, then 5 offset rays (`fwd*18`, `+/-right*18`, `+/-up*18` toward
    /// target points shifted by `0.25 * diag`).
    pub(super) fn check_damage_trace_to_actor(&self, origin: [f32; 3], mins: [f32; 3], maxs: [f32; 3]) -> bool {
        let center: [f32; 3] = std::array::from_fn(|i| (mins[i] + maxs[i]) * 0.5);
        let clear = |a: [f32; 3], b: [f32; 3]| {
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist <= 1e-4 {
                true
            } else {
                self.trace_ray(a, [d[0] / dist, d[1] / dist, d[2] / dist], dist).is_none()
            }
        };
        if clear(origin, center) {
            return true;
        }
        let delta = [center[0] - origin[0], center[1] - origin[1], center[2] - origin[2]];
        let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if dist <= 1e-4 {
            return true;
        }
        let fwd = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
        let ref_up = if fwd[2].abs() < 0.99 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let right = normalize3_or(cross3(fwd, ref_up), [1.0, 0.0, 0.0]);
        let up = cross3(right, fwd);
        let ext = [maxs[0] - mins[0], maxs[1] - mins[1], maxs[2] - mins[2]];
        let offset = (ext[0] * ext[0] + ext[1] * ext[1] + ext[2] * ext[2]).sqrt() * 0.25;
        let probes: [([f32; 3], f32); 5] = [
            (fwd, -offset),
            (right, offset),
            (right.map(|v| -v), offset),
            (up, offset),
            (up.map(|v| -v), offset),
        ];
        probes.into_iter().any(|(axis, target_scale)| {
            let s = [origin[0] + axis[0] * 18.0, origin[1] + axis[1] * 18.0, origin[2] + axis[2] * 18.0];
            let t = [center[0] + axis[0] * target_scale, center[1] + axis[1] * target_scale, center[2] + axis[2] * target_scale];
            clear(s, t)
        })
    }

    /// Unified closest-hit hitscan trace matching `ServerFireHitscanAndSpawnImpact` (`0x1011b060`).
    /// Picks the nearest hit among world geometry, alive/non-gibbed bots, intact corpses, unbroken
    /// `func_breakable` brushes, and shootable `func_button`s, then applies lead-weapon distance
    /// falloff (`w_max_lead_dist`, `w_lead_dist_factor`) to damage and knockback.
    pub fn apply_hitscan_ray_weapon(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        base_damage: i32,
        base_kick: i32,
        weapon_idx: usize,
        rules: &WeaponRulesOverrides,
    ) -> Option<HitscanHit> {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len < 1e-6 || !max_dist.is_finite() || max_dist <= 0.0 || base_damage < 0 {
            return None;
        }
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let wall_pos = self.trace_ray(start, ndir, max_dist);
        let wall_dist = wall_pos
            .map(|p| ((p[0] - start[0]).powi(2) + (p[1] - start[1]).powi(2) + (p[2] - start[2]).powi(2)).sqrt())
            .unwrap_or(max_dist);

        enum HitTarget {
            World([f32; 3]),
            Bot(usize),
            Corpse(usize),
            Breakable(usize, [f32; 3]),
            Button(usize, [f32; 3]),
        }

        let mut best: Option<(f32, HitTarget)> = wall_pos.map(|p| (wall_dist, HitTarget::World(p)));
        let update_best = |best: &mut Option<(f32, HitTarget)>, dist: f32, target: HitTarget| {
            if best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
                *best = Some((dist, target));
            }
        };

        for (i, bot) in self.bots.iter().enumerate() {
            if bot.health > 0 || !bot.gibbed {
                if let Some(d) = player_ray_distance(start, ndir, bot.feet, wall_dist) {
                    update_best(&mut best, d, HitTarget::Bot(i));
                }
            }
        }
        for (i, corpse) in self.player_corpses.iter().enumerate() {
            if corpse.health > 0 {
                if let Some(d) = player_ray_distance(start, ndir, corpse.feet, wall_dist) {
                    update_best(&mut best, d, HitTarget::Corpse(i));
                }
            }
        }
        if let Some((idx, d, pos)) = self.trace_breakable_ray(start, ndir, wall_dist) {
            update_best(&mut best, d, HitTarget::Breakable(idx, pos));
        }
        if let Some((idx, d, pos)) = self.trace_button_ray(start, ndir, wall_dist) {
            update_best(&mut best, d, HitTarget::Button(idx, pos));
        }

        let (dist, target) = best?;
        let (dmg, kick) = hitscan_damage_and_knockback(weapon_idx, dist, base_damage, base_kick, rules);
        let eff_dmg = if dmg == 0 { 0.1 } else { dmg as f32 };
        let hit_pos = [start[0] + ndir[0] * dist, start[1] + ndir[1] * dist, start[2] + ndir[2] * dist];
        match target {
            HitTarget::World(p) => Some(HitscanHit {
                pos: p,
                blood: false,
                oil: false,
                hit_actor: false,
                broke_now: false,
                hit_unbroken_breakable: false,
            }),
            HitTarget::Bot(index) => {
                let robotic = self.apply_bot_ray_damage(index, hit_pos, ndir, dmg, kick, Some(rules));
                Some(HitscanHit {
                    pos: hit_pos,
                    blood: !robotic,
                    oil: robotic,
                    hit_actor: true,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
            HitTarget::Corpse(index) => {
                let (is_robot, gibbed) = self.apply_corpse_ray_damage(index, hit_pos, ndir, dmg.max(1));
                Some(HitscanHit {
                    pos: hit_pos,
                    blood: gibbed && !is_robot,
                    oil: gibbed && is_robot,
                    hit_actor: true,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
            HitTarget::Breakable(idx, pos) => {
                let broke_now = self.apply_breakable_damage(idx, pos, ndir, eff_dmg);
                Some(HitscanHit {
                    pos,
                    blood: false,
                    oil: false,
                    hit_actor: false,
                    broke_now,
                    hit_unbroken_breakable: !broke_now,
                })
            }
            HitTarget::Button(idx, pos) => {
                self.apply_button_damage(idx, eff_dmg);
                Some(HitscanHit {
                    pos,
                    blood: false,
                    oil: false,
                    hit_actor: false,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
        }
    }

    fn apply_bot_ray_damage(
        &mut self,
        index: usize,
        hit_pos: [f32; 3],
        dir: [f32; 3],
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
    ) -> bool {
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
            let body_group = hit_group_for_bot_hit(hit_pos, bot.feet, bot.yaw, view_height);
            let (loc, mult) = if rules.tactical_mode {
                tactical_hit_location_and_multiplier(hit_pos[2], bot.feet[2], view_height)
            } else {
                (0, 1.0)
            };
            let absorbed = apply_armor_absorption(scaled_damage, &mut bot.armor, rules.tactical_mode, loc);
            let take = (scaled_damage - absorbed).max(0);
            if take > 0 {
                // OG ApplyEntityDamageAndKnockback (0x101137ad): post-armor, pre-hitloc-multiplier.
                bot.add_body_damage(take as f32, Some(body_group));
            }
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
        robotic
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

    /// Hitscan against both bots (alive or dead non-gibbed) and `bodyque` corpses,
    /// picking the closest hit along the ray like `ServerTraceBoxWorldAndObjects`.
    /// Returns `(hit_pos, blood, oil)`.
    /// Per `ServerFireHitscanAndSpawnImpact` (`0x1011b060`), `bodyque` corpses have
    /// `pPlayer_state == NULL`, so per-bullet blood/oil only emits when the corpse gibs.
    pub fn damage_bot_or_corpse_ray_tactical(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
    ) -> Option<([f32; 3], bool, bool)> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 || damage <= 0 { return None; }
        let ndir = dir.map(|x| x / length);
        let wall = self.trace_ray(start, ndir, max).map(|p| {
            (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt()
        }).unwrap_or(max);
        let bot_dist = self.bots.iter()
            .filter(|b| b.health > 0 || !b.gibbed)
            .filter_map(|b| player_ray_distance(start, ndir, b.feet, wall))
            .min_by(f32::total_cmp);
        let corpse_dist = self.player_corpses.iter()
            .filter(|c| c.health > 0)
            .filter_map(|c| player_ray_distance(start, ndir, c.feet, wall))
            .min_by(f32::total_cmp);
        let hit_corpse_first = match (bot_dist, corpse_dist) {
            (Some(bd), Some(cd)) => cd < bd,
            (None, Some(_)) => true,
            _ => false,
        };
        if hit_corpse_first {
            let (hit, is_robot, gibbed) = self.damage_player_corpses_ray_ex(start, dir, max, damage)?;
            let blood = gibbed && !is_robot;
            let oil = gibbed && is_robot;
            Some((hit, blood, oil))
        } else {
            self.damage_bot_ray_tactical(start, dir, max, damage, knockback, rules)
                .map(|(hit, robotic)| (hit, !robotic, robotic))
        }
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
        let robotic = self.apply_bot_ray_damage(index, hit_pos, dir, damage, knockback, rules);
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
    /// Compute explosion radius damage and knockback for the local player matching
    /// `ApplyRadiusDamageToEntities` (`0x10113e50`), `CheckDamageTraceToEntity` (`0x101129d0`),
    /// and `ApplyEntityDamageAndKnockback` (`0x101131e0`).
    /// Returns `(truncated_damage, velocity_delta)` if the player is in range with clear LOS.
    pub fn player_splash_damage_and_knockback(
        &self,
        origin: [f32; 3],
        radius: f32,
        damage: i32,
        player_feet: [f32; 3],
        is_self: bool,
        player_boomer: bool,
        rules: &WeaponRulesOverrides,
    ) -> Option<(i32, [f32; 3], f32)> {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return None;
        }
        let rad_sq = radius * radius;
        let mins = [player_feet[0] - 16.0, player_feet[1] - 16.0, player_feet[2]];
        let maxs = [player_feet[0] + 16.0, player_feet[1] + 16.0, player_feet[2] + PLAYER_HEIGHT];
        let (_, dist_sq) = aabb_closest_point_dist_sq(origin, mins, maxs);
        if !dist_sq.is_finite() || dist_sq >= rad_sq {
            return None;
        }
        let mut raw = (rad_sq - dist_sq) / rad_sq * damage as f32;
        if is_self {
            raw *= rules.tct_self_radius_damage_factor;
        }
        if player_boomer && !is_self {
            raw *= 2.0;
        }
        if raw <= 0.0 {
            return None;
        }
        if !self.check_damage_trace_to_actor(origin, mins, maxs) {
            return None;
        }
        // 10114041 forms the impulse from the explosion to the entity
        // origin (feet). The bounds are used only for falloff and sight.
        let delta: [f32; 3] = std::array::from_fn(|i| player_feet[i] - origin[i]);
        let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
        let dir = if distance > 1e-4 {
            delta.map(|v| v / distance)
        } else {
            [0.0; 3]
        };
        let push_scale = if is_self && !rules.tactical_mode { 1600.0 } else { 500.0 };
        // 1011407a truncates the impulse independently from the damage.
        // RespawnClientEntity initializes mass to 100.
        let kick = (raw * rules.tct_buhhh_kick_factor).trunc();
        let accel = (rules.tct_knockback_factor * kick * push_scale) / 100.0;
        let duration = if kick > 0. { (kick * 2.).clamp(50., 200.) * 0.001 } else { 0. };
        Some((raw as i32, dir.map(|v| v * accel), duration))
    }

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
                let (amount, impulse, duration) = self.player_splash_damage_and_knockback(
                    origin, radius, damage, bot.feet, attacker_bot == Some(index),
                    bot.boomer_timer > 0.0, rules,
                )?;
                Some((index, amount, impulse, duration))
            }).collect();
        let mut splatters = Vec::new();
        let mut bot_kills = Vec::new();
        for (index, amount, impulse, duration) in hits {
            let robotic = self.bots[index].is_robotic();
            let bot = &mut self.bots[index];
            if bot.knockback_time == 0. { bot.knockback_time = duration; }
            for (v, dv) in bot.velocity.iter_mut().zip(impulse) { *v += dv; }
            if impulse[2] > 50.0 {
                bot.on_ground = false;
            }
            let was_alive = bot.health > 0;
            let absorbed = apply_armor_absorption(amount, &mut bot.armor, rules.tactical_mode, 0);
            let take = (amount - absorbed).max(0);
            bot.add_body_damage(take as f32, None);
            bot.apply_raw_health_damage(take);
            if was_alive && bot.health == 0 {
                bot.respawn_timer = BOT_RESPAWN_DELAY;
                bot.deaths = bot.deaths.saturating_add(1);
                if let Some(att) = attacker_bot {
                    if att == index {
                        bot.frags = bot.frags.saturating_sub(1);
                    }
                    bot_kills.push((att, index));
                }
                splatters.push((bot.feet, normalize3_or(impulse, [0., 0., 1.]), robotic));
            } else if !was_alive && bot.gibbed_now {
                splatters.push((bot.feet, normalize3_or(impulse, [0., 0., 1.]), robotic));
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

    /// Domination control-point capture & scoring (`TeamControlPointHandleTouch` `0x1006bc80`,
    /// `TeamControlPointThink` `0x10007910`).
    /// Returns `true` if any point changed team ownership this step.
    pub fn step_domination(&mut self, player_feet: [f32; 3], player_alive: bool, dt: f32) -> bool {
        let mut captured_now = false;
        for i in 0..self.dom_points.len() {
            let pt = self.dom_points[i];
            // TriggerEntityAreaTouches tests absolute bounds, including the player's height.
            let (mins, maxs) = self.dom_mark_models.get(pt.owner_team as usize)
                .and_then(Option::as_ref).or(self.dom_mark_models[0].as_ref())
                .map(|model| model.mesh.render_bounds())
                .unwrap_or(([-16.0; 3], [16.0; 3]));
            let min = std::array::from_fn(|axis| pt.origin[axis] + mins[axis]);
            let max = std::array::from_fn(|axis| pt.origin[axis] + maxs[axis]);
            let toucher_team = if player_alive && self.player_overlaps(player_feet, min, max) {
                Some(1)
            } else {
                self.bots.iter().find(|bot| bot.health > 0 && self.player_overlaps(bot.feet, min, max))
                    .map(|bot| if bot.roster.option(b"t") == Some(b"2") { 2 } else { 1 })
            };
            if let Some(team) = toucher_team && pt.owner_team != team {
                self.dom_points[i].owner_team = team;
                captured_now = true;
            }
        }
        self.dom_clock.step(dt, &self.dom_points, &mut self.dom_scores);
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

/// Routes a bot (CTF or Domination) along `bot_patrol_graph` toward `target_point`,
/// returning the first-hop waypoint origin (or `target_point` when already at
/// the destination node or when no path exists).
///
/// Pathfinding backend selector (`SHINE_AI_PATHING=og|fasttrace|dfs|dijkstra`).
/// Defaults to `OgFastTrace` (exact OG `FindReachableWaypointsForTargetList` `0x100de0d0` ->
/// `SearchReachableWaypointGraph` `0x1010d5e0` + `ReconstructReachableWaypointPath` `0x1010e1a0`,
/// because `g_cvar_ai_fasttrace` `0x1017d240` has default `string_value = "1"`, parsed to `1`
/// by `ConsoleVariableRegister`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NavPathMode {
    OgFastTrace,
    OgRecursive,
    ReverseDijkstra,
}

impl NavPathMode {
    pub(crate) fn from_env() -> Self {
        static MODE: std::sync::OnceLock<NavPathMode> = std::sync::OnceLock::new();
        *MODE.get_or_init(|| match std::env::var("SHINE_AI_PATHING").ok().as_deref() {
            Some(s)
                if s.eq_ignore_ascii_case("dijkstra")
                    || s.eq_ignore_ascii_case("reverse_dijkstra") =>
            {
                NavPathMode::ReverseDijkstra
            }
            Some(s)
                if s.eq_ignore_ascii_case("recursive") || s.eq_ignore_ascii_case("dfs") =>
            {
                NavPathMode::OgRecursive
            }
            _ => NavPathMode::OgFastTrace,
        })
    }
}

/// Static 256-entry fast-rand float table extracted verbatim from `Bin/ShineEng.dll`
/// (`g_aFastRandTable256` at `0x1019a3e0`). Used by `SearchReachableWaypointGraph` (`0x1010d5e0`)
/// to rotate primary neighbor iteration order without calling MSVCRT `rand()`.
pub(crate) const OG_FAST_RAND_TABLE_256: [f32; 256] = [
    0.6406000256538391, 0.4375, 0.9218999743461609, 0.28519999980926514, 0.19920000433921814, 0.7343999743461609, 0.6952999830245972, 0.7773000001907349,
    0.08590000122785568, 0.07810000330209732, 0.34380000829696655, 0.7226999998092651, 0.8711000084877014, 0.9375, 0.12890000641345978, 0.42969998717308044,
    0.9648000001907349, 0.25, 0.12110000103712082, 0.6288999915122986, 0.16410000622272491, 0.6015999913215637, 0.7148000001907349, 0.625,
    0.8672000169754028, 0.26170000433921814, 0.6172000169754028, 0.24220000207424164, 0.11720000207424164, 0.6758000254631042, 0.23829999566078186, 0.125,
    0.9452999830245972, 0.0038999998942017555, 0.7695000171661377, 0.7461000084877014, 0.4336000084877014, 0.1875, 0.7734000086784363, 0.4219000041484833,
    0.8086000084877014, 0.3984000086784363, 0.9336000084877014, 0.5898000001907349, 0.7031000256538391, 0.44530001282691956, 0.16019999980926514, 0.8163999915122986,
    0.3944999873638153, 0.25780001282691956, 0.9491999745368958, 0.7383000254631042, 0.49219998717308044, 0.36329999566078186, 0.03909999877214432, 0.4805000126361847,
    0.8866999745368958, 0.019500000402331352, 0.17190000414848328, 0.5625, 0.41019999980926514, 0.8633000254631042, 0.1679999977350235, 0.1445000022649765,
    0.10159999877214432, 0.5234000086784363, 0.7577999830245972, 0.5038999915122986, 0.6366999745368958, 0.9883000254631042, 0.5116999745368958, 0.09769999980926514,
    0.4180000126361847, 0.6718999743461609, 0.8241999745368958, 0.48829999566078186, 0.7813000082969666, 0.40630000829696655, 0.8202999830245972, 0.2304999977350235,
    0.8984000086784363, 0.3163999915122986, 0.8554999828338623, 0.21089999377727509, 0.0430000014603138, 0.8008000254631042, 0.6679999828338623, 0.4530999958515167,
    0.36719998717308044, 0.5, 0.7890999913215637, 0.21480000019073486, 0.5663999915122986, 0.007799999788403511, 0.3594000041484833, 0.023399999365210533,
    0.19140000641345978, 0.9765999913215637, 0.5429999828338623, 0.1054999977350235, 0.3086000084877014, 0.6327999830245972, 0.9804999828338623, 0.17970000207424164,
    0.6211000084877014, 0.3788999915122986, 0.07419999688863754, 0.30079999566078186, 0.4844000041484833, 0.2734000086784363, 0.7968999743461609, 0.0820000022649765,
    0.8047000169754028, 0.8788999915122986, 0.027300000190734863, 0.5390999913215637, 0.27730000019073486, 0.5508000254631042, 0.08980000019073486, 0.7304999828338623,
    0.46880000829696655, 0.2930000126361847, 0.44920000433921814, 0.6054999828338623, 0.04690000042319298, 0.6640999913215637, 0.6563000082969666, 0.0,
    0.34769999980926514, 0.6133000254631042, 0.875, 0.6991999745368958, 0.9179999828338623, 0.3359000086784363, 0.3515999913215637, 0.4140999913215637,
    0.5313000082969666, 0.6484000086784363, 0.5702999830245972, 0.5547000169754028, 0.6797000169754028, 0.375, 0.2655999958515167, 0.9609000086784363,
    0.9297000169754028, 0.40230000019073486, 0.33980000019073486, 0.8593999743461609, 0.5781000256538391, 0.8438000082969666, 0.3905999958515167, 0.5351999998092651,
    0.2070000022649765, 0.24609999358654022, 0.18359999358654022, 0.46480000019073486, 0.4413999915122986, 0.6601999998092651, 0.8906000256538391, 0.06639999896287918,
    0.15230000019073486, 0.15629999339580536, 0.30469998717308044, 0.7616999745368958, 0.07029999792575836, 0.38670000433921814, 0.6875, 0.7929999828338623,
    0.3319999873638153, 0.5195000171661377, 0.2694999873638153, 0.8281000256538391, 0.3711000084877014, 0.14839999377727509, 0.7109000086784363, 0.5586000084877014,
    0.4961000084877014, 0.47269999980926514, 0.5077999830245972, 0.23440000414848328, 0.2969000041484833, 0.7538999915122986, 0.19529999792575836, 0.5273000001907349,
    0.6523000001907349, 0.7851999998092651, 0.09380000084638596, 0.38280001282691956, 0.9023000001907349, 0.0625, 0.32420000433921814, 0.5976999998092651,
    0.13279999792575836, 0.05469999834895134, 0.3555000126361847, 0.5820000171661377, 0.6836000084877014, 0.28130000829696655, 0.9258000254631042, 0.4765999913215637,
    0.011699999682605267, 0.031300000846385956, 0.32030001282691956, 0.11330000311136246, 0.7188000082969666, 0.3125, 0.5938000082969666, 0.7422000169754028,
    0.4569999873638153, 0.9688000082969666, 0.42579999566078186, 0.10939999669790268, 0.17579999566078186, 0.6093999743461609, 0.20309999585151672, 0.14059999585151672,
    0.4609000086784363, 0.8827999830245972, 0.2890999913215637, 0.8515999913215637, 0.5156000256538391, 0.6445000171661377, 0.9726999998092651, 0.75,
    0.9413999915122986, 0.9922000169754028, 0.7656000256538391, 0.13670000433921814, 0.7070000171661377, 0.8476999998092651, 0.2538999915122986, 0.3280999958515167,
    0.7265999913215637, 0.03519999980926514, 0.015599999576807022, 0.21879999339580536, 0.22660000622272491, 0.05079999938607216, 0.8945000171661377, 0.9101999998092651,
    0.9063000082969666, 0.8359000086784363, 0.9531000256538391, 0.8125, 0.9570000171661377, 0.9961000084877014, 0.9843999743461609, 0.6913999915122986,
    0.9140999913215637, 0.5468999743461609, 0.05860000103712082, 0.8398000001907349, 0.8320000171661377, 0.5741999745368958, 0.22269999980926514, 0.5859000086784363,
];

/// Port of OG `ShineEng.dll` `FindReachableWaypointsForTargetList` (`0x100de0d0`) ->
/// `SearchReachableWaypointGraph` (`0x1010d5e0`) + `ReconstructReachableWaypointPath` (`0x1010e1a0`).
///
/// Active by default in OG because `g_cvar_ai_fasttrace` (`0x1017d240`) registers with
/// `string_value = "1"`. Performs a two-frontier BFS (`depth < 62`, frontier cap `300`)
/// rotating primary neighbors via `g_aFastRandTable256` (`0x1019a3e0`) and enforcing the
/// exact `trigger_hurt` transition rule at `0x1010d8ea..0x1010d91b`.
pub(crate) fn compute_og_fasttrace_path_steps(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    fast_rand_idx: &mut u8,
) -> Vec<RecursivePathStep> {
    if graph.is_empty() {
        return vec![RecursivePathStep::Destination(target_point)];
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
        return vec![RecursivePathStep::Destination(target_point)];
    }

    let reconstruct = |goal: usize, pred: &[Option<usize>]| -> Vec<usize> {
        let mut path = Vec::new();
        let mut c = Some(goal);
        while let Some(node) = c {
            path.push(node);
            if path.len() >= 64 {
                break;
            }
            c = pred[node];
        }
        path.reverse();
        path
    };

    // Exact OG `SearchReachableWaypointGraph` (`0x1010d5e0`) with `ai_besttrace = 1`
    // (`g_cvar_ai_besttrace` `0x10186128`, default `"1"`): cost-weighted frontier
    // relaxation using `ComputeWaypointNodeCost` (`0x1010efa0`) and `stop_depth = depth + 1`
    // on the first goal hit so cheaper routes at depth + 1 can replace it.
    let run_bfs = |from_idx: usize, fr_idx: &mut u8| -> Vec<usize> {
        const DEPTH_LIMIT: usize = 64;
        let n = graph.len();
        let mut visited = vec![false; n];
        let mut pred: Vec<Option<usize>> = vec![None; n];
        let mut path_cost = vec![0.0f32; n];
        let mut node_cost = vec![0.0f32; n];
        let mut bfs_hops = vec![0u8; n];
        let mut frontier_idx = vec![usize::MAX; n];
        let start_cost = crate::engine::bot_logic::compute_og_waypoint_node_cost(&graph[from_idx]);
        visited[from_idx] = true;
        node_cost[from_idx] = start_cost;
        path_cost[from_idx] = start_cost;
        bfs_hops[from_idx] = 0;
        frontier_idx[from_idx] = 0;
        let mut leaving_hurt = graph[from_idx].has_trigger_hurt;
        let mut current = vec![from_idx];
        let mut next = Vec::with_capacity(300);
        let mut stop_depth = DEPTH_LIMIT;

        for depth in 0..(DEPTH_LIMIT - 2) {
            next.clear();
            let mut reached_safe = false;
            let mut fi = 0usize;
            while fi < current.len() {
                let u = current[fi];
                let u_idx = fi;
                fi += 1;
                let u_pt = &graph[u];
                let u_hurt = u_pt.has_trigger_hurt;
                // Exact OG `1010d5e0.c:100`: increment `g_byFastRandIndex` once per expanded node
                // unconditionally, even when `static_len == 0`.
                *fr_idx = fr_idx.wrapping_add(1);

                // Per-edge cost-weighted relaxation matching `1010d5e0.c`.
                let mut relax_edge =
                    |v: usize, apply_hurt_rule: bool, cur: &mut Vec<usize>, nxt: &mut Vec<usize>, fi_ref: &mut usize, stop_ref: &mut usize, safe_ref: &mut bool| -> Option<Vec<usize>> {
                        if v >= n {
                            return None;
                        }
                        let was_visited = visited[v];
                        let v_cost = if was_visited {
                            node_cost[v]
                        } else {
                            let c = crate::engine::bot_logic::compute_og_waypoint_node_cost(&graph[v]);
                            node_cost[v] = c;
                            c
                        };
                        let mut update_cur_children = false;
                        if was_visited {
                            let new_cost = v_cost + path_cost[u];
                            if !(*stop_ref == DEPTH_LIMIT
                                && new_cost < path_cost[v]
                                && depth <= bfs_hops[v] as usize)
                            {
                                return None;
                            }
                            update_cur_children = depth != 0;
                            bfs_hops[v] = depth as u8;
                            let v_fi = frontier_idx[v];
                            if v_fi < nxt.len() && nxt[v_fi] == v {
                                let last = nxt.pop().unwrap();
                                if v_fi < nxt.len() {
                                    nxt[v_fi] = last;
                                    frontier_idx[last] = v_fi;
                                }
                            }
                            if v_fi < cur.len() && cur[v_fi] == v {
                                let last = cur.pop().unwrap();
                                if v_fi < cur.len() {
                                    cur[v_fi] = last;
                                    frontier_idx[last] = v_fi;
                                }
                                if v_fi < *fi_ref {
                                    *fi_ref -= 1;
                                }
                            }
                        }
                        if apply_hurt_rule {
                            let v_hurt = graph[v].has_trigger_hurt;
                            // Exact `0x1010d8ea..0x1010d91b` `trigger_hurt` transition rule.
                            if u_hurt {
                                if !leaving_hurt {
                                    if v_hurt {
                                        return None;
                                    }
                                } else if !v_hurt {
                                    *safe_ref = true;
                                }
                            } else if leaving_hurt && !v_hurt {
                                *safe_ref = true;
                            }
                        }
                        pred[v] = Some(u);
                        bfs_hops[v] = (depth + 1) as u8;
                        path_cost[v] = v_cost + path_cost[u];
                        if was_visited {
                            for &child in nxt.iter() {
                                if pred[child] == Some(v) {
                                    bfs_hops[child] = depth as u8;
                                }
                            }
                            if update_cur_children {
                                for (ci, &child) in cur.iter().enumerate() {
                                    if ci != u_idx && pred[child] == Some(v) {
                                        bfs_hops[child] = depth as u8;
                                    }
                                }
                            }
                        }
                        if nxt.len() < 300 {
                            frontier_idx[v] = nxt.len();
                            nxt.push(v);
                        }
                        visited[v] = true;
                        if v == goal_idx {
                            if depth >= DEPTH_LIMIT - 4 || *stop_ref != DEPTH_LIMIT {
                                return Some(reconstruct(goal_idx, &pred));
                            }
                            *stop_ref = depth + 1;
                        }
                        None
                    };

                // Phase 1 (`1010d5e0.c:103-214`): static `apNeighbors` (`referenceneis` only),
                // rotated via `g_aFastRandTable256` with `trigger_hurt` rule.
                let static_neis = u_pt.static_neighbors();
                let static_len = static_neis.len();
                if static_len != 0 {
                    let rot =
                        (OG_FAST_RAND_TABLE_256[*fr_idx as usize] * static_len as f32) as usize
                            % static_len;
                    for k in 0..static_len {
                        let v = static_neis[(rot + k) % static_len];
                        if let Some(hit) = relax_edge(
                            v,
                            true,
                            &mut current,
                            &mut next,
                            &mut fi,
                            &mut stop_depth,
                            &mut reached_safe,
                        ) {
                            return hit;
                        }
                    }
                }

                // Phase 2 (`1010d5e0.c:216-328`): `pMgm_links` (unrotated, no `trigger_hurt` block).
                // On `func_door` (`0x4d`) targets, skip when `moving_ground_frames[frame_idx].state != 1`.
                for &(v, frame_idx) in &u_pt.resolved_mgm_links {
                    if v >= n {
                        continue;
                    }
                    let cand = &graph[v];
                    let is_func_door = cand
                        .ground_class
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case(b"func_door"));
                    if is_func_door
                        && frame_idx >= 0
                        && cand
                            .moving_ground_frames
                            .get(frame_idx as usize)
                            .is_some_and(|f| f.state != 1)
                    {
                        continue;
                    }
                    if let Some(hit) = relax_edge(
                        v,
                        false,
                        &mut current,
                        &mut next,
                        &mut fi,
                        &mut stop_depth,
                        &mut reached_safe,
                    ) {
                        return hit;
                    }
                }

                // Phase 3 (`1010d5e0.c:330-420`): `pMgm_frames` exit targets (`state != 1` only).
                for &v in &u_pt.resolved_mgm_frame_exits {
                    if let Some(hit) = relax_edge(
                        v,
                        false,
                        &mut current,
                        &mut next,
                        &mut fi,
                        &mut stop_depth,
                        &mut reached_safe,
                    ) {
                        return hit;
                    }
                }
            }
            if reached_safe {
                leaving_hurt = false;
            }
            if next.is_empty() {
                break;
            }
            if depth == stop_depth {
                return reconstruct(goal_idx, &pred);
            }
            std::mem::swap(&mut current, &mut next);
        }
        if visited[goal_idx] {
            reconstruct(goal_idx, &pred)
        } else {
            Vec::new()
        }
    };

    let mut best_path = run_bfs(start_idx, fast_rand_idx);
    let mut used_fallback = false;
    // OG `FindBotPathToTargetList` (`0x100dbe50`): when primary search fails, score nearby
    // candidate start nodes (10-hop BFS from goal adds bonus without excluding farther nodes).
    if best_path.is_empty() {
        for fb_idx in
            select_og_fallback_start_nodes(graph, start, goal_idx, start_idx, 320.0, 96.0, false)
        {
            if fb_idx == goal_idx {
                return vec![
                    RecursivePathStep::RefPoint(fb_idx),
                    RecursivePathStep::Destination(target_point),
                ];
            }
            let fb_path = run_bfs(fb_idx, fast_rand_idx);
            if !fb_path.is_empty() {
                best_path = fb_path;
                used_fallback = true;
                break;
            }
        }
    }

    if best_path.is_empty() {
        return Vec::new();
    }
    let skip_first = usize::from(!used_fallback);
    let mut out: Vec<RecursivePathStep> = best_path
        .into_iter()
        .skip(skip_first)
        .take(63)
        .map(RecursivePathStep::RefPoint)
        .collect();
    out.push(RecursivePathStep::Destination(target_point));
    out
}

pub(crate) fn compute_og_fasttrace_path(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    fast_rand_idx: &mut u8,
) -> Vec<[f32; 3]> {
    compute_og_fasttrace_path_steps(graph, start, target_point, fast_rand_idx)
        .into_iter()
        .map(|step| match step {
            RecursivePathStep::RefPoint(index) => graph[index].origin,
            RecursivePathStep::Destination(position) => position,
        })
        .collect()
}

/// Exact port of OG `ShineEng.dll` `SearchWaypointPathRecursive` (`0x100d1f10`) +
/// `ReconstructWaypointPathDescriptors` (`0x10108610`): forward recursive DFS from
/// nearest `refpoint`, max depth `0x40` (64), max `0x2000` (8192) expansions, and
/// randomized neighbor iteration order (`rand() > 0.5`).
/// A node selected by the current recursive search or its final direct target.
/// The search itself and the destination fallback are still native scaffolding,
/// not a full port of the original path-descriptor reconstruction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RecursivePathStep {
    RefPoint(usize),
    Destination([f32; 3]),
}

fn select_og_fallback_start_nodes(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    goal_idx: usize,
    exclude_idx: usize,
    max_cand_dist: f32,
    max_cand_dz: f32,
    require_in_bfs: bool,
) -> Vec<usize> {
    // Match OG `FindBotPathToTargetList` (`0x100dbe50`): 10-hop BFS from goal_idx.
    let mut bfs_hops = vec![u8::MAX; graph.len()];
    let mut queue = std::collections::VecDeque::new();
    bfs_hops[goal_idx] = 0;
    queue.push_back(goal_idx);
    while let Some(u) = queue.pop_front() {
        let h = bfs_hops[u];
        if h >= 10 {
            continue;
        }
        for &v in &graph[u].neighbors {
            if v < graph.len() && bfs_hops[v] == u8::MAX {
                bfs_hops[v] = h + 1;
                queue.push_back(v);
            }
        }
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let Some(nearest_idx) = graph
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| dist_sq(a.origin, start).total_cmp(&dist_sq(b.origin, start)))
        .map(|(i, _)| i)
    else {
        return Vec::new();
    };
    let mut scored: Vec<(f32, usize)> = Vec::new();
    for (i, pt) in graph.iter().enumerate() {
        if i == exclude_idx {
            continue;
        }
        let dz = (pt.origin[2] - start[2]).abs();
        if dz > max_cand_dz {
            continue;
        }
        let d = dist_sq(pt.origin, start).sqrt();
        if d > max_cand_dist {
            continue;
        }
        let h = bfs_hops[i];
        if require_in_bfs && h == u8::MAX {
            continue;
        }
        let bfs_bonus = if h <= 10 {
            ((15 - i32::from(h)) * 40) as f32
        } else {
            0.0
        };
        let neis = pt.neighbors.len();
        let mut score = -d * 5.0 + bfs_bonus;
        if i == nearest_idx {
            score += 100.0;
        }
        if i == goal_idx {
            score += 4000.0;
        }
        score += if neis == 0 {
            -2000.0
        } else {
            (neis as f32) * 80.0
        };
        // Exact OG `FindBotPathToTargetList` (`0x100dbe50:202-218`) env-point & radius terms.
        score += if pt.env_point_count == 0 {
            -1000.0
        } else {
            (pt.env_point_count as f32) * 8.0
        };
        if !pt.has_breakaway {
            score -= 400.0 + (pt.radius * pt.radius) / (pt.env_point_count as f32 + 1.0);
        }
        scored.push((score, i));
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().take(4).map(|(_, i)| i).collect()
}

enum BotSpawnSelection {
    Lab,
    PreviewFurthestFromPlayer,
    OgRules { use_team_spawns: bool },
}

pub(crate) fn compute_og_recursive_path_steps(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    rng_seed: &mut u32,
) -> Vec<RecursivePathStep> {
    if graph.is_empty() {
        return vec![RecursivePathStep::Destination(target_point)];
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
        return vec![RecursivePathStep::Destination(target_point)];
    }

    let run_dfs = |from_idx: usize, seed: &mut u32, reverse_override: Option<bool>| -> Vec<usize> {
        let n = graph.len();
        let mut hops = vec![u8::MAX; n];
        let mut depth_of = vec![u8::MAX; n];
        let mut seen = vec![false; n];
        let mut pred: Vec<Option<usize>> = vec![None; n];
        seen[from_idx] = true;
        hops[from_idx] = 0;
        depth_of[from_idx] = 0;

        let mut expansions: usize = 0;
        let mut best_goal_hops: usize = 0x41;
        let mut best_path: Vec<usize> = Vec::new();

        struct DfsCtx<'a> {
            graph: &'a [crate::engine::bot_logic::PatrolPoint],
            goal_idx: usize,
            hops: &'a mut [u8],
            depth_of: &'a mut [u8],
            seen: &'a mut [bool],
            pred: &'a mut [Option<usize>],
            expansions: &'a mut usize,
            best_goal_hops: &'a mut usize,
            best_path: &'a mut Vec<usize>,
            rng_seed: &'a mut u32,
            reverse_override: Option<bool>,
        }

        fn search(ctx: &mut DfsCtx<'_>, curr: usize, depth: usize, leaving_hurt: bool) {
            if depth >= 0x40 || *ctx.expansions >= 0x2001 {
                return;
            }
            *ctx.expansions += 1;
            if curr == ctx.goal_idx {
                let h = ctx.hops[curr] as usize;
                // Mirror OG `100d1f10.c:55-61` + `ReconstructWaypointPathDescriptors` (`10108610.c`):
                // accept equal-or-better hop count and reconstruct into depth-indexed slots.
                if h <= *ctx.best_goal_hops {
                    let goal_depth = ctx.depth_of[curr] as usize;
                    if goal_depth < 0x40 {
                        let mut slots: Vec<Option<usize>> = vec![None; goal_depth + 1];
                        let mut node = Some(curr);
                        let mut ok = true;
                        while let Some(u) = node {
                            let du = ctx.depth_of[u] as usize;
                            if du > goal_depth || slots[du].is_some() {
                                ok = false;
                                break;
                            }
                            slots[du] = Some(u);
                            node = ctx.pred[u];
                            if node.is_none() && du != 0 {
                                ok = false;
                                break;
                            }
                        }
                        if ok && slots.iter().all(Option::is_some) {
                            *ctx.best_goal_hops = h;
                            *ctx.best_path = slots.into_iter().map(Option::unwrap).collect();
                        }
                    }
                }
                return;
            }
            if ctx.hops[curr] >= 0x40 {
                return;
            }
            let neis = &ctx.graph[curr].neighbors;
            if neis.is_empty() {
                return;
            }
            let u_hurt = ctx.graph[curr].has_trigger_hurt;
            let u_tp = ctx.graph[curr].has_teleport;
            let reverse = ctx
                .reverse_override
                .unwrap_or_else(|| super::types::lcg_unit_f32(ctx.rng_seed) > 0.5);
            let len = neis.len();
            for step in 0..len {
                let next = if reverse { neis[len - 1 - step] } else { neis[step] };
                if next >= ctx.graph.len() {
                    continue;
                }
                let next_node = &ctx.graph[next];
                let v_hurt = next_node.has_trigger_hurt;
                // Exact OG `100d1f10.c:125-145` teleporter one-way guard: do not backtrack
                // from a teleport node to a reciprocal triggerless neighbor.
                if u_tp
                    && !next_node.has_teleport
                    && !next_node.has_jumppad
                    && !next_node.has_door_trigger
                    && !v_hurt
                    && next_node.neighbors.contains(&curr)
                {
                    continue;
                }
                // Exact `0x1010d8ea..0x1010d91b` `trigger_hurt` transition rule: forbid
                // `hurt -> hurt` once not escaping a starting hurt zone (allow goal itself).
                if u_hurt && !leaving_hurt && v_hurt && next != ctx.goal_idx {
                    continue;
                }
                let next_leaving_hurt = leaving_hurt && v_hurt;
                let next_h = ctx.hops[curr].saturating_add(1);
                if !ctx.seen[next] || next_h < ctx.hops[next] {
                    ctx.seen[next] = true;
                    ctx.hops[next] = next_h;
                    ctx.depth_of[next] = (depth + 1) as u8;
                    ctx.pred[next] = Some(curr);
                    search(ctx, next, depth + 1, next_leaving_hurt);
                }
            }
        }

        let mut ctx = DfsCtx {
            graph,
            goal_idx,
            hops: &mut hops,
            depth_of: &mut depth_of,
            seen: &mut seen,
            pred: &mut pred,
            expansions: &mut expansions,
            best_goal_hops: &mut best_goal_hops,
            best_path: &mut best_path,
            rng_seed: seed,
            reverse_override,
        };
        search(&mut ctx, from_idx, 0, graph[from_idx].has_trigger_hurt);
        best_path
    };

    let mut best_path = run_dfs(start_idx, rng_seed, None);
    let mut used_fallback = false;
    // OG `FindBotPathToTargetList` (`0x100dbe50`) filters every candidate with
    // `CheckWaypointLineOfSightToPoint` before scoring; because this pure-graph helper lacks
    // world-geometry LOS, keep `require_in_bfs = true` when primary DFS already found a path
    // (`best_path.len() > 20`) so behind-wall/cross-stairwell nodes are not substituted.
    let fallback_cands = if best_path.is_empty() {
        select_og_fallback_start_nodes(graph, start, goal_idx, start_idx, 320.0, 96.0, false)
    } else if best_path.len() > 20 {
        select_og_fallback_start_nodes(graph, start, goal_idx, start_idx, 220.0, 64.0, true)
    } else {
        Vec::new()
    };
    for fb_idx in fallback_cands {
        if fb_idx == goal_idx {
            return vec![
                RecursivePathStep::RefPoint(fb_idx),
                RecursivePathStep::Destination(target_point),
            ];
        }
        let mut fb_path = run_dfs(fb_idx, rng_seed, Some(false));
        if fb_path.is_empty() {
            fb_path = run_dfs(fb_idx, rng_seed, Some(true));
        }
        if !fb_path.is_empty() && (best_path.is_empty() || fb_path.len() < best_path.len()) {
            best_path = fb_path;
            used_fallback = true;
            break;
        }
    }

    if best_path.is_empty() {
        return Vec::new();
    }
    let skip_first = usize::from(!used_fallback);
    let mut out: Vec<RecursivePathStep> = best_path
        .into_iter()
        .skip(skip_first)
        .take(63)
        .map(RecursivePathStep::RefPoint)
        .collect();
    out.push(RecursivePathStep::Destination(target_point));
    out
}

pub(crate) fn compute_og_recursive_path(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    rng_seed: &mut u32,
) -> Vec<[f32; 3]> {
    compute_og_recursive_path_steps(graph, start, target_point, rng_seed)
        .into_iter()
        .map(|step| match step {
            RecursivePathStep::RefPoint(index) => graph[index].origin,
            RecursivePathStep::Destination(position) => position,
        })
        .collect()
}

/// Exact OG `FindBotLedgeDropPath` (`0x100daad0`) + `ScanNearbyNavigationTargets` (`0x101036e0`)
/// + `CalculateFallDamageFromSpeed` (`0x10114480`) ledge drop-off planner.
#[allow(clippy::too_many_arguments)]
pub(crate) fn find_og_ledge_drop_path(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    visible_hops: &std::collections::HashMap<usize, u8>,
    start_feet: [f32; 3],
    target_point: [f32; 3],
    bot_health: i32,
    gravity: f32,
    max_speed: f32,
    max_air_speed: f32,
    air_accel: f32,
    rng_seed: &mut u32,
    mut los_clear: impl FnMut([f32; 3], [f32; 3]) -> bool,
) -> Vec<[f32; 3]> {
    use std::collections::{HashSet, VecDeque};

    if graph.is_empty() {
        return Vec::new();
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_eye = [start_feet[0], start_feet[1], start_feet[2] + 30.0];
    let start_idx = graph
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| dist_sq(a.origin, start_eye).total_cmp(&dist_sq(b.origin, start_eye)))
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
        return Vec::new();
    }
    let goal_orig = graph[goal_idx].origin;

    // Step 1 (`0x100daad0:136-169`): gather up to 24 visible breakaway nodes.
    let vis_nodes: Vec<usize> = if !visible_hops.is_empty() {
        let mut nodes: Vec<usize> = visible_hops
            .keys()
            .copied()
            .filter(|&i| i < graph.len())
            .collect();
        nodes.sort_unstable_by_key(|&i| (visible_hops[&i], i));
        nodes
    } else {
        let mut visited = std::collections::HashSet::with_capacity(256);
        let mut q = std::collections::VecDeque::new();
        let mut out = Vec::with_capacity(256);
        visited.insert(start_idx);
        q.push_back((start_idx, 0u8));
        out.push(start_idx);
        while let Some((u, d)) = q.pop_front() {
            if out.len() >= 256 || d >= 32 {
                continue;
            }
            for &nb in &graph[u].neighbors {
                if nb < graph.len() && visited.insert(nb) {
                    out.push(nb);
                    q.push_back((nb, d + 1));
                    if out.len() >= 256 {
                        break;
                    }
                }
            }
        }
        out
    };
    let mut candidates: Vec<(f32, usize)> = vis_nodes
        .into_iter()
        .filter(|&i| graph[i].has_breakaway && !graph[i].ledge_points.is_empty())
        .take(24)
        .map(|i| {
            let pt = &graph[i];
            let drop_score = (goal_orig[0] - pt.origin[0]).hypot(goal_orig[1] - pt.origin[1])
                + (goal_orig[2] - pt.origin[2]) * 0.25
                - pt.radius;
            (drop_score, i)
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Step 2 (`0x100daad0:175-420`, `612-654`): pick best ledge node, drop sample, and approach path.
    let mut chosen: Option<(usize, Vec<usize>, [f32; 3])> = None;
    for &(_, ledge_idx) in candidates.iter().take(10) {
        let ledge = &graph[ledge_idx];
        let mut best_align = -2.0f32;
        let mut best_pt: Option<[f32; 3]> = None;
        let mut fallback_pt: Option<[f32; 3]> = None;
        for lp in &ledge.ledge_points {
            let (mut p, out_dir) = match lp.facing_bits {
                0x00 => ([lp.origin[0] + 40.0, lp.origin[1], lp.origin[2]], [1.0f32, 0.0]),
                0x40 => ([lp.origin[0] - 40.0, lp.origin[1], lp.origin[2]], [-1.0, 0.0]),
                0x80 => ([lp.origin[0], lp.origin[1] + 40.0, lp.origin[2]], [0.0, 1.0]),
                0xc0 => ([lp.origin[0], lp.origin[1] - 40.0, lp.origin[2]], [0.0, -1.0]),
                _ => continue,
            };
            let tgx = goal_orig[0] - p[0];
            let tgy = goal_orig[1] - p[1];
            let tgl = tgx.hypot(tgy);
            if tgl < 1e-4 {
                continue;
            }
            let dot_goal = (tgx / tgl) * out_dir[0] + (tgy / tgl) * out_dir[1];
            if dot_goal < -0.1 {
                continue;
            }
            let fcx = p[0] - ledge.origin[0];
            let fcy = p[1] - ledge.origin[1];
            let dist_c = fcx.hypot(fcy);
            if dist_c < 1e-4 {
                continue;
            }
            let align = ((fcx / dist_c) * out_dir[0] + (fcy / dist_c) * out_dir[1]) * dot_goal;
            if dist_c >= 64.0 {
                let threshold = if lp.facing_bits == 0x40 { 0.2 } else { -0.1 };
                if align < threshold {
                    continue;
                }
                if align > 0.75 {
                    best_align = 1.0;
                    best_pt = Some(p);
                    break;
                } else if align > best_align {
                    best_align = align;
                    best_pt = Some(p);
                }
            } else if align >= -0.1 {
                fallback_pt = Some(p);
            }
            let _ = &mut p;
        }
        let chosen_pt = if best_align > 0.0 {
            best_pt
        } else {
            fallback_pt
        };
        let Some(cp) = chosen_pt else {
            continue;
        };
        let approach = if start_idx == ledge_idx {
            vec![ledge_idx]
        } else {
            let steps = compute_og_recursive_path_steps(graph, start_feet, ledge.origin, rng_seed);
            let idxs: Vec<usize> = steps
                .into_iter()
                .filter_map(|s| match s {
                    RecursivePathStep::RefPoint(i) => Some(i),
                    RecursivePathStep::Destination(_) => None,
                })
                .collect();
            if idxs.is_empty() {
                continue;
            }
            idxs
        };
        let drop_pt = [cp[0], cp[1], cp[2] - 16.0];
        chosen = Some((ledge_idx, approach, drop_pt));
        break;
    }
    let Some((ledge_idx, approach, drop_pt)) = chosen else {
        return Vec::new();
    };

    // Step 3 (`0x100daad0:434-606` + `ScanNearbyNavigationTargets` `0x101036e0`).
    let mut near_goal = HashSet::with_capacity(256);
    {
        let mut q = VecDeque::new();
        near_goal.insert(goal_idx);
        q.push_back((goal_idx, 0u8));
        while let Some((u, d)) = q.pop_front() {
            if near_goal.len() >= 256 || d >= 10 {
                continue;
            }
            for &nb in &graph[u].neighbors {
                if nb < graph.len() && near_goal.insert(nb) {
                    q.push_back((nb, d + 1));
                    if near_goal.len() >= 256 {
                        break;
                    }
                }
            }
        }
    }
    let ledge_orig = graph[ledge_idx].origin;
    let dx0 = drop_pt[0] - ledge_orig[0];
    let dy0 = drop_pt[1] - ledge_orig[1];
    let dlen = dx0.hypot(dy0);
    let dir_xy = if dlen >= 1e-4 {
        [dx0 / dlen, dy0 / dlen]
    } else {
        [0.0, 0.0]
    };
    let sim_origin = [
        drop_pt[0] + dir_xy[0] * 32.0,
        drop_pt[1] + dir_xy[1] * 32.0,
        drop_pt[2],
    ];
    let world_min_z = graph
        .iter()
        .map(|n| n.origin[2])
        .fold(f32::INFINITY, f32::min)
        - 128.0;
    let max_fall_dmg = ((bot_health as f32 - 20.0) * 0.5).max(0.0);

    for pass in 0..2 {
        let (vx, vy) = if pass == 0 {
            (dir_xy[0] * max_speed * 0.75, dir_xy[1] * max_speed * 0.75)
        } else {
            (0.0, 0.0)
        };
        let zero_vel = vx.abs() <= 16.0 && vy.abs() <= 16.0;
        let mut pos = sim_origin;
        let mut vz = -gravity * 0.01;
        let mut zero_vel_speed = 0.0f32;
        let mut zero_vel_reach = 0.0f32;
        let mut checked_nodes: HashSet<usize> = HashSet::new();
        let mut top_landings: Vec<(f32, usize)> = Vec::with_capacity(5);

        for step in 1..=35 {
            let t_sim = step as f32 * 0.1;
            if zero_vel {
                zero_vel_speed = (zero_vel_speed + air_accel * 125.0 * 0.1).min(max_air_speed * 0.98);
                zero_vel_reach += zero_vel_speed * 0.1;
            }
            let vz_mid = vz - gravity * 0.05;
            let vz_next = vz - gravity * 0.1;
            let next_pos = [
                pos[0] + vx * 0.1,
                pos[1] + vy * 0.1,
                pos[2] + vz_mid * 0.1,
            ];
            let sp = vz_next.abs();
            let fall_dmg = if sp > 600.0 { (sp - 550.0) * 0.04 } else { 0.0 };
            if fall_dmg > max_fall_dmg {
                break;
            }
            let proj_reach = if zero_vel {
                zero_vel_reach
            } else {
                (next_pos[0] - sim_origin[0]).hypot(next_pos[1] - sim_origin[1])
            };
            let steer_reach = ((t_sim - 0.1) * air_accel * 120.0 * t_sim * 0.5).max(0.0);

            for (i, pt) in graph.iter().enumerate() {
                if i == start_idx
                    || pt.has_trigger_hurt
                    || pt.origin[2] < next_pos[2]
                    || pt.origin[2] > pos[2] + 32.0
                {
                    continue;
                }
                let r_eff = pt.radius * 0.9;
                if (sim_origin[0] - pt.origin[0]).hypot(sim_origin[1] - pt.origin[1])
                    > proj_reach + 32.0 + r_eff
                {
                    continue;
                }
                let dz = next_pos[2] - pos[2];
                let frac = if dz.abs() <= 1e-4 {
                    1.0
                } else {
                    ((pt.origin[2] - pos[2]) / dz).clamp(0.0, 1.0)
                };
                let ix = pos[0] + (next_pos[0] - pos[0]) * frac;
                let iy = pos[1] + (next_pos[1] - pos[1]) * frac;
                if (ix - pt.origin[0]).hypot(iy - pt.origin[1]) > steer_reach + 32.0 + r_eff {
                    continue;
                }
                if !checked_nodes.insert(i) {
                    continue;
                }
                if !los_clear(sim_origin, pt.origin) {
                    continue;
                }
                let mut score = vz_next;
                if near_goal.contains(&i) {
                    score += 400.0;
                }
                score -= (dist_sq(next_pos, pt.origin).sqrt() / step as f32) * 5.0;
                if pt.poi_type == 7 {
                    score -= 200.0;
                }
                score += if pt.neighbors.is_empty() {
                    -2000.0
                } else {
                    pt.neighbors.len() as f32 * 80.0
                };
                score += if pt.env_point_count == 0 {
                    -1000.0
                } else {
                    pt.env_point_count as f32 * 5.0
                };
                if !pt.has_breakaway {
                    score -= 500.0 + (pt.radius * pt.radius) / (pt.env_point_count as f32 + 1.0);
                }
                top_landings.push((score, i));
                top_landings.sort_by(|a, b| b.0.total_cmp(&a.0));
                top_landings.truncate(4);
            }

            pos = next_pos;
            vz = vz_next;
            if pos[2] <= world_min_z {
                break;
            }
        }

        // Step 4 (`0x100daad0:655-727`): stitch approach + drop_pt + landing-to-goal.
        for &(_, land_idx) in &top_landings {
            let land_orig = graph[land_idx].origin;
            let landing_to_goal = if land_idx == goal_idx {
                vec![land_orig, target_point]
            } else {
                let mut v: Vec<[f32; 3]> =
                    compute_og_recursive_path_steps(graph, land_orig, target_point, rng_seed)
                        .into_iter()
                        .map(|s| match s {
                            RecursivePathStep::RefPoint(idx) => graph[idx].origin,
                            RecursivePathStep::Destination(p) => p,
                        })
                        .collect();
                if !v.is_empty() && dist_sq(v[0], land_orig) > 1.0 {
                    v.insert(0, land_orig);
                }
                v
            };
            if !landing_to_goal.is_empty() && approach.len() + 1 + landing_to_goal.len() < 64 {
                let mut out = Vec::with_capacity(approach.len() + 1 + landing_to_goal.len());
                out.extend(approach.iter().map(|&idx| graph[idx].origin));
                out.push(drop_pt);
                out.extend(landing_to_goal);
                return out;
            }
        }
    }

    Vec::new()
}

/// Exact OG `CalculateBotJumpHeightMargin` (`0x100e0b70`): vertical clearance margin at XY arrival.
pub(crate) fn calculate_og_jump_height_margin(
    start: [f32; 3],
    end: [f32; 3],
    jump_speed: f32,
    max_speed: f32,
    gravity: f32,
) -> f32 {
    let t = (end[0] - start[0]).hypot(end[1] - start[1]) / max_speed.max(1.0);
    (t * jump_speed - 0.5 * gravity * t * t) - (end[2] - start[2])
}

/// Exact OG `CheckBotJumpArcClearance` (`0x100e0be0`): two straight hull sweeps through the
/// approximate jump apex (0.1s steps until first negative midpoint vertical velocity).
pub(crate) fn check_og_jump_arc_clearance(
    start: [f32; 3],
    end: [f32; 3],
    jump_speed: f32,
    max_speed: f32,
    gravity: f32,
    world_min_z: f32,
    mut trace_box: impl FnMut([f32; 3], [f32; 3]) -> (bool, f32),
) -> bool {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let len = dx.hypot(dy);
    let (vx, vy) = if len > 1e-6 {
        (max_speed * dx / len, max_speed * dy / len)
    } else {
        (0.0, 0.0)
    };
    let mut pos = start;
    let mut vz = jump_speed;
    for _ in 0..64 {
        if pos[2] <= world_min_z {
            break;
        }
        let vz_mid = vz - gravity * 0.05;
        vz -= gravity * 0.1;
        if vz_mid < 0.0 {
            let apex = pos;
            let (mut ss, mut frac) = trace_box(start, apex);
            if ss {
                (ss, frac) = trace_box([start[0], start[1], start[2] + 18.0], apex);
            }
            if ss || frac < 1.0 {
                return false;
            }
            let (mut ss2, mut frac2) = trace_box(apex, end);
            if ss2 || frac2 < 1.0 {
                (ss2, frac2) = trace_box(apex, [end[0], end[1], end[2] + 18.0]);
            }
            return !ss2 && frac2 >= 1.0;
        }
        pos = [pos[0] + vx * 0.1, pos[1] + vy * 0.1, pos[2] + vz_mid * 0.1];
    }
    false
}

/// Exact OG `FindBotJumpPathToTarget` (`0x100e0500`): scans visible waypoints (256-node / 32-hop)
/// for the best launch refpoint with `(abEnv_point_flags & 0xc3) != 0`, height margin `> -500.0`
/// (and `> -30.0` from closest edge point to target or a closer neighbor of `goal_idx`), and clear
/// jump arc. Returns `(path, Some(launch_pos))` on success.
pub(crate) fn find_og_jump_path_to_target(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    visible_hops: &std::collections::HashMap<usize, u8>,
    start_feet: [f32; 3],
    target_point: [f32; 3],
    jump_speed: f32,
    max_speed: f32,
    gravity: f32,
    rng_seed: &mut u32,
    mut trace_box: impl FnMut([f32; 3], [f32; 3]) -> (bool, f32),
) -> (Vec<[f32; 3]>, Option<[f32; 3]>) {
    if graph.is_empty() {
        return (Vec::new(), None);
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_eye = [start_feet[0], start_feet[1], start_feet[2] + 30.0];
    let start_idx = graph
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| dist_sq(a.origin, start_eye).total_cmp(&dist_sq(b.origin, start_eye)))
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
        return (Vec::new(), None);
    }
    let goal_orig = graph[goal_idx].origin;
    let vis_nodes: Vec<usize> = if !visible_hops.is_empty() {
        let mut nodes: Vec<usize> = visible_hops
            .keys()
            .copied()
            .filter(|&i| i < graph.len())
            .collect();
        nodes.sort_unstable_by_key(|&i| (visible_hops[&i], i));
        nodes
    } else {
        let mut visited = std::collections::HashSet::with_capacity(256);
        let mut q = std::collections::VecDeque::new();
        let mut out = Vec::with_capacity(256);
        visited.insert(start_idx);
        q.push_back((start_idx, 0u8));
        out.push(start_idx);
        while let Some((u, d)) = q.pop_front() {
            if out.len() >= 256 || d >= 32 {
                continue;
            }
            for &nb in &graph[u].neighbors {
                if nb < graph.len() && visited.insert(nb) {
                    out.push(nb);
                    q.push_back((nb, d + 1));
                    if out.len() >= 256 {
                        break;
                    }
                }
            }
        }
        out
    };
    let world_min_z = graph
        .iter()
        .map(|n| n.origin[2])
        .fold(f32::INFINITY, f32::min)
        - 128.0;

    let mut best_margin = -2000.0f32;
    let mut selected: Option<(usize, [f32; 3], usize)> = None;
    for u in vis_nodes {
        let pt = &graph[u];
        if pt.poi_type == 7
            || !(pt.origin[2] < goal_orig[2] || pt.has_breakaway)
            || pt.jump_edge_points.is_empty()
        {
            continue;
        }
        let m0 = calculate_og_jump_height_margin(pt.origin, goal_orig, jump_speed, max_speed, gravity);
        if !(m0 > -500.0 && m0 > best_margin) {
            continue;
        }
        let Some(&launch_pos) = pt
            .jump_edge_points
            .iter()
            .min_by(|&&a, &&b| dist_sq(a, goal_orig).total_cmp(&dist_sq(b, goal_orig)))
        else {
            continue;
        };
        let m = calculate_og_jump_height_margin(launch_pos, goal_orig, jump_speed, max_speed, gravity);
        if m > -30.0 {
            if check_og_jump_arc_clearance(
                pt.origin,
                goal_orig,
                jump_speed,
                max_speed,
                gravity,
                world_min_z,
                &mut trace_box,
            ) {
                best_margin = m;
                selected = Some((u, launch_pos, goal_idx));
            }
        } else {
            let dxy_goal = (launch_pos[0] - goal_orig[0]).hypot(launch_pos[1] - goal_orig[1]);
            for &nb in &graph[goal_idx].neighbors {
                if nb >= graph.len() {
                    continue;
                }
                let p = graph[nb].origin;
                let dx = p[0] - launch_pos[0];
                let dy = p[1] - launch_pos[1];
                if dx.abs() <= dxy_goal
                    && dy.abs() <= dxy_goal
                    && dx * dx + dy * dy <= dxy_goal * dxy_goal
                {
                    let m_nb = calculate_og_jump_height_margin(
                        launch_pos, p, jump_speed, max_speed, gravity,
                    );
                    if m_nb > -30.0
                        && check_og_jump_arc_clearance(
                            pt.origin,
                            p,
                            jump_speed,
                            max_speed,
                            gravity,
                            world_min_z,
                            &mut trace_box,
                        )
                    {
                        best_margin = m_nb;
                        selected = Some((u, launch_pos, nb));
                    }
                }
            }
        }
    }

    if let Some((launch_idx, launch_pos, land_idx)) = selected {
        let approach: Vec<[f32; 3]> = if start_idx == launch_idx {
            vec![graph[launch_idx].origin]
        } else {
            compute_og_recursive_path_steps(graph, start_feet, graph[launch_idx].origin, rng_seed)
                .into_iter()
                .filter_map(|s| match s {
                    RecursivePathStep::RefPoint(i) => Some(graph[i].origin),
                    RecursivePathStep::Destination(_) => None,
                })
                .collect()
        };
        if !approach.is_empty() {
            let mut out = Vec::with_capacity(approach.len() + 4);
            out.extend(approach);
            out.push(launch_pos);
            out.push(graph[land_idx].origin);
            if land_idx != goal_idx {
                out.push(graph[goal_idx].origin);
            }
            if out.last().is_none_or(|&last| dist_sq(last, target_point) > 1.0) {
                out.push(target_point);
            }
            if out.len() <= 64 {
                return (out, Some(launch_pos));
            }
        }
    }

    (Vec::new(), None)
}

/// Computes a full waypoint path using reverse-Dijkstra from `goal_idx` with hazard weights
/// (`trigger_hurt = 50`, `water = 3`, `breakaway/door = 2`) and `.take(32)` same-floor start search.
pub(crate) fn compute_reverse_dijkstra_path(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    mut has_los: impl FnMut([f32; 3], [f32; 3]) -> bool,
) -> Vec<[f32; 3]> {
    if graph.is_empty() {
        return vec![target_point];
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let goal_idx = graph
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            dist_sq(a.origin, target_point).total_cmp(&dist_sq(b.origin, target_point))
        })
        .map(|(i, _)| i)
        .unwrap();
    let mut rev_adj: Vec<Vec<usize>> = vec![Vec::new(); graph.len()];
    for (u, pt) in graph.iter().enumerate() {
        for &v in &pt.neighbors {
            if v < graph.len() {
                rev_adj[v].push(u);
            }
        }
    }
    let mut best_cost = vec![u32::MAX; graph.len()];
    let mut next_hop = vec![None; graph.len()];
    let mut heap = std::collections::BinaryHeap::new();
    best_cost[goal_idx] = 0;
    heap.push(std::cmp::Reverse((0u32, goal_idx)));
    while let Some(std::cmp::Reverse((cost, node))) = heap.pop() {
        if cost != best_cost[node] {
            continue;
        }
        for &prev in &rev_adj[node] {
            let step_cost = if graph[prev].has_trigger_hurt {
                50
            } else if graph[prev].has_water {
                3
            } else if graph[prev].has_breakaway || graph[prev].has_door_trigger {
                2
            } else {
                1
            };
            let next_cost = cost.saturating_add(step_cost);
            if next_cost < best_cost[prev] {
                best_cost[prev] = next_cost;
                next_hop[prev] = Some(node);
                heap.push(std::cmp::Reverse((next_cost, prev)));
            }
        }
    }
    let mut candidates: Vec<(usize, f32)> = graph
        .iter()
        .enumerate()
        .filter(|(i, _)| best_cost[*i] != u32::MAX)
        .map(|(i, pt)| (i, dist_sq(pt.origin, start)))
        .collect();
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
    let start_idx = candidates
        .iter()
        .take(32)
        .find(|(i, _)| {
            let o = graph[*i].origin;
            (o[2] - start[2]).abs() < 96.0 && has_los(start, o)
        })
        .or_else(|| {
            candidates
                .iter()
                .take(32)
                .find(|(i, _)| (graph[*i].origin[2] - start[2]).abs() < 96.0)
        })
        .or_else(|| candidates.first())
        .map(|(i, _)| *i)
        .unwrap_or_else(|| {
            graph
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| dist_sq(a.origin, start).total_cmp(&dist_sq(b.origin, start)))
                .map(|(i, _)| i)
                .unwrap()
        });
    if start_idx == goal_idx {
        return vec![target_point];
    }
    let mut out = Vec::new();
    if let Some(hop) = next_hop[start_idx] {
        let d_start = (graph[start_idx].origin[0] - start[0]).hypot(graph[start_idx].origin[1] - start[1]);
        let dz_start = (graph[start_idx].origin[2] - start[2]).abs();
        let d_hop = (graph[hop].origin[0] - start[0]).hypot(graph[hop].origin[1] - start[1]);
        let dz_hop = (graph[hop].origin[2] - start[2]).abs();
        let arrive_r = graph[start_idx].radius.max(96.0);
        if d_start > arrive_r && dz_start < 80.0 && d_start < d_hop && (dz_hop >= 96.0 || !has_los(start, graph[hop].origin)) {
            out.push(graph[start_idx].origin);
        }
        let mut curr = Some(hop);
        while let Some(u) = curr {
            if out.len() >= 63 {
                break;
            }
            out.push(graph[u].origin);
            if u == goal_idx {
                break;
            }
            curr = next_hop[u];
        }
    }
    out.push(target_point);
    out
}

#[cfg(test)]
pub(crate) fn domination_next_waypoint_goal(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
) -> [f32; 3] {
    domination_next_waypoint_goal_with_los(graph, start, target_point, |_, _| true)
}

/// Same as `domination_next_waypoint_goal`, preferring a connected start node
/// with clear line of sight and matching floor height (`|dz| < 96u`) so bots
/// do not snap through walls or across floors.
#[cfg(test)]
pub(crate) fn domination_next_waypoint_goal_with_los(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    has_los: impl FnMut([f32; 3], [f32; 3]) -> bool,
) -> [f32; 3] {
    compute_reverse_dijkstra_path(graph, start, target_point, has_los)
        .into_iter()
        .next()
        .unwrap_or(target_point)
}

/// Hierarchical fallback over `BotMaps/*_rmp.map` `refpointcluster` neighbor links
/// (`SearchWaypointPathRecursive` `0x100d1f10` cluster traversal).
#[allow(dead_code)]
pub(crate) fn cluster_next_waypoint_goal(
    clusters: &[crate::engine::bot_logic::RefPointCluster],
    start: [f32; 3],
    target_point: [f32; 3],
) -> Option<[f32; 3]> {
    if clusters.is_empty() {
        return None;
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_c = clusters
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| dist_sq(a.origin, start).total_cmp(&dist_sq(b.origin, start)))
        .map(|(i, _)| i)?;
    let goal_c = clusters
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            dist_sq(a.origin, target_point).total_cmp(&dist_sq(b.origin, target_point))
        })
        .map(|(i, _)| i)?;
    if start_c == goal_c {
        return Some(target_point);
    }
    let mut visited = vec![false; clusters.len()];
    let mut first_hop = vec![None; clusters.len()];
    let mut queue = std::collections::VecDeque::new();
    visited[start_c] = true;
    for &next in &clusters[start_c].neighbor_clusters {
        if next < clusters.len() && !visited[next] {
            visited[next] = true;
            first_hop[next] = Some(next);
            queue.push_back(next);
        }
    }
    while let Some(c) = queue.pop_front() {
        if c == goal_c {
            return first_hop[c].map(|hop| clusters[hop].origin);
        }
        let hop = first_hop[c];
        for &next in &clusters[c].neighbor_clusters {
            if next < clusters.len() && !visited[next] {
                visited[next] = true;
                first_hop[next] = hop;
                queue.push_back(next);
            }
        }
    }
    None
}

impl LoadedMap {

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
        // CheckPlayerWaterLevel (101220a0) samples half the view height.
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT * 0.5]) {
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
    pub fn step_target_speakers(&mut self, listener: [f32; 3], dt: f32) -> (Vec<SpeakerSoundEvent>, Vec<SpeakerSoundEvent>) {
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
            let dist = len3(d);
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
        for spk in &mut self.target_speakers {
            if spk.targetname.as_deref() == Some(key.as_str()) {
                // `SoundEmitterPlayOrToggle` (0x1014b460):
                // - non-looping (`spawnflags & 3 == 0`): fire weighted one-shot immediately
                // - looping (`spawnflags & 3 != 0`): toggle active loop state
                if (spk.spawnflags & 3) == 0 {
                    spk.next_play_time = 0.0;
                } else {
                    spk.loop_active = !spk.loop_active;
                }
            }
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
                    // SampleWorldAndDynamicLightingAtPoint (20049420) advances
                    // 256 slots for cosine, wrapping at the table boundary.
                    let lat = usize::from(p[6]) * 4;
                    let lng = usize::from(p[7]) * 4;
                    let sin = &super::WAVE_SINE;
                    dv[0] += sin[(lng + 256) & 1023] * sin[lat] * w;
                    dv[1] += sin[lng] * sin[lat] * w;
                    dv[2] += sin[(lat + 256) & 1023] * w;
                }
            }
            if total_w > 0.0 && total_w < 0.99 {
                let inv = 1.0 / total_w;
                for k in 0..3 {
                    a[k] *= inv;
                    d[k] *= inv;
                }
            }
            // r_AmbientLightScale, r_DirectLightScale + 32.0 * flIdentity_light ambient floor.
            for k in 0..3 {
                a[k] = (a[k] * ambient_scale + 32.0) / 255.0;
                d[k] = (d[k] * direct_scale) / 255.0;
            }
            let dir_n = normalize3_or(dv, self.sun_dir);
            (a, d, dir_n)
        } else {
            // SampleWorldAndDynamicLightingAtPoint (0x20049420) fallback when nLight_grid_point_count == 0:
            // ambient = (150.0 + 32.0) * flIdentity_light, direct = 150.0 * flIdentity_light.
            ([(150.0 + 32.0) / 255.0; 3], [150.0 / 255.0; 3], self.sun_dir)
        };
        let d_mag = len3(dir_col);
        let mut weighted_dir = [ldir[0] * d_mag, ldir[1] * d_mag, ldir[2] * d_mag];
        for &(lpos, lrad, lcol) in dlights {
            let d = [lpos[0] - pos[0], lpos[1] - pos[1], lpos[2] - pos[2]];
            let dist = len3(d);
            let clamped = dist.max(16.0);
            let contrib = (lrad * lrad * 16.0) / (clamped * clamped) / 255.0;
            for k in 0..3 {
                dir_col[k] += lcol[k] * contrib;
            }
            if dist > 1e-4 {
                let inv_dist = 1.0 / dist;
                for k in 0..3 {
                    weighted_dir[k] += (d[k] * inv_dist) * contrib;
                }
            }
        }
        let wlen = (weighted_dir[0] * weighted_dir[0] + weighted_dir[1] * weighted_dir[1] + weighted_dir[2] * weighted_dir[2]).sqrt();
        if wlen > 1e-4 {
            ldir = [weighted_dir[0] / wlen, weighted_dir[1] / wlen, weighted_dir[2] / wlen];
        }
        // OG clamps only ambient to nIdentity_light_byte (255 -> 1.0); direct stays unclamped
        // until ambient + max(0, dot(N, L)) * direct is clamped per vertex in ComputeDirectionalVertexColor.
        for k in 0..3 {
            amb[k] = amb[k].clamp(0.0, 1.0);
            dir_col[k] = dir_col[k].max(0.0);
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

    pub fn ground_surface_sounds(&self, feet: [f32; 3]) -> Option<&SurfaceMaterialSounds> {
        let start = [feet[0], feet[1], feet[2] + 2.0];
        let end = [feet[0], feet[1], feet[2] - 24.0];
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, 4.0];
        let mut best_frac = 1.0f32;
        let mut best_tex = None;
        if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
            start, end, min, max, self.first_node, CONTENTS_SOLID_MASK,
        ) && hit.fraction < best_frac {
            best_frac = hit.fraction;
            best_tex = tex;
        }
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max)
                && hit.fraction < best_frac
            {
                best_frac = hit.fraction;
                best_tex = None;
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let ls = std::array::from_fn(|i| start[i] - shift[i]);
            let le = std::array::from_fn(|i| end[i] - shift[i]);
            if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
                ls, le, min, max, lift.first_node, CONTENTS_SOLID_MASK,
            ) && hit.fraction < best_frac {
                best_frac = hit.fraction;
                best_tex = tex;
            }
        }
        let tex_idx = best_tex.and_then(|ti| usize::try_from(ti).ok())?;
        self.surface_material_sounds.get(tex_idx)?.as_ref()
    }

    pub fn take_rotator_sounds(&mut self) -> (Vec<RotatorSoundEvent>, Vec<RotatorSoundEvent>) {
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

    // Dedicated level clock starts at 1.0; initial corner lookup and departure
    // each schedule a 0.1 s think (100723d0, 100728c0). No player triggers.
    pub(super) fn warm_trace_lifts(&mut self, time: f32, dt: f64) -> Result<(), &'static str> {
        if self.lifts.is_empty() { return Ok(()); }
        let frames = ((time as f64 - 1.2) / dt).round().max(0.);
        if frames > 1_000_000. {
            return Err("launch time requires too many mover frames");
        }
        for _ in 0..frames as u32 {
            self.step_lifts(&mut [1e6; 3], &mut [0.0; 3], dt as f32);
        }
        Ok(())
    }

    pub fn step_brush_frame(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3],
        time: f32, dt: f32) -> DoorSounds {
        self.set_brush_server_time(time);
        let elapsed = (time - 1.2).clamp(0.0, dt);
        let elapsed = if elapsed > dt - 1e-5 { dt } else { elapsed };
        self.advance_lifts(feet, velocity, dt, elapsed)
    }

    /// Advance each lift once, triggered by and carrying all living actors.
    pub fn step_lifts(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32) -> DoorSounds {
        self.activate_lift_triggers(*feet);
        self.advance_lifts_motion(feet, velocity, dt, dt, true)
    }

    /// Synchronize each lift's `door_time` clock to the simulation start time.
    pub fn set_lift_time(&mut self, time: f32) {
        if time.is_finite() && time >= 0.0 {
            for lift in &mut self.lifts {
                lift.door_time = time;
            }
        }
    }

    /// OG frame-order motion pass (runs before player movement).
    pub fn step_lifts_og_motion(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32) -> DoorSounds {
        self.advance_lifts_motion(feet, velocity, dt, dt, false)
    }

    /// OG frame-order trigger pass (runs after player movement).
    pub fn step_lifts_og_triggers(&mut self, feet: [f32; 3]) {
        self.activate_lift_triggers(feet);
    }

    fn activate_lift_triggers(&mut self, player_feet: [f32; 3]) {
        // ServerWorldLinkObject (0x10059c40) expands every entity's absbox by ±1.0, and
        // ServerWorldCollectAreaObjectsRecursive (0x10059230) compares both expanded boxes
        // inclusively (2.0 total padding per axis).
        const ABSBOX_PAD: f32 = 2.0;
        let in_box = |feet: [f32; 3], tmin: [f32; 3], tmax: [f32; 3]| {
            feet[0] + PLAYER_RADIUS + ABSBOX_PAD >= tmin[0]
                && feet[0] - PLAYER_RADIUS - ABSBOX_PAD <= tmax[0]
                && feet[1] + PLAYER_RADIUS + ABSBOX_PAD >= tmin[1]
                && feet[1] - PLAYER_RADIUS - ABSBOX_PAD <= tmax[1]
                && feet[2] - ABSBOX_PAD <= tmax[2]
                && feet[2] + PLAYER_HEIGHT + ABSBOX_PAD >= tmin[2]
        };
        let bot_positions: Vec<[f32; 3]> = self.bots.iter()
            .filter(|b| b.health > 0)
            .map(|b| b.feet)
            .collect();
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                continue;
            }
            let now = lift.door_time;
            if now + 1e-5 < lift.trigger_cooldown_until {
                continue;
            }
            let triggered = std::iter::once(player_feet)
                .chain(bot_positions.iter().copied())
                .any(|f| {
                    in_box(f, lift.trigger_min, lift.trigger_max)
                        || lift.extra_triggers.iter().any(|&(tmin, tmax)| in_box(f, tmin, tmax))
                });
            if !triggered {
                continue;
            }
            lift.trigger_cooldown_until = now + lift.trigger_cooldown_sec;
            let wait_time = if lift.wait < 0.0 || (lift.spawnflags & 0x20 != 0) {
                f32::INFINITY
            } else {
                lift.wait
            };
            // DoorOnUse (0x10070260) -> StartDoorMotionTowardSecondEndpoint (0x10070500).
            match lift.phase {
                LiftPhase::Bottom | LiftPhase::Down => {
                    lift.phase = LiftPhase::Up;
                    lift.door_correction = None;
                    lift.door_leg = Some((now + (lift.distance - lift.offset) / lift.speed, lift.offset));
                }
                LiftPhase::Waiting(_) => {
                    if wait_time.is_finite() {
                        lift.phase = LiftPhase::Waiting(wait_time);
                        lift.door_leg = Some((now + wait_time, lift.distance));
                    }
                }
                LiftPhase::Up => {}
            }
        }
    }

    fn advance_lifts(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, train_dt: f32) -> DoorSounds {
        self.activate_lift_triggers(*feet);
        self.advance_lifts_motion(feet, velocity, dt, train_dt, true)
    }

    fn advance_lifts_motion(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, train_dt: f32, _pre_triggered: bool) -> DoorSounds {
        if !dt.is_finite() || dt <= 0.0 { return DoorSounds::default(); }
        let collision = &self.collision;
        let patch_collision = &self.patch_collision;
        let first_node = self.first_node;
        let mut actors: Vec<(&mut [f32; 3], &mut [f32; 3])> = vec![(feet, velocity)];
        actors.extend(self.bots.iter_mut().filter(|bot| bot.health > 0)
            .map(|bot| (&mut bot.feet, &mut bot.velocity)));
        let mut sounds = DoorSounds::default();
        let mut triggered_targets: Vec<String> = Vec::new();
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                let dt = train_dt;
                if dt <= 1e-6 { continue; }
                lift.damage_cooldown = (lift.damage_cooldown - dt).max(0.0);
                let prev_bounds_min = lift.bounds_min;
                let prev_bounds_max = lift.bounds_max;
                let prev_distance = lift.distance;
                let prev_direction = lift.direction;
                let prev_offset = lift.offset;
                let prev_waypoint_idx = lift.waypoint_idx;
                let prev_waypoint_wait = lift.waypoint_wait;
                let prev_leg = lift.train_leg;
                let prev_correction = lift.correction;
                let now = lift.train_time;
                lift.train_time += dt;
                let old_translation = lift.translation();
                let old_cur_max: [f32; 3] = std::array::from_fn(|i| prev_bounds_max[i] + prev_direction[i] * prev_offset);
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
                let mut teleported = false;
                let center = [
                    (lift.bounds_min[0] + lift.bounds_max[0]) * 0.5 + lift.direction[0] * lift.offset,
                    (lift.bounds_min[1] + lift.bounds_max[1]) * 0.5 + lift.direction[1] * lift.offset,
                    (lift.bounds_min[2] + lift.bounds_max[2]) * 0.5 + lift.direction[2] * lift.offset,
                ];
                if lift.waypoint_wait > 0.0 {
                    let deadline = lift.train_leg.map_or(now + lift.waypoint_wait, |leg| leg.0);
                    if let Some((until, speed)) = lift.correction {
                        if lift.train_time + 0.001 >= until {
                            lift.correction = None;
                            lift.offset = 0.;
                        } else {
                            lift.offset += speed * dt;
                        }
                    }
                    lift.waypoint_wait = (deadline - lift.train_time).max(0.);
                    if lift.waypoint_wait <= 0.001 {
                        lift.waypoint_wait = 0.0;
                        let prev_idx = lift.waypoint_idx;
                        let next_idx = (prev_idx + 1) % lift.waypoints.len();
                        teleported = lift.waypoints[next_idx].teleport;
                        depart_from_current(lift);
                        let start = deadline.max(now).min(lift.train_time);
                        lift.offset = (lift.train_time - start) * lift.speed;
                        lift.train_leg = Some((start + lift.distance / lift.speed, lift.translation()));
                        if let Some(path) = &lift.sounds.sound_start {
                            sounds.one_shots.push((path.clone(), center));
                        }
                    } else if let Some(path) = &lift.sounds.sound_idle {
                        sounds.active_loops.push((path.clone(), center));
                    }
                } else {
                    let old = lift.offset;
                    // StepMoverTowardTarget (10073870) schedules a final
                    // tenth of a second only if integration left a residual.
                    // Track the origin separately: accumulating displacement
                    // from zero loses float rounding at the model origin.
                    let (deadline, mut origin) = lift.train_leg.unwrap_or_else(|| {
                        (now + (lift.distance - old) / lift.speed, lift.translation())
                    });
                    let excess = (lift.train_time - deadline).clamp(0., dt);
                    let elapsed = dt - excess;
                    for i in 0..3 { origin[i] += lift.direction[i] * lift.speed * elapsed; }
                    lift.train_leg = Some((deadline, origin));
                    lift.offset = (old + lift.speed * elapsed).min(lift.distance);
                    if lift.train_time + 0.001 >= deadline {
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
                        lift.train_leg = None;
                        let wait = lift.waypoints[dest_idx].wait;
                        if wait > 0.0 {
                            lift.offset = 0.0;
                            let exact = (0..3).all(|i| origin[i] == lift.bounds_min[i] - lift.initial_bounds_min[i]);
                            let arrival = lift.train_time.min(deadline);
                            let until = arrival + if exact { 0. } else { 0.1 };
                            if !exact {
                                let residual = (0..3).map(|i| (lift.bounds_min[i] - lift.initial_bounds_min[i] - origin[i]) * lift.direction[i]).sum::<f32>();
                                lift.correction = Some((until, residual * 10.));
                                lift.offset = -residual + excess * residual * 10.;
                            }
                            lift.train_leg = Some((until + wait, origin));
                            lift.waypoint_wait = until + wait - lift.train_time;
                            if let Some(path) = &lift.sounds.sound_stop {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        } else {
                            let next_idx = (dest_idx + 1) % lift.waypoints.len();
                            teleported = lift.waypoints[next_idx].teleport;
                            depart_from_current(lift);
                            if let Some(path) = &lift.sounds.sound_start {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        }
                    } else if let Some(path) = &lift.sounds.sound_run {
                        sounds.active_loops.push((path.clone(), center));
                    }
                }
                // Match OG EntityMovePusherChain (0x1004b3c0) + EntityTryPushMoveWithRollback (0x1004aec0)
                // + HandleTrainBlockedDamage (0x10072970):
                // push actors caught by or riding on the moving train; if blocked against solid world
                // geometry (or unable to clear the train), roll back and apply dmg every 0.5s.
                let new_translation = lift.translation();
                let delta_move: [f32; 3] = std::array::from_fn(|i| new_translation[i] - old_translation[i]);
                let moved = !teleported && delta_move.iter().any(|v| v.abs() > 1e-5);
                if moved {
                    let cur_min: [f32; 3] = std::array::from_fn(|i| lift.bounds_min[i] + lift.direction[i] * lift.offset);
                    let cur_max: [f32; 3] = std::array::from_fn(|i| lift.bounds_max[i] + lift.direction[i] * lift.offset);
                    let prev_cur_min: [f32; 3] = std::array::from_fn(|i| prev_bounds_min[i] + prev_direction[i] * prev_offset);
                    let mut saved_actors: Vec<(usize, [f32; 3])> = Vec::new();
                    let mut blocked = false;
                    let world_solid_at = |f: [f32; 3]| -> bool {
                        let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                        let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                        (collision.box_contents(wmin, wmax, first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0)
                            || patch_collision.iter().any(|p| p.overlaps(wmin, wmax))
                    };
                    let train_solid_at = |f: [f32; 3], shift: [f32; 3], bmin: [f32; 3], bmax: [f32; 3]| -> bool {
                        let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                        let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                        if !(0..3).all(|i| wmax[i] > bmin[i] && wmin[i] < bmax[i]) {
                            return false;
                        }
                        let lmin: [f32; 3] = std::array::from_fn(|i| wmin[i] - shift[i]);
                        let lmax: [f32; 3] = std::array::from_fn(|i| wmax[i] - shift[i]);
                        collision.box_contents(lmin, lmax, lift.first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0
                    };
                    for idx in 0..actors.len() {
                        let feet = *actors[idx].0;
                        let overlaps_old_xy = feet[0] + PLAYER_RADIUS > prev_cur_min[0]
                            && feet[0] - PLAYER_RADIUS < old_cur_max[0]
                            && feet[1] + PLAYER_RADIUS > prev_cur_min[1]
                            && feet[1] - PLAYER_RADIUS < old_cur_max[1];
                        let riding = overlaps_old_xy
                            && actors[idx].1[2] <= 0.0
                            && feet[2] >= old_cur_max[2] - 2.0
                            && feet[2] <= old_cur_max[2] + 1.0;
                        let hit_by_moved = train_solid_at(feet, new_translation, cur_min, cur_max);
                        if !riding && !hit_by_moved {
                            continue;
                        }
                        let pushed: [f32; 3] = std::array::from_fn(|i| feet[i] + delta_move[i]);
                        if world_solid_at(pushed) || train_solid_at(pushed, new_translation, cur_min, cur_max) {
                            blocked = true;
                            break;
                        }
                        saved_actors.push((idx, feet));
                        *actors[idx].0 = pushed;
                    }
                    if blocked {
                        for (idx, old_feet) in saved_actors.into_iter().rev() {
                            *actors[idx].0 = old_feet;
                        }
                        lift.bounds_min = prev_bounds_min;
                        lift.bounds_max = prev_bounds_max;
                        lift.distance = prev_distance;
                        lift.direction = prev_direction;
                        lift.offset = prev_offset;
                        lift.waypoint_idx = prev_waypoint_idx;
                        lift.waypoint_wait = prev_waypoint_wait;
                        lift.train_leg = prev_leg;
                        lift.correction = prev_correction;
                        lift.train_time = now;
                        if lift.damage > 0.0 && lift.damage_cooldown <= 0.0 {
                            lift.damage_cooldown = 0.5;
                            sounds.crush_damage = sounds.crush_damage.max(lift.damage.round() as i32);
                        }
                    }
                }
                continue;
            }
            let top = lift.bounds_max[2] - 1.0 + lift.offset;
            let wait_time = if lift.wait < 0.0 || (lift.spawnflags & 0x20 != 0) {
                f32::INFINITY
            } else {
                lift.wait
            };
            let prev_time = lift.door_time;
            lift.door_time += dt;
            let waiting = matches!(lift.phase, LiftPhase::Waiting(_));
            let previous_phase = lift.phase;
            let old = lift.offset;
            match lift.phase {
                LiftPhase::Bottom => {}
                LiftPhase::Up => {
                    if let Some((until, corr_speed)) = lift.door_correction {
                        if lift.door_time + 0.001 >= until {
                            lift.door_correction = None;
                            lift.offset = lift.distance;
                            lift.phase = LiftPhase::Waiting(wait_time);
                            lift.door_leg = wait_time.is_finite().then_some((until + wait_time, lift.distance));
                        } else {
                            lift.offset += corr_speed * dt;
                        }
                    } else {
                        let (deadline, mut origin) = lift.door_leg.unwrap_or_else(|| {
                            (prev_time + (lift.distance - old) / lift.speed, old)
                        });
                        let excess = (lift.door_time - deadline).clamp(0.0, dt);
                        let elapsed = dt - excess;
                        origin += lift.speed * elapsed;
                        lift.door_leg = Some((deadline, origin));
                        lift.offset = origin.min(lift.distance);
                        if lift.door_time + 0.001 >= deadline {
                            let residual = lift.distance - origin;
                            let arrival = lift.door_time.min(deadline);
                            let residual_eps = (lift.distance * 1e-7).max(1e-6);
                            if residual.abs() > residual_eps && dt < 0.25 {
                                let until = arrival + 0.1;
                                let corr_speed = residual * 10.0;
                                lift.door_correction = Some((until, corr_speed));
                                lift.offset = origin + excess * corr_speed;
                            } else {
                                lift.offset = lift.distance;
                                lift.door_correction = None;
                                lift.phase = LiftPhase::Waiting(wait_time);
                                lift.door_leg = wait_time.is_finite().then_some((arrival + wait_time, lift.distance));
                            }
                        }
                    }
                }
                LiftPhase::Waiting(rem) => {
                    if wait_time.is_finite() {
                        let deadline = lift.door_leg.map_or(prev_time + rem, |l| l.0);
                        if lift.door_time + 0.001 >= deadline {
                            lift.phase = LiftPhase::Down;
                            let start = deadline.max(prev_time).min(lift.door_time);
                            let rem_dt = lift.door_time - start;
                            lift.offset = (lift.distance - lift.speed * rem_dt).max(0.0);
                            lift.door_leg = Some((start + lift.distance / lift.speed, lift.offset));
                            lift.door_correction = None;
                            if rem_dt * lift.speed >= lift.distance {
                                lift.offset = 0.0;
                                lift.phase = LiftPhase::Bottom;
                                lift.door_leg = None;
                            }
                        } else {
                            lift.phase = LiftPhase::Waiting((deadline - lift.door_time).max(0.0));
                        }
                    }
                }
                LiftPhase::Down => {
                    if let Some((until, corr_speed)) = lift.door_correction {
                        if lift.door_time + 0.001 >= until {
                            lift.door_correction = None;
                            lift.offset = 0.0;
                            lift.phase = LiftPhase::Bottom;
                            lift.door_leg = None;
                        } else {
                            lift.offset += corr_speed * dt;
                        }
                    } else {
                        let (deadline, mut origin) = lift.door_leg.unwrap_or_else(|| {
                            (prev_time + old / lift.speed, old)
                        });
                        let excess = (lift.door_time - deadline).clamp(0.0, dt);
                        let elapsed = dt - excess;
                        origin -= lift.speed * elapsed;
                        lift.door_leg = Some((deadline, origin));
                        lift.offset = origin.max(0.0);
                        if lift.door_time + 0.001 >= deadline {
                            let residual = -origin;
                            let arrival = lift.door_time.min(deadline);
                            let residual_eps = (lift.distance * 1e-7).max(1e-6);
                            if residual.abs() > residual_eps && dt < 0.25 {
                                let until = arrival + 0.1;
                                let corr_speed = residual * 10.0;
                                lift.door_correction = Some((until, corr_speed));
                                lift.offset = origin + excess * corr_speed;
                            } else {
                                lift.offset = 0.0;
                                lift.door_correction = None;
                                lift.phase = LiftPhase::Bottom;
                                lift.door_leg = None;
                            }
                        }
                    }
                }
            }
            let (bounds_min, bounds_max, direction) = (lift.bounds_min, lift.bounds_max, lift.direction);
            let pmin = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
            let pmax = [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT];
            let base_shift: [f32; 3] = std::array::from_fn(|i| lift.bounds_min[i] - lift.initial_bounds_min[i]);
            let motion = |feet: &[f32; 3], velocity: &[f32; 3], offset: f32| {
                let overlaps = feet[0] + PLAYER_RADIUS >= bounds_min[0]
                    && feet[0] - PLAYER_RADIUS <= bounds_max[0]
                    && feet[1] + PLAYER_RADIUS >= bounds_min[1]
                    && feet[1] - PLAYER_RADIUS <= bounds_max[1];
                let on_recessed_floor = || -> bool {
                    if feet[2] < bounds_min[2] + old || feet[2] >= top - 2.0 {
                        return false;
                    }
                    let local_start: [f32; 3] = std::array::from_fn(|i| feet[i] - (base_shift[i] + direction[i] * old));
                    let local_end = [local_start[0], local_start[1], local_start[2] - 0.25];
                    collision
                        .trace_world_brushes(local_start, local_end, pmin, pmax, lift.first_node, CONTENTS_SOLID_MASK)
                        .is_ok_and(|hit| !hit.start_solid && hit.fraction < 1.0 && hit.normal[2] >= 0.7)
                };
                // Allow small positive 1.001 clip overbounce residual (<= 1.0) while riding.
                let riding = direction == [0.0, 0.0, 1.0] && overlaps && velocity[2] <= 1.0
                    && ((feet[2] >= top - 2.0 && feet[2] <= top + 0.25) || on_recessed_floor());
                let caught = !riding && direction == [0.0, 0.0, 1.0] && overlaps && offset > old
                    && feet[2] >= bounds_min[2] + old && feet[2] < top + offset - old
                    && {
                        let local: [f32; 3] = std::array::from_fn(|i| feet[i] - (base_shift[i] + direction[i] * offset));
                        collision
                            .trace_world_brushes(local, local, pmin, pmax, lift.first_node, CONTENTS_SOLID_MASK)
                            .map_or(true, |hit| hit.start_solid || hit.all_solid)
                    };
                // EntityTryPushMoveWithRollback (0x1004aec0) translates pushed entities by full delta_move.
                let z = feet[2] + offset - old;
                (riding, caught, z)
            };
            // Match OG EntityMovePusherChain (0x1004b3c0) + EntityTryPushMoveWithRollback
            // (0x1004aec0) + DoorOnBlocked (0x10070980) / HandleMoverBlockedEntity (0x10071240):
            // do not carry or crush an actor into static world geometry. Roll back, apply door
            // dmg (default 2.0 on func_door), and reverse direction unless spawnflags & 4.
            let mut blocked = false;
            if lift.offset > old {
                blocked = actors.iter().any(|(feet, velocity)| {
                    let (riding, caught, carried_z) = motion(feet, velocity, lift.offset);
                    let carried = riding || caught;
                    carried && [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dx|
                    [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dy| {
                        let point = [feet[0] + dx, feet[1] + dy, carried_z + PLAYER_HEIGHT - 1.0];
                        collision.find_point_leaf(point, first_node).ok()
                            .and_then(|leaf| collision.point_contents_in_leaf(leaf, point).ok())
                            .is_some_and(|contents| contents & CONTENTS_SOLID_MASK != 0)
                    }))
                });
            }
            if !blocked && lift.offset != old {
                let delta_move: [f32; 3] = std::array::from_fn(|i| direction[i] * (lift.offset - old));
                let new_translation = lift.translation();
                let cur_min: [f32; 3] = std::array::from_fn(|i| bounds_min[i] + direction[i] * lift.offset);
                let cur_max: [f32; 3] = std::array::from_fn(|i| bounds_max[i] + direction[i] * lift.offset);
                let world_solid_at = |f: [f32; 3]| -> bool {
                    let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                    let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                    (collision.box_contents(wmin, wmax, first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0)
                        || patch_collision.iter().any(|p| p.overlaps(wmin, wmax))
                };
                let mover_solid_at = |f: [f32; 3], shift: [f32; 3]| -> bool {
                    let wmin = [f[0] - PLAYER_RADIUS, f[1] - PLAYER_RADIUS, f[2] + 1.0];
                    let wmax = [f[0] + PLAYER_RADIUS, f[1] + PLAYER_RADIUS, f[2] + PLAYER_HEIGHT - 1.0];
                    if !(0..3).all(|i| wmax[i] > cur_min[i] && wmin[i] < cur_max[i]) {
                        return false;
                    }
                    let lmin: [f32; 3] = std::array::from_fn(|i| wmin[i] - shift[i]);
                    let lmax: [f32; 3] = std::array::from_fn(|i| wmax[i] - shift[i]);
                    collision.box_contents(lmin, lmax, lift.first_node).unwrap_or(0) & CONTENTS_SOLID_MASK != 0
                };
                blocked = actors.iter().any(|(feet, velocity)| {
                    let (riding, caught, _) = motion(feet, velocity, lift.offset);
                    let carried = riding || caught;
                    if carried {
                        return false;
                    }
                    if !mover_solid_at(**feet, new_translation) {
                        return false;
                    }
                    let pushed: [f32; 3] = std::array::from_fn(|i| feet[i] + delta_move[i]);
                    world_solid_at(pushed) || mover_solid_at(pushed, new_translation)
                });
            }
            if blocked {
                lift.offset = old;
                if lift.damage > 0.0 {
                    sounds.crush_damage = sounds.crush_damage.max(lift.damage.round() as i32);
                }
                if lift.spawnflags & 4 == 0 {
                    match lift.phase {
                        LiftPhase::Up => lift.phase = LiftPhase::Down,
                        LiftPhase::Down => lift.phase = LiftPhase::Up,
                        _ => {}
                    }
                }
            }
            // EntityTryPushMoveWithRollback (0x1004aec0) never modifies velocity on pushed entities.
            for (feet, velocity) in &mut actors {
                let (riding, caught, carried_z) = motion(feet, velocity, lift.offset);
                if riding || caught {
                    feet[2] = carried_z;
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
                || (!lift.automatic && waiting && matches!(lift.phase, LiftPhase::Down))
                || (_pre_triggered && previous_phase == LiftPhase::Up && old == 0.0 && moved);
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
                // Exact OG CSMGMDoorObject endpoint trigger bits:
                // 0x4000 = start opening (10070500), 0x1000 = finish opening / TOP (100706e0),
                // 0x8000 = start closing (10070330), 0x2000 = finish closing / BOTTOM (10070850).
                // Keep `(sf & 0xf000 == 0)` on open start for func_button / default triggers.
                let sf = lift.spawnflags;
                let open_started = (previous_phase == LiftPhase::Bottom && lift.phase == LiftPhase::Up)
                    || (_pre_triggered && previous_phase == LiftPhase::Up && old == 0.0 && moved);
                let close_started = waiting && lift.phase == LiftPhase::Down;
                let open_ended = previous_phase == LiftPhase::Up && matches!(lift.phase, LiftPhase::Waiting(_));
                let close_ended = previous_phase == LiftPhase::Down && lift.phase == LiftPhase::Bottom;
                let fire_open_start = open_started && ((sf & 0x4000 != 0) || (sf & 0xf000 == 0));
                let fire_close_start = close_started && (sf & 0x8000 != 0);
                let fire_open_end = open_ended && (sf & 0x1000 != 0);
                let fire_close_end = close_ended && (sf & 0x2000 != 0);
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

    /// Trace against unbroken `func_breakable` brushes along a ray, returning `(index, dist, hit_pos)`.
    pub fn trace_breakable_ray(
        &self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
    ) -> Option<(usize, f32, [f32; 3])> {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len < 1e-6 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let mut best: Option<(usize, f32)> = None;
        for (idx, brk) in self.breakables.iter().enumerate() {
            if brk.broken { continue; }
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                if ndir[axis].abs() < 1e-6 {
                    if start[axis] < brk.bounds_min[axis] || start[axis] > brk.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / ndir[axis];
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
        if self.trace_ray(start, ndir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + ndir[0] * t, start[1] + ndir[1] * t, start[2] + ndir[2] * t];
        Some((idx, t, hit_pos))
    }

    pub(super) fn apply_breakable_damage(
        &mut self,
        idx: usize,
        hit_pos: [f32; 3],
        dir: [f32; 3],
        damage: f32,
    ) -> bool {
        // ApplyEntityDamageAndKnockback (0x101131e0):
        // - `damage == 0.0` becomes `0.1` (`0x1011325e`).
        // - `0.0 < flHealth < 1.0` snaps to `0.0` (`0x101139a6`, `_DAT_10156420 = 1.0`).
        let dmg = if damage == 0.0 { 0.1 } else { damage };
        let brk = &mut self.breakables[idx];
        brk.health -= dmg;
        if brk.health > 0.0 && brk.health < 1.0 {
            brk.health = 0.0;
        }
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
        broke_now
    }

    /// Damage an unbroken `func_breakable` along a ray, toggling any targeted `light` styles on break.
    pub fn damage_breakable_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool)> {
        if damage <= 0 {
            return None;
        }
        let (idx, _t, hit_pos) = self.trace_breakable_ray(start, dir, max_dist)?;
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let broke_now = self.apply_breakable_damage(idx, hit_pos, ndir, damage as f32);
        Some((hit_pos, broke_now))
    }

    /// Damage an unbroken `func_breakable` along a hitscan ray using `ServerFireHitscanAndSpawnImpact`
    /// (`0x1011b060`) distance falloff for lead weapons (`Pistol`, `Shotgun`).
    pub fn damage_breakable_ray_weapon(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        base_damage: i32,
        weapon_idx: usize,
        rules: &WeaponRulesOverrides,
    ) -> Option<([f32; 3], bool)> {
        if base_damage < 0 {
            return None;
        }
        let (idx, dist, hit_pos) = self.trace_breakable_ray(start, dir, max_dist)?;
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let (dmg, _) = hitscan_damage_and_knockback(weapon_idx, dist, base_damage, 0, rules);
        let broke_now = self.apply_breakable_damage(idx, hit_pos, ndir, dmg as f32);
        Some((hit_pos, broke_now))
    }

    /// Apply explosion radius damage to unbroken `func_breakable` brushes matching
    /// `ApplyRadiusDamageToEntities` (`0x10113e50`). Returns the centers of broken brushes.
    pub fn damage_breakables_splash(
        &mut self,
        origin: [f32; 3],
        radius: f32,
        damage: i32,
    ) -> Vec<[f32; 3]> {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return Vec::new();
        }
        let rad_sq = radius * radius;
        let inv_rad_sq = 1.0 / rad_sq;
        let mut hits = Vec::new();
        for (idx, brk) in self.breakables.iter().enumerate() {
            if brk.broken { continue; }
            let (center, closest, dist_sq) = aabb_closest_point(origin, brk.bounds_min, brk.bounds_max);
            let raw = (rad_sq - dist_sq) * inv_rad_sq * damage as f32;
            if raw <= 0.0 {
                continue;
            }
            let cdelta = [closest[0] - origin[0], closest[1] - origin[1], closest[2] - origin[2]];
            let cdist = (cdelta[0] * cdelta[0] + cdelta[1] * cdelta[1] + cdelta[2] * cdelta[2]).sqrt();
            let delta = [center[0] - origin[0], center[1] - origin[1], center[2] - origin[2]];
            let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            let dir = if dist > 1e-4 {
                [delta[0] / dist, delta[1] / dist, delta[2] / dist]
            } else {
                [0.0, 0.0, 1.0]
            };
            if cdist > 1.0 {
                // Trace to the closest face point (stopping 1u short) so thick breakable brushes
                // cannot self-occlude when checking splash visibility.
                let cdir = [cdelta[0] / cdist, cdelta[1] / cdist, cdelta[2] / cdist];
                if self.trace_ray(origin, cdir, cdist - 1.0).is_some() {
                    continue;
                }
            }
            hits.push((idx, center, dir, (raw as i32) as f32));
        }
        let mut broken_positions = Vec::new();
        for (idx, center, dir, dmg) in hits {
            if self.apply_breakable_damage(idx, center, dir, dmg) {
                broken_positions.push(center);
            }
        }
        broken_positions
    }

    /// Trace against shootable `func_button` brushes (`health > 0`), returning `(index, dist, hit_pos)`.
    pub fn trace_button_ray(
        &self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
    ) -> Option<(usize, f32, [f32; 3])> {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len < 1e-6 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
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
                if ndir[axis].abs() < 1e-6 {
                    if start[axis] < trig.bounds_min[axis] || start[axis] > trig.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / ndir[axis];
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
        if self.trace_ray(start, ndir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + ndir[0] * t, start[1] + ndir[1] * t, start[2] + ndir[2] * t];
        Some((idx, t, hit_pos))
    }

    pub(super) fn apply_button_damage(&mut self, idx: usize, damage: f32) {
        let dmg = if damage == 0.0 { 0.1 } else { damage };
        let now = self.rotator_time;
        let trig = &mut self.effect_triggers[idx];
        trig.health -= dmg;
        if trig.health > 0.0 && trig.health < 1.0 {
            trig.health = 0.0;
        }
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
    }

    /// Damage a shootable `func_button` (`health > 0`) along a ray (`ButtonKilledCallback` `0x1006d190`).
    pub fn damage_button_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<[f32; 3]> {
        if damage <= 0 {
            return None;
        }
        let (idx, _t, hit_pos) = self.trace_button_ray(start, dir, max_dist)?;
        self.apply_button_damage(idx, damage as f32);
        Some(hit_pos)
    }

    /// Damage a shootable `func_button` along a hitscan ray using lead-weapon distance falloff.
    pub fn damage_button_ray_weapon(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        base_damage: i32,
        weapon_idx: usize,
        rules: &WeaponRulesOverrides,
    ) -> Option<[f32; 3]> {
        if base_damage < 0 {
            return None;
        }
        let (idx, dist, hit_pos) = self.trace_button_ray(start, dir, max_dist)?;
        let (dmg, _) = hitscan_damage_and_knockback(weapon_idx, dist, base_damage, 0, rules);
        let eff_dmg = if dmg == 0 { 0.1 } else { dmg as f32 };
        self.apply_button_damage(idx, eff_dmg);
        Some(hit_pos)
    }

    /// Apply explosion radius damage to shootable `func_button` brushes
    /// (`ApplyRadiusDamageToEntities` `0x10113e50`).
    pub fn damage_buttons_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return;
        }
        let rad_sq = radius * radius;
        let inv_rad_sq = 1.0 / rad_sq;
        let mut hits = Vec::new();
        for (idx, trig) in self.effect_triggers.iter().enumerate() {
            if !trig.is_button || trig.max_health <= 0.0 || (trig.once && trig.fired) {
                continue;
            }
            let (_, closest, dist_sq) = aabb_closest_point(origin, trig.bounds_min, trig.bounds_max);
            let raw = (rad_sq - dist_sq) * inv_rad_sq * damage as f32;
            if raw <= 0.0 {
                continue;
            }
            let cdelta = [closest[0] - origin[0], closest[1] - origin[1], closest[2] - origin[2]];
            let cdist = (cdelta[0] * cdelta[0] + cdelta[1] * cdelta[1] + cdelta[2] * cdelta[2]).sqrt();
            if cdist > 1.0 {
                let cdir = [cdelta[0] / cdist, cdelta[1] / cdist, cdelta[2] / cdist];
                if self.trace_ray(origin, cdir, cdist - 1.0).is_some() {
                    continue;
                }
            }
            hits.push((idx, (raw as i32) as f32));
        }
        for (idx, dmg) in hits {
            self.apply_button_damage(idx, dmg);
        }
    }

    /// Direct `SOLID_BSP` impact damage applied after detonation by Rocket (`0x1005f5f0`)
    /// and HyperBlaster (`0x1005e680`) when the struck breakable is still alive.
    pub fn damage_breakable_direct_if_alive(&mut self, idx: usize, origin: [f32; 3], damage: i32) -> Option<[f32; 3]> {
        let brk = self.breakables.get(idx)?;
        if brk.broken || brk.health <= 0.0 || damage <= 0 {
            return None;
        }
        let center = [
            (brk.bounds_min[0] + brk.bounds_max[0]) * 0.5,
            (brk.bounds_min[1] + brk.bounds_max[1]) * 0.5,
            (brk.bounds_min[2] + brk.bounds_max[2]) * 0.5,
        ];
        let delta = [center[0] - origin[0], center[1] - origin[1], center[2] - origin[2]];
        let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt().max(1e-6);
        let dir = [delta[0] / len, delta[1] / len, delta[2] / len];
        self.apply_breakable_damage(idx, center, dir, damage as f32).then_some(center)
    }

    /// Direct `SOLID_BSP` impact damage applied after detonation by Rocket (`0x1005f5f0`)
    /// and HyperBlaster (`0x1005e680`) when the struck shootable button is still alive.
    pub fn damage_button_direct_if_alive(&mut self, idx: usize, damage: i32) {
        let Some(trig) = self.effect_triggers.get(idx) else { return };
        if !trig.is_button || trig.max_health <= 0.0 || (trig.once && trig.fired) || trig.health <= 0.0 || damage <= 0 {
            return;
        }
        self.apply_button_damage(idx, damage as f32);
    }

    /// World-space `BarrelEnd` tag origin on the active first-person viewmodel (`0x26`/`0x53`),
    /// falling back to the standard forward-and-down muzzle offset if no `BarrelEnd` bone exists.
    pub fn view_weapon_barrel_world_pos(
        &self,
        active_weapon: usize,
        basis: CameraBasis,
        pose: ViewWeaponPose,
    ) -> [f32; 3] {
        let CameraBasis { eye: eye_pos, fwd: cam_fwd, right: cam_right, up: cam_up, fov, aspect } = basis;
        let ViewWeaponPose { fire_elapsed, release_elapsed, shotgun_reload } = pose;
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
                    let n = flare.normal;
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                    let f = [n[0] / len, n[1] / len, n[2] / len];
                    let mut r = [-f[1], f[0], 0.0];
                    let rl = (r[0] * r[0] + r[1] * r[1]).sqrt();
                    r = if rl < 1e-4 { [0.0, 1.0, 0.0] } else { [r[0] / rl, r[1] / rl, 0.0] };
                    let u = [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]];
                    let mut spray = ParticleSprayInstance::new(pos, 0.0, cfg.clone());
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
        for brk in &self.breakables {
            if brk.intersects(min, max) {
                contents |= self.collision.box_contents(
                    brk.local_point(min), brk.local_point(max), brk.first_node,
                ).unwrap_or(0);
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let cur_min: [f32; 3] = std::array::from_fn(|i| lift.bounds_min[i] + lift.direction[i] * lift.offset);
            let cur_max: [f32; 3] = std::array::from_fn(|i| lift.bounds_max[i] + lift.direction[i] * lift.offset);
            if (0..3).all(|i| max[i] > cur_min[i] && min[i] < cur_max[i]) {
                let local_min = std::array::from_fn(|i| min[i] - shift[i]);
                let local_max = std::array::from_fn(|i| max[i] - shift[i]);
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
        self.trace_player_box_height(start, end, PLAYER_HEIGHT, actors)
    }

    pub(super) fn trace_player_box_height(
        &self,
        start: [f32; 3],
        end: [f32; 3],
        height: f32,
        actors: &[[f32; 3]],
    ) -> Result<crate::renderer::formats::slv::BrushTrace, crate::renderer::formats::slv::SlvError>
    {
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, height];
        let mut result = self.trace_world_box(start, end, min, max)?;
        // Keep damage rays separate: they check world occlusion up to the pane.
        let sweep_min = std::array::from_fn(|i| start[i].min(end[i]) + min[i] - 1.0);
        let sweep_max = std::array::from_fn(|i| start[i].max(end[i]) + max[i] + 1.0);
        for brk in &self.breakables {
            if !brk.intersects(sweep_min, sweep_max) { continue; }
            let hit = self.collision.trace_world_brushes(
                brk.local_point(start), brk.local_point(end), min, max, brk.first_node, CONTENTS_SOLID_MASK,
            )?;
            result.start_solid |= hit.start_solid;
            result.all_solid |= hit.all_solid;
            if hit.fraction < result.fraction {
                result.fraction = hit.fraction;
                result.normal = hit.normal;
            }
        }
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
        self.trace_box_mask(start, end, min, max, CONTENTS_SOLID_MASK).map(|(hit, _)| hit)
    }

    pub(super) fn trace_box_mask(&self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3], mask: u32)
        -> Result<(crate::renderer::formats::slv::BrushTrace, bool), crate::renderer::formats::slv::SlvError>
    {
        self.trace_box_surface(start, end, min, max, mask).map(|(hit, sky, _)| (hit, sky))
    }

    pub(super) fn trace_box_surface(&self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3], mask: u32)
        -> Result<(crate::renderer::formats::slv::BrushTrace, bool, [f32; 3]), crate::renderer::formats::slv::SlvError>
    {
        let (mut result, tex) = self.collision.trace_world_brush_texture_info(start, end, min, max, self.first_node, mask)?;
        let mut sky = tex.and_then(|t| self.sky_texture_infos.get(t as usize)).copied().unwrap_or(false);
        let mut velocity = [0.0; 3];
        let mut merge = |hit: crate::renderer::formats::slv::BrushTrace, lift: Option<&Lift>| {
            result.start_solid |= hit.start_solid;
            result.all_solid |= hit.all_solid;
            if hit.fraction < result.fraction {
                sky = false;
                velocity = lift.map_or([0.0; 3], |l| {
                    let speed = if !l.waypoints.is_empty() {
                        match l.phase {
                            LiftPhase::Up if l.waypoint_wait <= 0.0 => l.speed,
                            LiftPhase::Up => l.correction.map_or(0., |(_, speed)| speed),
                            LiftPhase::Down => -l.speed,
                            _ => 0.0,
                        }
                    } else if let Some((_, corr)) = l.door_correction {
                        corr
                    } else {
                        match l.phase {
                            LiftPhase::Up => l.speed,
                            LiftPhase::Down => -l.speed,
                            _ => 0.0,
                        }
                    };
                    l.direction.map(|d| d * speed)
                });
                result.fraction = hit.fraction;
                result.normal = hit.normal;
            }
        };
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max) {
                merge(crate::renderer::formats::slv::BrushTrace {
                    fraction: hit.fraction, normal: hit.normal, start_solid: false, all_solid: false,
                }, None);
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let local_start = std::array::from_fn(|i| start[i] - shift[i]);
            let local_end = std::array::from_fn(|i| end[i] - shift[i]);
            merge(self.collision.trace_world_brushes(local_start, local_end, min, max, lift.first_node, mask)?, Some(lift));
        }
        for rot in &self.rotators {
            // Transform the sweep into model space, keeping the projectile
            // cube axis-aligned in that space.
            let (mut local_min, mut local_max) = (min, max);
            if mask != super::projectile::PROJECTILE_MASK {
                local_min = [f32::INFINITY; 3];
                local_max = [f32::NEG_INFINITY; 3];
                for corner in 0..8 {
                    let offset = std::array::from_fn(|i| if corner & (1 << i) == 0 { min[i] } else { max[i] });
                    let rotated = rot.rotate_vector(offset, self.rotator_time, true);
                    for i in 0..3 {
                        local_min[i] = local_min[i].min(rotated[i]);
                        local_max[i] = local_max[i].max(rotated[i]);
                    }
                }
            }
            let local_start = rot.local_point(start, self.rotator_time);
            let local_end = rot.local_point(end, self.rotator_time);
            let mut hit = self.collision.trace_world_brushes(local_start, local_end, local_min, local_max,
                rot.first_node, mask)?;
            hit.normal = rot.rotate_vector(hit.normal, self.rotator_time, false);
            merge(hit, None);
        }
        Ok((result, sky, velocity))
    }

    /// Step player physics with gravity, jumping, ladder climbing, step-up, and BSP collision (SLV Z-up).
    pub fn step_flying_player(&self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32) {
        let actors: Vec<_> = self.bots.iter().filter(|bot| bot.health > 0).map(|bot| bot.feet).collect();
        super::slide_move_candidate(feet, velocity, dt, 0.0, None, |start, end| {
            self.trace_player_box(start, end, &actors).unwrap_or(crate::renderer::formats::slv::BrushTrace {
                fraction: 0.0, normal: [0.0; 3], start_solid: true, all_solid: true,
            })
        });
    }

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
        self.step_player_timed(feet, velocity, on_ground, wish_xy, jump, _sprint, pitch_deg, dt, &mut 0., &mut 0.);
    }

    pub fn step_player_timed(&self, feet: &mut [f32; 3], velocity: &mut [f32; 3],
        on_ground: &mut bool, wish_xy: [f32; 2], jump: bool, sprint: bool,
        pitch_deg: f32, dt: f32, knockback_time: &mut f32, landing_time: &mut f32) {
        let actors: Vec<_> = self.bots.iter().filter(|bot| bot.health > 0).map(|bot| bot.feet).collect();
        self.step_player_with_actors(feet, velocity, on_ground, wish_xy, jump, sprint, pitch_deg, dt, &actors, knockback_time, landing_time);
    }

    pub(super) fn step_player_with_actors(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        sprint: bool,
        pitch_deg: f32,
        dt: f32,
        actors: &[[f32; 3]],
        knockback_time: &mut f32,
        landing_time: &mut f32,
    ) {
        self.step_player_with_actors_full(
            feet, velocity, on_ground, wish_xy, jump, sprint, pitch_deg, dt, actors,
            knockback_time, landing_time, None, false, None, None, !jump,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn step_player_with_actors_full(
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
        knockback_time: &mut f32,
        landing_time: &mut f32,
        wish_speed_override: Option<f32>,
        crouch: bool,
        mut ducked: Option<&mut bool>,
        mut jump_held: Option<&mut bool>,
        clear_jump_held: bool,
    ) {
        // StepPlayerMovementSimulation (10122960) caps each command slice.
        let mut dt = dt.min(1.);
        while dt > 0.066 {
            self.step_player_with_actors_full(
                feet, velocity, on_ground, wish_xy, jump, _sprint, pitch_deg, 0.066, actors,
                knockback_time, landing_time, wish_speed_override, crouch,
                ducked.as_deref_mut(), jump_held.as_deref_mut(), clear_jump_held,
            );
            dt -= 0.066;
        }
        *knockback_time = (*knockback_time - dt).max(0.);
        *landing_time = (*landing_time - dt).max(0.);
        let previous_vz = velocity[2];
        let kicked = *knockback_time > 0.;

        // ExecutePlayerMoveStep (0x101225d0:103): clear PMF_JUMP_HELD when up_move < 10.
        if clear_jump_held {
            if let Some(held) = jump_held.as_deref_mut() {
                *held = false;
            }
        }

        // SetPlayerMovementBounds (0x101221a0:55-86): shrink/restore hull height for PMF_DUCKED.
        let is_ducked = if let Some(d) = ducked.as_deref_mut() {
            if crouch {
                *d = true;
            } else if *d {
                if self.trace_player_box_height(*feet, *feet, PLAYER_HEIGHT, actors).is_ok_and(|h| !h.all_solid) {
                    *d = false;
                }
            }
            *d
        } else {
            false
        };
        let height = if is_ducked { PLAYER_HEIGHT * 0.5 } else { PLAYER_HEIGHT };

        // ExecutePlayerMoveStep (0x101225d0:148-151): unstuck check runs before ground probe & accel.
        if self.trace_player_box_height(*feet, *feet, height, actors).is_ok_and(|h| h.all_solid) {
            'unstuck: for dist in [1.0f32, 2.0, 4.0] {
                for (dx, dy, dz) in [
                    (0.0, 0.0, dist),
                    (dist, 0.0, 0.0), (-dist, 0.0, 0.0), (0.0, dist, 0.0), (0.0, -dist, 0.0),
                    (dist, dist, 0.0), (-dist, dist, 0.0), (dist, -dist, 0.0), (-dist, -dist, 0.0),
                ] {
                    let cand = [feet[0] + dx, feet[1] + dy, feet[2] + dz];
                    if self.trace_player_box_height(cand, cand, height, actors).is_ok_and(|h| !h.all_solid) {
                        *feet = cand;
                        break 'unstuck;
                    }
                }
            }
        }

        let on_ladder = (self.box_contents(*feet, PLAYER_RADIUS + 4.0, height) & CONTENTS_LADDER) != 0;
        let water_level = if on_ladder { 0 } else { self.player_water_level(*feet) };
        let swimming = water_level >= 2;
        // PlayerCategorizeGroundTrace runs before friction as well as after
        // movement. A blast can invalidate the preceding frame's contact.
        if !on_ladder && !swimming {
            let below = [feet[0], feet[1], feet[2] - 0.25];
            if let Ok(hit) = self.trace_player_box_height(*feet, below, height, actors) {
                let separating = velocity[2] > 0. &&
                    (0..3).map(|i| velocity[i] * hit.normal[i]).sum::<f32>() > 10.;
                *on_ground = !hit.all_solid && hit.fraction < 1. && hit.normal[2] >= 0.7 && !separating;
            }
        }
        // Exact OG `ShineEng.dll` water physics cvars (`RegisterVariablesOnce_1011e730`):
        // `pl_WaterFriction = 1.0`, `pl_WaterAccelerate = 4.0`, `pl_SwimScale = 0.5`,
        // `pl_WadeScale = 0.7`, `pl_waterjump_factor = 0.1`, `pl_DuckScale = 0.25`.
        const OG_WATER_FRICTION: f32 = 1.0;
        const OG_WATER_ACCELERATE: f32 = 4.0;
        const OG_SWIM_SCALE: f32 = 0.5;
        const OG_WADE_SCALE: f32 = 0.7;
        const OG_WATERJUMP_FACTOR: f32 = 0.1;
        const OG_DUCK_SCALE: f32 = 0.25;
        let raw_wish = wish_speed_override.unwrap_or(self.movement.player_speed);
        let can_jump = match jump_held.as_deref() {
            Some(true) => false,
            _ => jump,
        };
        let mut jumped = false;
        if on_ladder {
            // OG `pl_maxladder_h_speed` (`0x101918d4`) = 50 u/s.
            velocity[0] = wish_xy[0] * 50.0;
            velocity[1] = wish_xy[1] * 50.0;
        } else if swimming {
            if can_jump && *on_ground {
                // OG CheckPlayerJumpInput (0x10120580): jumping from the floor in waterlevel >= 2
                // adds half pl_jump_speed, clears ground, and skips water friction/swim accel for
                // this tick (PlayerFlyOrWaterMove calls StepPlayerSlideAndGravityDecay and returns).
                velocity[2] += self.movement.jump_speed * 0.5;
                *on_ground = false;
                jumped = true;
                if let Some(held) = jump_held.as_deref_mut() { *held = true; }
            } else {
                if jump {
                    // OG CheckPlayerJumpInput (0x10120580) when off the floor (nGround_object_num == 0x3ff):
                    // ps->aVelocity[2] += pl_waterjump_factor * dt * pl_jump_speed * waterlevel * waterlevel.
                    let wl = water_level as f32;
                    velocity[2] += OG_WATERJUMP_FACTOR * dt * self.movement.jump_speed * wl * wl;
                }
                *on_ground = false;
                // OG PlayerApplyMovementFriction (0x1011f9f0): water friction scales by waterlevel.
                let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]).sqrt();
                if speed < 1.0 {
                    *velocity = [0.0; 3];
                } else {
                    let drop = (water_level as f32) * dt * OG_WATER_FRICTION * speed;
                    let scale = (speed - drop).max(0.0) / speed;
                    velocity[0] *= scale;
                    velocity[1] *= scale;
                    velocity[2] *= scale;
                }
                // OG PlayerFlyOrWaterMove (0x101207f0) + PlayerAccelerateWishVelocity (0x1011fc40).
                let swim_speed = raw_wish.min(self.movement.max_speed) * OG_SWIM_SCALE;
                if wish_xy[0] != 0.0 || wish_xy[1] != 0.0 {
                    accelerate_horizontal(velocity, wish_xy, swim_speed, OG_WATER_ACCELERATE, dt);
                } else {
                    let sink_speed = (self.gravity * 0.075).min(swim_speed);
                    if sink_speed > 0.0 {
                        let current = -velocity[2];
                        let add_speed = sink_speed - current;
                        if add_speed > 0.0 {
                            let accel_speed = (sink_speed * dt * OG_WATER_ACCELERATE).min(add_speed);
                            velocity[2] -= accel_speed;
                        }
                    }
                }
            }
        } else {
            if can_jump && *on_ground {
                let jump_scale = if water_level == 1 { OG_WATERJUMP_FACTOR } else { 1.0 };
                velocity[2] += self.movement.jump_speed * jump_scale;
                *on_ground = false;
                jumped = true;
                if let Some(held) = jump_held.as_deref_mut() { *held = true; }
            }
            // PlayerApplyMovementFriction (0x1011f9f0) runs after PlayerTryGroundJump (0x101204d0).
            if !*on_ground && velocity.iter().map(|v| v * v).sum::<f32>() < 1. {
                *velocity = [0.; 3];
            }
            if *on_ground {
                // OG PlayerApplyMovementFriction (0x1011f9f0): skip ground friction on SURF_SLICK (0x02).
                let (_, ground_flags, _) = self.ground_surface_info(*feet);
                if !kicked && (ground_flags & SURF_SLICK) == 0 {
                    let below = [feet[0], feet[1], feet[2] - 0.25];
                    let normal = self.trace_player_box_height(*feet, below, height, actors).ok()
                        .filter(|hit| !hit.all_solid && hit.fraction < 1.0 && hit.normal[2] >= 0.7)
                        .map_or([0.0, 0.0, 1.0], |hit| hit.normal);
                    apply_ground_friction(velocity, normal, self.movement, dt);
                }
            }
            let wade_scale = if water_level == 1 { OG_WADE_SCALE } else { 1.0 };
            let (speed, acceleration) = if *on_ground && !kicked {
                let mut gs = raw_wish.min(self.movement.max_speed);
                if is_ducked {
                    gs = gs.min(self.movement.player_speed * OG_DUCK_SCALE);
                }
                (gs * wade_scale, self.movement.acceleration)
            } else {
                (raw_wish.min(self.movement.max_air_speed) * wade_scale, self.movement.air_acceleration)
            };
            if wish_xy[0] != 0.0 || wish_xy[1] != 0.0 {
                accelerate_horizontal(velocity, wish_xy, speed, acceleration, dt);
            }
        }

        if on_ladder {
            // OG `pl_maxladderspeed` (`0x101918f0`) = 250 u/s.
            let moving = wish_xy[0].abs() > 0.05 || wish_xy[1].abs() > 0.05;
            if jump || (moving && pitch_deg <= 25.0) {
                velocity[2] = 250.0;
            } else if moving && pitch_deg > 25.0 {
                velocity[2] = -250.0;
            } else {
                velocity[2] = 0.0;
            }
            *on_ground = false;
        }

        // Sweep as a single vector, allowing the candidate slide solver to
        // preserve tangential velocity rather than blocking each axis in turn.
        // Keep the sampled fallback for invalid/unavailable collision data.
        let mut swept_feet = *feet;
        let mut swept_velocity = *velocity;
        let mut trace_failed = false;
        let mut trace = |start, end| match self.trace_player_box_height(start, end, height, actors) {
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
        // PlayerTryGroundJump (0x101204d0:27) clears pml->nGround_plane = 0 on jump.
        let ground_plane = (!jumped && ground.fraction < 1.0 && !ground.all_solid).then_some(ground.normal);
        if *on_ground && !on_ladder {
            if let Some(normal) = ground_plane.filter(|n| n[2] >= 0.7) {
                // Wind can leave purely vertical motion after friction stops
                // lateral drift. Preserve overbounce within the ground probe,
                // but don't reflect a stationary fall back to its full height.
                let sliding = swept_velocity[0] != 0. || swept_velocity[1] != 0.;
                let within_probe = swept_velocity[2].abs() * dt <= 0.25;
                if (kicked || (normal[2] == 1. && (sliding || within_probe))) && !swimming {
                    if kicked { swept_velocity[2] -= self.gravity * dt; }
                    let speed = swept_velocity.iter().map(|v| v*v).sum::<f32>().sqrt();
                    let dot = (0..3).map(|i| swept_velocity[i] * normal[i]).sum::<f32>();
                    if dot < 0. {
                        for i in 0..3 { swept_velocity[i] -= dot * 1.001 * normal[i]; }
                        let len = swept_velocity.iter().map(|v| v*v).sum::<f32>().sqrt();
                        if len > 0. { swept_velocity = swept_velocity.map(|v| v / len * speed); }
                    }
                } else {
                    project_ground_velocity(&mut swept_velocity, normal);
                }
                // Collision overbounce can leave a tiny separating velocity.
                // A grounded actor must not accumulate it into recurring hops.
                // Real jumps cleared on_ground above and are not affected.
                let separating = (0..3).map(|i| swept_velocity[i] * normal[i]).sum::<f32>();
                if normal[2] < 0.99 && separating > 0.0 && separating <= 10.0 {
                    for i in 0..3 { swept_velocity[i] -= separating * normal[i]; }
                }
            }
        }
        let gravity = if on_ladder || swimming || *on_ground { 0.0 } else { self.gravity };
        // PlayerWalkMoveCandidate only slides if there is lateral motion.
        if !*on_ground || swept_velocity[0] != 0. || swept_velocity[1] != 0. {
            let restore_velocity = (kicked && !*on_ground || *landing_time > 0.)
                && !swimming
                && !on_ladder;
            step_slide_candidate_ex(
                &mut swept_feet,
                &mut swept_velocity,
                dt,
                gravity,
                ground_plane,
                restore_velocity,
                &mut trace,
            );
        }
        let probe = [swept_feet[0], swept_feet[1], swept_feet[2] - 0.25];
        let ground = trace(swept_feet, probe);
        if !trace_failed && !ground.all_solid {
            if !jump
                && !on_ladder
                && !swimming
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
                }
            }
            // Leaving a ramp must not turn a walking projection into a
            // jump. Retain the small flat-floor overbounce from impacts.
            if !jump && !kicked && *on_ground && swept_velocity[2] > 10.
                && ground_plane.is_some_and(|n| n[2] < 0.99) {
                swept_velocity[2] = 0.;
            }
            *feet = swept_feet;
            *velocity = swept_velocity;
            let separating = swept_velocity[2] > 0.0 &&
                (0..3).map(|i| swept_velocity[i] * ground.normal[i]).sum::<f32>() > 10.0;
            let landed = !on_ladder && ground.fraction < 1.0 && ground.normal[2] >= 0.7 && !separating;
            // PlayerCategorizeGroundTrace (10121e00): PMF_TIME_LAND keeps
            // slide velocity without suppressing ground friction or steering.
            if landed && !*on_ground && previous_vz < -200. { *landing_time = 0.25; }
            *on_ground = landed;
            // Landing categorizes the next command; friction runs at its start.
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
        // PrepareSweptBoxTraceBounds (0x1012af20) centers asymmetric boxes
        // before storing the trace coordinates and extents as floats.
        let center: [f32; 3] = std::array::from_fn(|i| (mins[i] + maxs[i]) * 0.5);
        let shift = |v: [f32; 3]| std::array::from_fn(|i| v[i] + center[i]);
        let local = |v: [f32; 3]| std::array::from_fn(|i| v[i] - center[i]);
        if let Ok(hit) = self.trace_world_box(shift(origin), shift(end), local(mins), local(maxs))
            && !hit.start_solid
            && hit.fraction < 1.0
        {
            // TraceWorldAndObjectSweep (0x1012a9b0) interpolates the
            // original endpoints, rounding once after the multiply-add.
            let z = (end[2] - origin[2]).mul_add(hit.fraction, origin[2]);
            return [origin[0], origin[1], z];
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
        let Some(slot) = self.entity_slots.allocate(self.entity_slots.time) else { return };
        self.pickups.push(PickupItem {
            entity_slot: Some(slot),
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

    /// Filters world pickups for Arcade vs Tactical mode matching OG `ShineEng.dll`:
    /// - `InitializeTypedItemEntityOnSpawn` (`0x100657a0`): removes `item_health*` in Tactical
    ///   mode when `tct_healthitem_in_tactical == 0`.
    /// - `SpawnMedipackItemEntityWithWaypointLink` (`0x10065d90`): removes `item_medipack` in
    ///   Arcade mode (`!tactical_mode`).
    pub fn apply_mode_pickup_rules(&mut self, rules: &WeaponRulesOverrides) {
        self.pickups.retain(|p| match p.kind {
            PickupKind::Health { .. } => !rules.tactical_mode || rules.tct_healthitem_in_tactical,
            PickupKind::Medipack => rules.tactical_mode,
            _ => true,
        });
    }

    pub fn step_pickups(
        &mut self,
        feet: [f32; 3],
        health: i32,
        armor: i32,
        dt: f32,
    ) -> Vec<PickupKind> {
        self.step_pickups_with_ammo(feet, health, armor, &[0; 9], dt)
    }

    pub fn step_pickups_with_ammo(
        &mut self,
        feet: [f32; 3],
        health: i32,
        armor: i32,
        ammo: &[i32; 9],
        dt: f32,
    ) -> Vec<PickupKind> {
        let mut collected = Vec::new();
        let (mut player_health, mut player_armor, mut player_ammo) = (health, armor, *ammo);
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
            let can_take = |health: i32, armor: i32, ammo: &[i32; 9]| match p.kind {
                PickupKind::Health { overheal, .. } => {
                    let cap = if overheal { 200 } else { 100 };
                    health < cap
                }
                PickupKind::Armor { max_armor, .. } => armor < max_armor,
                PickupKind::Ammo { weapon_idx, .. } if weapon_idx < 9 => {
                    let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                    ammo[slot] < PickupKind::max_ammo_for_weapon(weapon_idx)
                }
                PickupKind::Weapon { .. } | PickupKind::Ammo { .. } | PickupKind::Powerup(_) | PickupKind::Medipack => true,
            };
            if player_health > 0 && overlaps(feet) && can_take(player_health, player_armor, &player_ammo) {
                match p.kind {
                    PickupKind::Health { amount, overheal } => player_health = (player_health + amount).min(if overheal { 200 } else { 100 }),
                    PickupKind::Armor { amount, max_armor } => player_armor = (player_armor + amount).min(max_armor),
                    PickupKind::Ammo { weapon_idx, amount } if weapon_idx < 9 => {
                        let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                        player_ammo[slot] = (player_ammo[slot] + amount).min(PickupKind::max_ammo_for_weapon(weapon_idx));
                    }
                    _ => {}
                }
                if p.despawn_timer.is_some() {
                    p.despawn_timer = Some(0.0);
                } else {
                    p.respawn_timer = p.kind.respawn_delay();
                }
                collected.push(p.kind);
            } else if let Some(bot) = self.bots.iter_mut().find(|bot|
                bot.health > 0 && overlaps(bot.feet) && can_take(bot.health, bot.armor, &bot.ammo)) {
                bot.take_pickup(p.kind);
                let st = bot.item_states.entry(item_state_key(p.origin)).or_default();
                st.last_visited = self.rotator_time;
                st.fail_count = 0;
                if bot.active_pickup_target == Some(p.origin) {
                    bot.active_pickup_target = None;
                    bot.find_item_think_timer = 0.0;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.combat_target = None;
                    bot.combat_target_elapsed = 2.0;
                }
                if p.despawn_timer.is_some() {
                    p.despawn_timer = Some(0.0);
                } else {
                    p.respawn_timer = p.kind.respawn_delay();
                }
            }
        }
        self.pickups.retain(|p| {
            if !matches!(p.despawn_timer, Some(t) if t <= 0.0) { return true; }
            if let Some(slot) = p.entity_slot { self.entity_slots.release(slot); }
            false
        });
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

    // TouchTriggerHurtEntity (1011a630): the absolute deadline belongs to the
    // brush, shared by all occupants. AI queries must never consume a touch.
    pub(crate) fn touch_hurt(&self, feet: [f32; 3], now: f32, armor: &mut i32, tactical: bool) -> Option<i32> {
        let h = self.hurts.iter().find(|h| h.active && now >= h.next_touch.get()
            && self.player_overlaps(feet, h.bounds_min, h.bounds_max))?;
        h.next_touch.set(now + h.interval);
        let saved = if h.bypass_armor || h.damage <= 0 { 0 } else {
            apply_armor_absorption(h.damage, armor, tactical, 0)
        };
        Some(h.damage - saved)
    }

    pub(crate) fn trigger_hurt_at(&self, feet: [f32; 3]) -> Option<(i32, f32)> {
        self.hurts
            .iter()
            .find(|h| h.active && self.player_overlaps(feet, h.bounds_min, h.bounds_max))
            .map(|hurt| (hurt.damage, hurt.interval))
    }

    pub(crate) fn liquid_hazard_at(&self, feet: [f32; 3], level: u8) -> i32 {
        if level == 0 { return 0; }
        let contents = self.point_contents([feet[0], feet[1], feet[2] + 1.0]);
        let lava = if contents & CONTENTS_LAVA != 0 { 30 } else { 0 };
        let slime = if contents & CONTENTS_SLIME != 0 { 10 } else { 0 };
        (lava + slime) * i32::from(level)
    }

    pub fn check_hurt(&self, feet: [f32; 3]) -> Option<(i32, f32)> {
        self.trigger_hurt_at(feet).or_else(|| {
            let damage = self.liquid_hazard_at(feet, self.player_water_level(feet));
            (damage > 0).then_some((damage, 0.7))
        })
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

    pub(crate) fn set_mirror_actions(&self, actions: Option<&[u8; 0x114]>) {
        self.local_player_anim.borrow_mut().replay_slots = actions.and_then(|state| {
            let model = self.local_player_model.as_ref()?;
            crate::renderer::formats::sma::parse_pose_slots(state, model.actions.len()).ok()
        });
    }

    /// Drive a single EffectLab preview bot's pose, weapon, death state, and animation controller.
    #[allow(clippy::too_many_arguments)]
    pub fn update_lab_bot(
        &mut self,
        index: usize,
        feet: [f32; 3],
        yaw_deg: f32,
        velocity: [f32; 3],
        weapon: usize,
        on_ground: bool,
        crouching: bool,
        fired: bool,
        client_flash: Option<bool>,
        action_state: Option<&[u8; 0x114]>,
        health: i32,
        death_variant: usize,
        death_age: f32,
        dt: f32,
    ) {
        let Some(bot) = self.bots.get_mut(index) else { return; };
        bot.anim.replay_slots = action_state.and_then(|state| {
            let model = self.bot_models.get(index)?.as_ref()?;
            crate::renderer::formats::sma::parse_pose_slots(state, model.actions.len()).ok()
        });
        bot.feet = feet;
        bot.yaw = yaw_deg;
        bot.velocity = velocity;
        bot.active_weapon = weapon.min(8);
        bot.on_ground = on_ground;
        bot.crouching = crouching;
        bot.health = health;
        bot.death_variant = death_variant;
        bot.gibbed = false;
        if health <= 0 {
            bot.respawn_timer = (BOT_RESPAWN_DELAY - death_age.max(0.0)).max(0.0);
            bot.fire_animation_remaining = 0.0;
            bot.aiming = false;
        } else {
            bot.respawn_timer = 0.0;
            if let Some(flash) = client_flash {
                bot.fire_animation_remaining = if flash { 0.132 } else { 0.0 };
                bot.aiming = fired || flash;
            } else if fired {
                bot.fire_animation_remaining = 0.132;
                bot.aiming = true;
            } else {
                bot.fire_animation_remaining = (bot.fire_animation_remaining - dt.max(0.0)).max(0.0);
                bot.aiming = bot.fire_animation_remaining > 0.0;
            }
            if dt > 0.0 {
                bot.anim.step(
                    PlayerAnimInput {
                        velocity,
                        yaw_deg,
                        aim_pitch_deg: 0.0,
                        active_weapon: bot.active_weapon,
                        aiming: bot.aiming,
                        fired,
                        switching: false,
                        switch_progress: None,
                        on_ground,
                        jumped: !on_ground && velocity[2] > 140.0,
                        crouching,
                        water_level: 0,
                    },
                    dt,
                );
            }
        }
    }

}
