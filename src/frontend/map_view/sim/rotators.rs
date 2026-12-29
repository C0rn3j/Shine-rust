//! Texture filter settings, world detail, spawn selection, telefrag, and brush rotators.

use std::os::raw::c_int;
use super::super::gl::*;
use super::super::types::*;
use super::super::*;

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

    pub(in crate::frontend::map_view) fn choose_spawn(&self, team_game: bool, team: Option<&[u8]>, occupied: &[[f32; 3]]) -> ([f32; 3], f32) {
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

    /// Deterministic respawn selection backed by gameplay [`crate::engine::sim::SimRng`]
    /// instead of render-clock `rotator_time`, accounting for all living players and bots.
    pub fn select_player_respawn_with_rng(
        &self,
        team_game: bool,
        team: Option<crate::engine::ctf::Team>,
        occupied_players: &[[f32; 3]],
        rng: &mut crate::engine::sim::SimRng,
    ) -> ([f32; 3], f32) {
        let team_index = if team_game {
            match team {
                Some(crate::engine::ctf::Team::Blue) => Some(0),
                Some(crate::engine::ctf::Team::Red) => Some(1),
                None => None,
            }
        } else {
            None
        };
        let points = match team_index {
            Some(i) if !self.team_spawns[i].is_empty() => &self.team_spawns[i],
            _ => &self.bot_spawns,
        };
        if points.is_empty() {
            return (self.spawn_pos, self.spawn_yaw);
        }
        let occupied: Vec<[f32; 3]> = occupied_players
            .iter()
            .copied()
            .chain(self.bots.iter().filter(|b| b.health > 0).map(|b| b.feet))
            .collect();
        let clear: Vec<usize> = points
            .iter()
            .enumerate()
            .filter(|(_, (p, _))| {
                occupied.iter().all(|other| {
                    (0..3).map(|axis| (p[axis] - other[axis]).powi(2)).sum::<f32>() > 32.0 * 32.0
                })
            })
            .map(|(i, _)| i)
            .collect();
        let idx = if !clear.is_empty() {
            clear[rng.next_index(clear.len())]
        } else {
            rng.next_index(points.len())
        };
        points[idx]
    }

    /// Multi-player rotator/trigger/corpse pass: checks all living human actors plus bots in
    /// triggers, advances rotators/corpses once, and returns per-actor crush damage.
    pub fn step_rotators_multi(&mut self, actors: &mut [([f32; 3], bool)], dt: f32) -> Vec<i32> {
        let mut damages = vec![0i32; actors.len()];
        if !dt.is_finite() || dt <= 0.0 {
            return damages;
        }
        // Trigger pass across all living humans + bots.
        let living_feet: Vec<[f32; 3]> = actors
            .iter()
            .filter(|(_, alive)| *alive)
            .map(|(f, _)| *f)
            .collect();
        let actor_in_box = |p: [f32; 3], bmin: [f32; 3], bmax: [f32; 3]| {
            (0..2).all(|i| p[i] + PLAYER_RADIUS >= bmin[i] && p[i] - PLAYER_RADIUS <= bmax[i])
                && p[2] + PLAYER_HEIGHT >= bmin[2]
                && p[2] <= bmax[2]
        };
        let any_actor_in_box = |bmin: [f32; 3], bmax: [f32; 3]| {
            living_feet.iter().any(|&f| actor_in_box(f, bmin, bmax))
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

        // Motion pass: run once for the first living human (or sentinel when 0 humans exist).
        if let Some(first_idx) = actors.iter().position(|(_, alive)| *alive) {
            let mut f0 = actors[first_idx].0;
            damages[first_idx] = self.step_rotators_og_motion(&mut f0, dt);
            actors[first_idx].0 = f0;
            // Push/check remaining living humans against active rotators without re-advancing clocks.
            let time = self.rotator_time;
            for (idx, (feet, alive)) in actors.iter_mut().enumerate() {
                if !*alive || idx == first_idx {
                    continue;
                }
                for rot_index in 0..self.rotators.len() {
                    let (prev_angle, curr_angle, damage) = {
                        let rot = &self.rotators[rot_index];
                        if !rot.active {
                            continue;
                        }
                        let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2] + 1.0];
                        let max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT - 1.0];
                        if rotator_box_contents(&self.collision, rot, min, max, time) & CONTENTS_SOLID_MASK == 0 {
                            continue;
                        }
                        let previous = (rot.simulation_time.unwrap_or(time) - dt).max(rot.changed_at);
                        let (prev_a, curr_a) = if rot.door_target_angle.is_some() {
                            (rot.door_angle - rot.speed * dt, rot.door_angle)
                        } else {
                            (rot.angle_at(previous), rot.angle(time))
                        };
                        (prev_a, curr_a, rot.damage)
                    };
                    let delta_angle = curr_angle - prev_angle;
                    let mut pushed = false;
                    if delta_angle.abs() > 1e-4 {
                        let rotated = self.rotators[rot_index].rotate_point_by_delta(*feet, delta_angle);
                        if self.box_contents_except_rotator(rotated, PLAYER_RADIUS, PLAYER_HEIGHT, Some(rot_index))
                            & CONTENTS_SOLID_MASK == 0
                            && !self.box_solid(rotated, PLAYER_RADIUS, PLAYER_HEIGHT)
                        {
                            *feet = rotated;
                            pushed = true;
                        }
                    }
                    if !pushed && damage > 0 && self.box_solid(*feet, PLAYER_RADIUS, PLAYER_HEIGHT) {
                        damages[idx] = damages[idx].max(damage);
                    }
                }
            }
        } else {
            let mut sentinel = [1e9f32; 3];
            let _ = self.step_rotators_og_motion(&mut sentinel, dt);
        }
        damages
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

    /// Recorded players use the same standing bounds and world occlusion as live targets.
    pub(crate) fn demo_target_under_crosshair(&self, start: [f32; 3], dir: [f32; 3]) -> bool {
        let nearest = self.demo_entities.iter()
            .filter(|ent| ent.animation.is_some() && ent.death.is_none())
            .filter_map(|ent| player_ray_distance(start, dir, ent.origin, 2048.0))
            .min_by(f32::total_cmp);
        nearest.is_some_and(|distance| self.trace_ray(start, dir, distance).is_none())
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
    pub(super) fn set_brush_server_time(&mut self, server_time: f32) {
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
