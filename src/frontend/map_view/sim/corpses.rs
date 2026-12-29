//! Headless `bodyque` corpse ring-buffer spawning, physics, ray/splash damage, and telefrags.

use super::super::types::*;
use super::super::world::MapWorld;
use super::super::PlayerCorpse;

impl MapWorld {
    /// `InitializeBodyQuePool` (`0x10117010`) and `CopyPlayerToBodyQue` (`0x101175c0`).
    /// `corpse->flDmg` is set to `now + g_cvar_bodyque_time.numeric_value` (`10.0f` default).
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
        let variant = (self.player_corpse_cursor % 6) as u8;
        self.spawn_player_corpse_with_health_and_variant(
            feet, cam_yaw, time_sec, initial_age, variant, raw_health, is_robot,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_player_corpse_with_health_and_variant(
        &mut self,
        feet: [f32; 3],
        cam_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        death_variant: u8,
        raw_health: i32,
        is_robot: bool,
    ) {
        self.push_bodyque_corpse(
            feet, [0.0; 3], false, cam_yaw + 90.0, time_sec, initial_age,
            death_variant % 6, raw_health, is_robot, None, [0; 8], None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_player_corpse_with_state(
        &mut self,
        feet: [f32; 3],
        velocity: [f32; 3],
        on_ground: bool,
        cam_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        death_variant: u8,
        raw_health: i32,
        is_robot: bool,
        body_group_levels: [u8; 8],
        weapon: usize,
    ) {
        self.push_bodyque_corpse(
            feet, velocity, on_ground, cam_yaw + 90.0, time_sec, initial_age,
            death_variant % 6, raw_health, is_robot, None, body_group_levels, Some(weapon),
        );
    }

    /// Insert a dead player or bot entity into the 4-slot `bodyque` ring buffer
    /// (`CopyPlayerToBodyQue` `0x101175c0`, `g_cvar_bodyque_time` default `10.0s`).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) fn push_bodyque_corpse(
        &mut self,
        feet: [f32; 3],
        velocity: [f32; 3],
        on_ground: bool,
        entity_yaw: f32,
        time_sec: f32,
        initial_age: f32,
        death_variant: u8,
        raw_health: i32,
        is_robot: bool,
        bot_model_index: Option<usize>,
        body_group_levels: [u8; 8],
        weapon: Option<usize>,
    ) {
        const PLAYER_BODYQUE_SIZE: usize = 4;
        const PLAYER_CORPSE_LIFETIME_SEC: f32 = 10.0;
        let slot = self.player_corpse_cursor % PLAYER_BODYQUE_SIZE;
        let corpse = PlayerCorpse {
            weapon,
            // Local deaths already start the pool in the death camera.
            flow_pending: bot_model_index.is_some(),
            feet,
            velocity,
            on_ground,
            yaw: entity_yaw,
            death_time: time_sec - initial_age,
            despawn_time: time_sec + PLAYER_CORPSE_LIFETIME_SEC,
            death_variant,
            health: (raw_health + 60).max(1),
            is_robot,
            gibbed_now: false,
            bot_model_index,
            body_group_levels,
        };
        if slot < self.player_corpses.len() {
            self.player_corpses[slot] = corpse;
        } else {
            self.player_corpses.push(corpse);
        }
        self.player_corpse_cursor = self.player_corpse_cursor.wrapping_add(1);
    }

    /// Step `bodyque` corpse toss physics matching OG `EntityMoveWithGravityAndCollision`
    /// (`0x1004b720`, `bMovement_type == 6`), `ApplyEntityVerticalGravityStep` (`0x1004ad00`),
    /// and `CorpseTouch` (`0x10117160` `SURF_SKY` removal).
    pub(in crate::frontend::map_view) fn step_player_corpses(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || self.player_corpses.is_empty() {
            return;
        }
        let gravity = self.gravity;
        let mut remove_indices = Vec::new();
        for i in 0..self.player_corpses.len() {
            let (start, v0, on_ground) = {
                let c = &self.player_corpses[i];
                (c.feet, c.velocity, c.on_ground)
            };
            if on_ground {
                continue;
            }
            let mut v1 = v0;
            v1[2] -= gravity * dt;
            let delta = [
                dt * (v0[0] + v1[0]) * 0.5,
                dt * (v0[1] + v1[1]) * 0.5,
                dt * (v0[2] + v1[2]) * 0.5,
            ];
            let mut end = [start[0] + delta[0], start[1] + delta[1], start[2] + delta[2]];
            let Ok(mut hit) = self.trace_player_box(start, end, &[]) else {
                continue;
            };
            if hit.fraction == 0.0 {
                let retry_end = [start[0] + dt * v0[0], start[1] + dt * v0[1], start[2] + dt * v0[2]];
                if let Ok(retry_hit) = self.trace_player_box(start, retry_end, &[]) {
                    if retry_hit.fraction == 1.0 {
                        let c = &mut self.player_corpses[i];
                        c.feet = retry_end;
                        c.velocity = v1;
                        continue;
                    }
                    hit = retry_hit;
                    end = retry_end;
                }
            }
            let new_feet = [
                start[0] + (end[0] - start[0]) * hit.fraction,
                start[1] + (end[1] - start[1]) * hit.fraction,
                start[2] + (end[2] - start[2]) * hit.fraction,
            ];
            if hit.fraction < 1.0 {
                // CorpseTouch (0x10117160): SURF_SKY immediately frees the corpse.
                if self.trace_world_sky_hit(start, end) {
                    remove_indices.push(i);
                    continue;
                }
                // ClipVelocityVector (0x1011f980) with overbounce = 1.0 for bMovement_type == 6:
                let n = hit.normal;
                let backoff = v1[0] * n[0] + v1[1] * n[1] + v1[2] * n[2];
                let mut clipped = if backoff < 0.0 {
                    [
                        v1[0] - n[0] * backoff,
                        v1[1] - n[1] * backoff,
                        v1[2] - n[2] * backoff,
                    ]
                } else {
                    v1
                };
                for axis in &mut clipped {
                    if axis.abs() < 0.1 {
                        *axis = 0.0;
                    }
                }
                let mut landed = false;
                if n[2] > 0.7 {
                    let vn = clipped[0] * n[0] + clipped[1] * n[1] + clipped[2] * n[2];
                    if n[2] == 1.0 || vn / n[2] < 60.0 {
                        landed = true;
                        clipped = [0.0; 3];
                    }
                }
                let c = &mut self.player_corpses[i];
                c.feet = new_feet;
                c.velocity = clipped;
                c.on_ground = landed;
            } else {
                let c = &mut self.player_corpses[i];
                c.feet = new_feet;
                c.velocity = v1;
            }
        }
        for i in remove_indices.into_iter().rev() {
            self.player_corpses.remove(i);
        }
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
        self.damage_player_corpses_ray_ex(start, dir, max, damage)
            .map(|(hit, is_robot, _)| (hit, is_robot))
    }

    pub(super) fn apply_corpse_ray_damage(
        &mut self,
        index: usize,
        hit_pos: [f32; 3],
        dir: [f32; 3],
        damage: i32,
    ) -> (bool, bool) {
        let is_robot = self.player_corpses[index].is_robot;
        self.player_corpses[index].health -= damage;
        let gibbed = if self.player_corpses[index].health <= 0 {
            self.player_corpses[index].health = 0;
            self.player_corpses[index].gibbed_now = true;
            self.pending_blood_splatters.push((hit_pos, dir, is_robot));
            true
        } else {
            false
        };
        (is_robot, gibbed)
    }

    /// Hitscan damage against `bodyque` corpses returning `(hit_pos, is_robot, gibbed_now)`.
    pub(super) fn damage_player_corpses_ray_ex(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool, bool)> {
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
        let (is_robot, gibbed) = self.apply_corpse_ray_damage(index, hit_pos, dir, damage);
        Some((hit_pos, is_robot, gibbed))
    }

    /// Splash damage against `bodyque` corpses (`CopyPlayerToBodyQue` / `BodyQueDie`).
    pub fn damage_player_corpses_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return;
        }
        let rad_sq = radius * radius;
        let inv_rad_sq = 1.0 / rad_sq;
        let mut hits = Vec::new();
        for (idx, corpse) in self.player_corpses.iter().enumerate() {
            if corpse.health <= 0 {
                continue;
            }
            let mins = [corpse.feet[0] - 16.0, corpse.feet[1] - 16.0, corpse.feet[2]];
            let maxs = [corpse.feet[0] + 16.0, corpse.feet[1] + 16.0, corpse.feet[2] + PLAYER_HEIGHT];
            let (center, dist_sq) = super::aabb_closest_point_dist_sq(origin, mins, maxs);
            if !dist_sq.is_finite() || dist_sq >= rad_sq {
                continue;
            }
            let amount = ((rad_sq - dist_sq) * inv_rad_sq * damage as f32) as i32;
            if amount <= 0 {
                continue;
            }
            if !self.check_damage_trace_to_actor(origin, mins, maxs) {
                continue;
            }
            hits.push((idx, center, amount));
        }
        for (idx, center, amount) in hits {
            let corpse = &mut self.player_corpses[idx];
            corpse.health -= amount;
            if corpse.health <= 0 {
                corpse.health = 0;
                corpse.gibbed_now = true;
                let delta: [f32; 3] = std::array::from_fn(|i| center[i] - origin[i]);
                let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                let dir = if distance > 1e-4 { delta.map(|v| v / distance) } else { [0.0, 0.0, 1.0] };
                self.pending_blood_splatters.push((center, dir, corpse.is_robot));
            }
        }
    }

    /// Telefrag overlapping `bodyque` corpses (`KillEntitiesInTeleporterBox` `0x10119ca0`, 1000 dmg).
    pub fn telefrag_player_corpses_at(&mut self, feet: [f32; 3]) {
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
                self.pending_blood_splatters.push((
                    [corpse.feet[0], corpse.feet[1], corpse.feet[2] + PLAYER_HEIGHT * 0.5],
                    [0.0, 0.0, -1.0],
                    corpse.is_robot,
                ));
            }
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
}
