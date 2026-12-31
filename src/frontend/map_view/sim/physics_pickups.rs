//! Ray/box traces, player movement physics, pickups, triggers, CTF flags, and lab bot updates.

use super::super::types::*;
use super::super::*;

impl MapWorld {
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

    pub(in crate::frontend::map_view) fn resolve_spawn_feet(&self, raw: [f32; 3]) -> [f32; 3] {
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

    pub(in crate::frontend::map_view) fn box_contents_except_rotator(&self, feet: [f32; 3], radius: f32, height: f32, excluded: Option<usize>) -> u32 {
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
    pub(in crate::frontend::map_view) fn trace_player_box(&self, start: [f32; 3], end: [f32; 3], actors: &[[f32; 3]])
        -> Result<crate::renderer::formats::slv::BrushTrace, crate::renderer::formats::slv::SlvError>
    {
        self.trace_player_box_height(start, end, PLAYER_HEIGHT, actors)
    }

    pub(in crate::frontend::map_view) fn trace_player_box_height(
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

    /// Trace a box with custom horizontal radius and bottom Z offset (`CSVPIdealBotObject::nHullRadius`
    /// and `nHullMinZ`, `SetPlayerMovementBounds` `0x101221a0`) against world geometry, breakables,
    /// and other actors' hulls.
    pub(in crate::frontend::map_view) fn trace_player_box_hull(
        &self,
        start: [f32; 3],
        end: [f32; 3],
        radius: f32,
        min_z: f32,
        height: f32,
        actor_hulls: &[([f32; 3], f32, f32)],
    ) -> Result<crate::renderer::formats::slv::BrushTrace, crate::renderer::formats::slv::SlvError>
    {
        let min = [-radius, -radius, min_z];
        let max = [radius, radius, height];
        let mut result = self.trace_world_box(start, end, min, max)?;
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
        let moving_min = [-radius, -radius, min_z + 1.0];
        let moving_max = [radius, radius, height - 1.0];
        let move_dx = end[0] - start[0];
        let move_dy = end[1] - start[1];
        for &(other_feet, other_r, other_min_z) in actor_hulls {
            if let Some(hit) = trace_box_against_actor_hull(
                start, end, other_feet, other_r, other_min_z, moving_min, moving_max,
            ) {
                // Allow overlapping actors to separate cleanly (e.g. when EE hullRadius
                // expands from 4u in Deer to 13/14u in Monika/Bill).
                if hit.start_solid {
                    let sep = move_dx * (start[0] - other_feet[0])
                        + move_dy * (start[1] - other_feet[1]);
                    if sep > 0.0 {
                        continue;
                    }
                }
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

    pub(in crate::frontend::map_view) fn trace_box_mask(&self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3], mask: u32)
        -> Result<(crate::renderer::formats::slv::BrushTrace, bool), crate::renderer::formats::slv::SlvError>
    {
        self.trace_box_surface(start, end, min, max, mask).map(|(hit, sky, _)| (hit, sky))
    }

    pub(in crate::frontend::map_view) fn trace_box_surface(&self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3], mask: u32)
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
            if mask != super::super::projectile::PROJECTILE_MASK {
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
        super::super::slide_move_candidate(feet, velocity, dt, 0.0, None, |start, end| {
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

    #[allow(clippy::too_many_arguments)]
    pub fn step_player_full(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        sprint: bool,
        pitch_deg: f32,
        dt: f32,
        knockback_time: &mut f32,
        landing_time: &mut f32,
        crouch: bool,
        ducked: &mut bool,
    ) {
        let actors: Vec<_> = self.bots.iter().filter(|bot| bot.health > 0).map(|bot| bot.feet).collect();
        self.step_player_with_actors_full(
            feet, velocity, on_ground, wish_xy, jump, sprint, pitch_deg, dt, &actors,
            knockback_time, landing_time, None, crouch, Some(ducked), None, !jump,
        );
    }

    pub(in crate::frontend::map_view) fn step_player_with_actors(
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
    pub(in crate::frontend::map_view) fn step_player_with_actors_full(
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
        ducked: Option<&mut bool>,
        jump_held: Option<&mut bool>,
        clear_jump_held: bool,
    ) {
        let actor_hulls: Vec<([f32; 3], f32, f32)> = actors
            .iter()
            .map(|&f| (f, PLAYER_RADIUS, 0.0))
            .collect();
        self.step_player_with_actor_hulls_inner(
            feet, velocity, on_ground, wish_xy, jump, _sprint, pitch_deg, dt,
            PLAYER_RADIUS, 0.0, &actor_hulls, knockback_time, landing_time,
            wish_speed_override, crouch, ducked, jump_held, clear_jump_held,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) fn step_player_with_actor_hulls(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        sprint: bool,
        pitch_deg: f32,
        dt: f32,
        hull_radius: f32,
        hull_min_z: f32,
        actor_hulls: &[([f32; 3], f32, f32)],
        knockback_time: &mut f32,
        landing_time: &mut f32,
    ) {
        self.step_player_with_actor_hulls_inner(
            feet, velocity, on_ground, wish_xy, jump, sprint, pitch_deg, dt,
            hull_radius, hull_min_z, actor_hulls, knockback_time, landing_time,
            None, false, None, None, !jump,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn step_player_with_actor_hulls_inner(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        _sprint: bool,
        pitch_deg: f32,
        dt: f32,
        hull_radius: f32,
        hull_min_z: f32,
        actor_hulls: &[([f32; 3], f32, f32)],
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
            self.step_player_with_actor_hulls_inner(
                feet, velocity, on_ground, wish_xy, jump, _sprint, pitch_deg, 0.066,
                hull_radius, hull_min_z, actor_hulls,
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
                if self.trace_player_box_hull(*feet, *feet, hull_radius, hull_min_z, PLAYER_HEIGHT, actor_hulls).is_ok_and(|h| !h.all_solid) {
                    *d = false;
                }
            }
            *d
        } else {
            false
        };
        let height = if is_ducked { PLAYER_CROUCH_HEIGHT } else { PLAYER_HEIGHT };
        let eye_height = if is_ducked { PLAYER_CROUCH_EYE_HEIGHT } else { PLAYER_EYE_HEIGHT };

        // Negative `nHullMinZ` (EE Skheta/BackSkheta vertical bounce) extends the
        // hull below `feet[2]`, lifting the actor off the floor up to `floor_z - min_z`.
        if hull_min_z < 0.0
            && self.trace_player_box_hull(*feet, *feet, hull_radius, hull_min_z, height, &[]).is_ok_and(|h| h.all_solid)
        {
            let lift_top = [feet[0], feet[1], feet[2] + (-hull_min_z).ceil() + 2.0];
            if let Ok(hit) = self.trace_player_box_hull(lift_top, *feet, hull_radius, hull_min_z, height, &[])
                && !hit.all_solid
                && !hit.start_solid
            {
                feet[2] = lift_top[2] + (feet[2] - lift_top[2]) * hit.fraction;
            }
        }

        // ExecutePlayerMoveStep (0x101225d0:148-151): unstuck check runs before ground probe & accel.
        if self.trace_player_box_hull(*feet, *feet, hull_radius, hull_min_z, height, actor_hulls).is_ok_and(|h| h.all_solid) {
            'unstuck: for dist in [1.0f32, 2.0, 4.0] {
                for (dx, dy, dz) in [
                    (0.0, 0.0, dist),
                    (dist, 0.0, 0.0), (-dist, 0.0, 0.0), (0.0, dist, 0.0), (0.0, -dist, 0.0),
                    (dist, dist, 0.0), (-dist, dist, 0.0), (dist, -dist, 0.0), (-dist, -dist, 0.0),
                ] {
                    let cand = [feet[0] + dx, feet[1] + dy, feet[2] + dz];
                    if self.trace_player_box_hull(cand, cand, hull_radius, hull_min_z, height, actor_hulls).is_ok_and(|h| !h.all_solid) {
                        *feet = cand;
                        break 'unstuck;
                    }
                }
            }
        }

        let on_ladder = (self.box_contents(*feet, hull_radius + 4.0, height) & CONTENTS_LADDER) != 0;
        let water_level = if on_ladder { 0 } else { self.player_water_level_with_eye(*feet, eye_height) };
        let swimming = water_level >= 2;
        // PlayerCategorizeGroundTrace runs before friction as well as after
        // movement. A blast can invalidate the preceding frame's contact.
        if !on_ladder && !swimming {
            let below = [feet[0], feet[1], feet[2] - 0.25];
            if let Ok(hit) = self.trace_player_box_hull(*feet, below, hull_radius, hull_min_z, height, actor_hulls) {
                let separating = velocity[2] > 0. &&
                    (0..3).map(|i| velocity[i] * hit.normal[i]).sum::<f32>() > 10.;
                *on_ground = !hit.all_solid && hit.fraction < 1. && hit.normal[2] >= 0.7 && !separating;
            }
        }
        let water_friction = self.movement.water_friction;
        let water_accelerate = self.movement.water_accelerate;
        let swim_scale = self.movement.swim_scale;
        let wade_scale = self.movement.wade_scale;
        let waterjump_factor = self.movement.waterjump_factor;
        let duck_scale = self.movement.duck_scale;
        let max_ladder_speed = self.movement.max_ladder_speed;
        let max_ladder_h_speed = self.movement.max_ladder_h_speed;
        let ladder_h_deccel = self.movement.ladder_h_deccel;
        let step_height = if self.movement.no_step { 0.0 } else { 18.0 };
        let max_velocity = self.movement.max_velocity;
        let clamp_vel = |v: &mut [f32; 3]| {
            if max_velocity > 0.0 {
                for comp in v.iter_mut() {
                    *comp = comp.clamp(-max_velocity, max_velocity);
                }
            }
        };
        let raw_wish = wish_speed_override.unwrap_or(self.movement.player_speed);
        let can_jump = match jump_held.as_deref() {
            Some(true) => false,
            _ => jump,
        };
        let mut jumped = false;
        if on_ladder {
            if wish_xy[0].abs() > 1e-4 || wish_xy[1].abs() > 1e-4 {
                velocity[0] = wish_xy[0] * max_ladder_h_speed;
                velocity[1] = wish_xy[1] * max_ladder_h_speed;
            } else {
                let hspd = velocity[0].hypot(velocity[1]);
                let next_spd = (hspd - ladder_h_deccel * dt).max(0.0);
                let scale = if hspd > 1e-4 { next_spd / hspd } else { 0.0 };
                velocity[0] *= scale;
                velocity[1] *= scale;
            }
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
                    velocity[2] += waterjump_factor * dt * self.movement.jump_speed * wl * wl;
                }
                *on_ground = false;
                // OG PlayerApplyMovementFriction (0x1011f9f0): water friction scales by waterlevel.
                let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]).sqrt();
                if speed < 1.0 {
                    *velocity = [0.0; 3];
                } else {
                    let drop = (water_level as f32) * dt * water_friction * speed;
                    let scale = (speed - drop).max(0.0) / speed;
                    velocity[0] *= scale;
                    velocity[1] *= scale;
                    velocity[2] *= scale;
                }
                // OG PlayerFlyOrWaterMove (0x101207f0) + PlayerAccelerateWishVelocity (0x1011fc40).
                let swim_speed = raw_wish.min(self.movement.max_speed) * swim_scale;
                if wish_xy[0] != 0.0 || wish_xy[1] != 0.0 {
                    accelerate_horizontal(velocity, wish_xy, swim_speed, water_accelerate, dt);
                }
                if crouch && !jump {
                    let current = -velocity[2];
                    let add_speed = swim_speed - current;
                    if add_speed > 0.0 {
                        let accel_speed = (swim_speed * dt * water_accelerate).min(add_speed);
                        velocity[2] -= accel_speed;
                    }
                } else if wish_xy[0] == 0.0 && wish_xy[1] == 0.0 {
                    let sink_speed = (self.gravity * 0.075).min(swim_speed);
                    if sink_speed > 0.0 {
                        let current = -velocity[2];
                        let add_speed = sink_speed - current;
                        if add_speed > 0.0 {
                            let accel_speed = (sink_speed * dt * water_accelerate).min(add_speed);
                            velocity[2] -= accel_speed;
                        }
                    }
                }
            }
        } else {
            if can_jump && *on_ground {
                let jump_scale = if water_level == 1 { waterjump_factor } else { 1.0 };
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
                    let normal = self.trace_player_box_hull(*feet, below, hull_radius, hull_min_z, height, actor_hulls).ok()
                        .filter(|hit| !hit.all_solid && hit.fraction < 1.0 && hit.normal[2] >= 0.7)
                        .map_or([0.0, 0.0, 1.0], |hit| hit.normal);
                    apply_ground_friction(velocity, normal, self.movement, dt);
                }
            }
            let cur_wade_scale = if water_level == 1 { wade_scale } else { 1.0 };
            let (speed, acceleration) = if *on_ground && !kicked {
                let mut gs = raw_wish.min(self.movement.max_speed);
                if is_ducked {
                    gs = gs.min(self.movement.player_speed * duck_scale);
                }
                (gs * cur_wade_scale, self.movement.acceleration)
            } else {
                (raw_wish.min(self.movement.max_air_speed) * cur_wade_scale, self.movement.air_acceleration)
            };
            if wish_xy[0] != 0.0 || wish_xy[1] != 0.0 {
                accelerate_horizontal(velocity, wish_xy, speed, acceleration, dt);
            }
        }

        if on_ladder {
            let moving = wish_xy[0].abs() > 0.05 || wish_xy[1].abs() > 0.05;
            if jump || (moving && pitch_deg <= 25.0 && !crouch) {
                velocity[2] = max_ladder_speed;
            } else if crouch || (moving && pitch_deg > 25.0) {
                velocity[2] = -max_ladder_speed;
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
        let mut trace = |start, end| match self.trace_player_box_hull(start, end, hull_radius, hull_min_z, height, actor_hulls) {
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
            step_slide_candidate_with_height(
                &mut swept_feet,
                &mut swept_velocity,
                dt,
                gravity,
                ground_plane,
                restore_velocity,
                step_height,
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
            clamp_vel(velocity);
            return;
        }

        let solid = |pos| {
            let world_solid = if hull_min_z == 0.0 {
                self.box_solid(pos, hull_radius, height)
            } else {
                self.trace_world_box(
                    pos, pos, [-hull_radius, -hull_radius, hull_min_z], [hull_radius, hull_radius, height],
                ).is_ok_and(|h| h.start_solid)
            };
            world_solid
                || actor_hulls.iter().any(|&(actor, ar, aminz)| {
                    trace_box_against_actor_hull(
                        pos, pos, actor, ar, aminz,
                        [-hull_radius, -hull_radius, hull_min_z + 1.0],
                        [hull_radius, hull_radius, height - 1.0],
                    ).is_some_and(|hit| hit.all_solid)
                })
        };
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
                    if step_height > 0.0 && let Some(stepped) = try_sampled_step(*feet, axis, delta / steps as f32, step_height,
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
        clamp_vel(velocity);
    }

    fn drop_pickup_sweep_distance(
        &self,
        origin: [f32; 3],
        mins: [f32; 3],
        maxs: [f32; 3],
        dist: f32,
    ) -> ([f32; 3], bool) {
        let end = [origin[0], origin[1], origin[2] - dist];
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
            return ([origin[0], origin[1], z], true);
        }
        (origin, false)
    }

    /// Matches OG `CEntity::ItemDropToWorld` (`0x100646a0`): sweeps the item bounds
    /// 2000 units downward against world brushes, curved patches, lifts (doors/plats),
    /// and rotating brushes. Only moves if not start-solid and the trace hits.
    pub(in crate::frontend::map_view) fn drop_pickup_to_world_and_objects(
        &self,
        origin: [f32; 3],
        mins: [f32; 3],
        maxs: [f32; 3],
    ) -> [f32; 3] {
        self.drop_pickup_sweep_distance(origin, mins, maxs, 2000.0).0
    }

    /// Matches OG unregistered item spawn (`FinishSpawnItemEntity` `0x10118ff0` ->
    /// `DropItemToFloorAndLink` `0x10118e50` -> first `MOVETYPE_TOSS` tick in
    /// `EntityMoveWithGravityAndCollision` `0x1004b720`). Sweeps `-128.0` units down
    /// using unpadded model bounds, then runs one gravity settle sweep
    /// (`dz = -0.5 * gravity * 0.05^2`) where `WorldClipBoxTraceToBrush` clamps
    /// negative entry fractions (`d1 < 0.0125`) to `0.00093`.
    pub(in crate::frontend::map_view) fn drop_unregistered_item_to_floor(
        &self,
        origin: [f32; 3],
        mins: [f32; 3],
        maxs: [f32; 3],
    ) -> [f32; 3] {
        let (dropped, hit) = self.drop_pickup_sweep_distance(origin, mins, maxs, 128.0);
        if !hit {
            return dropped;
        }
        let settle_dz = 0.5 * self.gravity * 0.05 * 0.05;
        self.drop_pickup_sweep_distance(dropped, mins, maxs, settle_dz).0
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
        let mut players = [(crate::engine::sim::PlayerId::INVALID, feet, health, armor, *ammo)];
        self.step_pickups_multi(&mut players, dt)
            .into_iter()
            .map(|(_, kind)| kind)
            .collect()
    }

    /// Multi-player pickup step: ticks pickup timers once and awards each available pickup
    /// to at most one eligible overlapping player (in deterministic slice order) or bot.
    pub fn step_pickups_multi(
        &mut self,
        players: &mut [(crate::engine::sim::PlayerId, [f32; 3], i32, i32, [i32; 9])],
        dt: f32,
    ) -> Vec<(crate::engine::sim::PlayerId, PickupKind)> {
        let mut collected = Vec::new();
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
            if !self.allow_powerups && matches!(p.kind, PickupKind::Powerup(_)) {
                continue;
            }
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
                PickupKind::Health { overheal, .. } => health < if overheal { 200 } else { 100 },
                PickupKind::Armor { max_armor, .. } => armor < max_armor,
                PickupKind::Ammo { weapon_idx, .. } if weapon_idx < 9 => {
                    let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                    ammo[slot] < PickupKind::max_ammo_for_weapon(weapon_idx)
                }
                PickupKind::Weapon { .. }
                | PickupKind::Ammo { .. }
                | PickupKind::Powerup(_)
                | PickupKind::Medipack => true,
            };
            if let Some((pid, _, ph, pa, pammo)) = players
                .iter_mut()
                .find(|(_, feet, health, armor, ammo)| *health > 0 && overlaps(*feet) && can_take(*health, *armor, ammo))
            {
                match p.kind {
                    PickupKind::Health { amount, overheal } => {
                        *ph = (*ph + amount).min(if overheal { 200 } else { 100 });
                    }
                    PickupKind::Armor { amount, max_armor } => {
                        *pa = (*pa + amount).min(max_armor);
                    }
                    PickupKind::Ammo { weapon_idx, amount } if weapon_idx < 9 => {
                        let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                        pammo[slot] = (pammo[slot] + amount).min(PickupKind::max_ammo_for_weapon(weapon_idx));
                    }
                    _ => {}
                }
                if p.despawn_timer.is_some() {
                    p.despawn_timer = Some(0.0);
                } else if !self.weapons_stay || !matches!(p.kind, PickupKind::Weapon { .. }) {
                    p.respawn_timer = p.kind.respawn_delay_with(&self.item_respawn, self.team_game_pickups);
                }
                collected.push((*pid, p.kind));
            } else if let Some(bot) = self.bots.iter_mut().find(|bot| {
                bot.health > 0 && overlaps(bot.feet) && can_take(bot.health, bot.armor, &bot.ammo)
            }) {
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
                } else if !self.weapons_stay || !matches!(p.kind, PickupKind::Weapon { .. }) {
                    p.respawn_timer = p.kind.respawn_delay_with(&self.item_respawn, self.team_game_pickups);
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

}

#[cfg(feature = "frontend")]
impl LoadedMap {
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
        let Some(bot) = self.world.bots.get_mut(index) else { return; };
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

#[cfg(test)]
mod pickup_drop_tests {
    use super::*;
    use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};

    #[test]
    fn unregistered_item_drop_applies_one_tick_gravity_settle() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.is_dir() {
            return;
        }
        let mut map = load_headless_map("Enter", &data.join("Maps"), Some(&data)).unwrap();
        map.collision = CollisionData {
            planes: vec![Plane { normal: [0., 0., 1.], distance: 0., source_type: 2, sign_bits: 0 }],
            brush_sides: vec![BrushSide { plane: 0, texture_info: -1, surface_flags: 0 }],
            brushes: vec![[0, 1, 1]],
            leaf_brushes: vec![0],
            leaves: vec![Leaf {
                cluster: 0,
                area: 0,
                bounds_min: [-2000; 3],
                bounds_max: [2000; 3],
                first_leaf_face: 0,
                leaf_face_count: 0,
                source_28: 0,
                source_2a: 1,
                source_2c: 0,
            }],
            nodes: vec![],
        };
        map.first_node = !0;
        map.patch_collision.clear();
        map.lifts.clear();
        map.rotators.clear();
        let origin = [-176.0, 2740.0, 48.0];
        let mins = [-10.0, -10.0, -12.077116];
        let maxs = [10.0, 10.0, 4.623761];
        let (sweep_only, hit) = map.drop_pickup_sweep_distance(origin, mins, maxs, 128.0);
        assert!(hit);
        let settled = map.drop_unregistered_item_to_floor(origin, mins, maxs);
        assert_eq!(settled[0], origin[0]);
        assert_eq!(settled[1], origin[1]);
        assert!(settled[2] < sweep_only[2], "expected gravity settle: {settled:?} vs {sweep_only:?}");
        assert!((sweep_only[2] - settled[2] - 0.00093).abs() < 2e-5, "{sweep_only:?} -> {settled:?}");
        assert!((settled[2] - 12.088685).abs() < 2e-3, "unexpected settled Z: {}", settled[2]);
    }
}
