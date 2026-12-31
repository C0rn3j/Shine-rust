//! Entity parsing, movement settings, slide/step physics, lifts, rotators, and triggers.

use super::types::*;

pub(super) struct ParsedEntity<'a> {
    pub(super) pairs: Vec<(&'a str, &'a str)>,
}

impl<'a> ParsedEntity<'a> {
    pub(super) fn get(&self, key: &str) -> Option<&'a str> {
        self.pairs
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| *v)
    }
}

pub(super) fn parse_vec3(val: &str) -> Option<[f32; 3]> {
    let mut nums = val.split_whitespace().filter_map(|s| s.parse::<f32>().ok());
    let x = nums.next()?;
    let y = nums.next()?;
    let z = nums.next()?;
    if x.is_finite() && y.is_finite() && z.is_finite() {
        Some([x, y, z])
    } else {
        None
    }
}

pub(super) fn parse_entities(text: &str) -> Vec<ParsedEntity<'_>> {
    let mut out = Vec::new();
    for block in text.split('{').skip(1) {
        let body = block.split('}').next().unwrap_or("");
        let mut tokens = Vec::new();
        let mut rest = body;
        while let Some(start) = rest.find('"') {
            let after_start = &rest[start + 1..];
            let Some(end) = after_start.find('"') else { break };
            tokens.push(&after_start[..end]);
            rest = &after_start[end + 1..];
        }
        let mut pairs = Vec::with_capacity(tokens.len() / 2);
        for pair in tokens.chunks_exact(2) {
            pairs.push((pair[0], pair[1]));
        }
        if !pairs.is_empty() {
            out.push(ParsedEntity { pairs });
        }
    }
    out
}

pub(super) fn worldspawn_gravity(entities: &[ParsedEntity<'_>]) -> f32 {
    entities.iter()
        .find(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("worldspawn")))
        .map_or(800.0, |e| ent_f32(e, "sv_gravity", 800.0, |v| v.is_finite()))
}

/// Lowercase OG movement/physics cvar names backed by [`MovementSettings`].
pub const MOVEMENT_CVAR_NAMES: &[&str] = &[
    "pl_accelerate",
    "pl_airaccelerate",
    "pl_duckscale",
    "pl_flightfriction",
    "pl_flyaccelerate",
    "pl_friction",
    "pl_jump_speed",
    "pl_ladder_h_deccel",
    "pl_maxairspeed",
    "pl_maxladder_h_speed",
    "pl_maxladderspeed",
    "pl_smooth_move",
    "pl_stopspeed",
    "pl_swimscale",
    "pl_wadescale",
    "pl_wateraccelerate",
    "pl_waterfriction",
    "pl_waterjump_factor",
    "sv_floor_stopvelocity",
    "sv_laddercontrol",
    "sv_maxvelocity",
    "sv_nophysics",
    "sv_nostep",
    "sv_speed",
];

#[derive(Clone, Copy, Debug)]
pub struct MovementSettings {
    pub player_speed: f32,
    pub max_speed: f32,
    pub max_air_speed: f32,
    pub acceleration: f32,
    pub air_acceleration: f32,
    pub friction: f32,
    pub stop_speed: f32,
    pub jump_speed: f32,
    pub water_friction: f32,
    pub flight_friction: f32,
    pub duck_scale: f32,
    pub swim_scale: f32,
    pub wade_scale: f32,
    pub water_accelerate: f32,
    pub fly_accelerate: f32,
    pub waterjump_factor: f32,
    pub max_ladder_speed: f32,
    pub max_ladder_h_speed: f32,
    pub ladder_h_deccel: f32,
    pub smooth_move: bool,
    pub floor_stop_velocity: f32,
    pub ladder_control: f32,
    pub max_velocity: f32,
    pub no_physics: bool,
    pub no_step: bool,
}

impl Default for MovementSettings {
    fn default() -> Self {
        Self {
            player_speed: 320.0,
            max_speed: 320.0,
            max_air_speed: 320.0,
            acceleration: 10.0,
            air_acceleration: 2.0,
            friction: 6.0,
            stop_speed: 100.0,
            jump_speed: 300.0,
            water_friction: 1.0,
            flight_friction: 3.0,
            duck_scale: 0.25,
            swim_scale: 0.5,
            wade_scale: 0.7,
            water_accelerate: 4.0,
            fly_accelerate: 8.0,
            waterjump_factor: 0.1,
            max_ladder_speed: 250.0,
            max_ladder_h_speed: 50.0,
            ladder_h_deccel: 150.0,
            smooth_move: true,
            floor_stop_velocity: 100.0,
            ladder_control: 0.33,
            max_velocity: 2000.0,
            no_physics: false,
            no_step: false,
        }
    }
}

impl MovementSettings {
    pub(super) fn from_worldspawn(entities: &[ParsedEntity<'_>]) -> Self {
        let world = entities.iter().find(|e|
            e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("worldspawn")));
        let value = |key: &str, default| world.map_or(default, |e| ent_f32(e, key, default, |v| v.is_finite()));
        Self {
            player_speed: value("sv_speed", 320.0),
            max_speed: value("pl_maxspeed", 320.0),
            max_air_speed: value("pl_maxairspeed", 320.0),
            acceleration: value("pl_accelerate", 10.0),
            air_acceleration: value("pl_airaccelerate", 2.0),
            friction: value("pl_friction", 6.0),
            stop_speed: value("pl_stopspeed", 100.0),
            jump_speed: value("pl_jump_speed", 300.0),
            ..Self::default()
        }
    }

    pub fn query_cvar(&self, name: &str) -> Option<(&'static str, String, &'static str)> {
        let lower = name.to_ascii_lowercase();
        let (canonical, val, default) = match lower.as_str() {
            "sv_speed" => ("sv_Speed", self.player_speed.to_string(), "320"),
            "pl_maxairspeed" => ("pl_maxairspeed", self.max_air_speed.to_string(), "320"),
            "pl_accelerate" => ("pl_Accelerate", self.acceleration.to_string(), "10"),
            "pl_airaccelerate" => ("pl_AirAccelerate", self.air_acceleration.to_string(), "2"),
            "pl_friction" => ("pl_Friction", self.friction.to_string(), "6"),
            "pl_stopspeed" => ("pl_StopSpeed", self.stop_speed.to_string(), "100"),
            "pl_jump_speed" => ("pl_jump_speed", self.jump_speed.to_string(), "300"),
            "pl_waterfriction" => ("pl_WaterFriction", self.water_friction.to_string(), "1"),
            "pl_flightfriction" => ("pl_FlightFriction", self.flight_friction.to_string(), "3"),
            "pl_duckscale" => ("pl_DuckScale", self.duck_scale.to_string(), "0.25"),
            "pl_swimscale" => ("pl_SwimScale", self.swim_scale.to_string(), "0.5"),
            "pl_wadescale" => ("pl_WadeScale", self.wade_scale.to_string(), "0.7"),
            "pl_wateraccelerate" => ("pl_WaterAccelerate", self.water_accelerate.to_string(), "4"),
            "pl_flyaccelerate" => ("pl_FlyAccelerate", self.fly_accelerate.to_string(), "8"),
            "pl_waterjump_factor" => ("pl_waterjump_factor", self.waterjump_factor.to_string(), "0.1"),
            "pl_maxladderspeed" => ("pl_maxladderspeed", self.max_ladder_speed.to_string(), "250"),
            "pl_maxladder_h_speed" => ("pl_maxladder_h_speed", self.max_ladder_h_speed.to_string(), "50"),
            "pl_ladder_h_deccel" => ("pl_ladder_h_deccel", self.ladder_h_deccel.to_string(), "150"),
            "pl_smooth_move" => ("pl_smooth_move", i32::from(self.smooth_move).to_string(), "1"),
            "sv_floor_stopvelocity" => ("sv_floor_stopvelocity", self.floor_stop_velocity.to_string(), "100"),
            "sv_laddercontrol" => ("sv_laddercontrol", self.ladder_control.to_string(), "0.33"),
            "sv_maxvelocity" => ("sv_maxvelocity", self.max_velocity.to_string(), "2000"),
            "sv_nophysics" => ("sv_NoPhysics", i32::from(self.no_physics).to_string(), "0"),
            "sv_nostep" => ("sv_nostep", i32::from(self.no_step).to_string(), "0"),
            _ => return None,
        };
        Some((canonical, val, default))
    }

    pub fn set_cvar(&mut self, name: &str, raw: &str) -> Option<Result<(&'static str, String), &'static str>> {
        let lower = name.to_ascii_lowercase();
        let trimmed = raw.trim();
        match lower.as_str() {
            "sv_nophysics" => return Some(match trimmed.parse::<i32>() {
                Ok(v) => {
                    self.no_physics = v != 0;
                    Ok(("sv_NoPhysics", i32::from(self.no_physics).to_string()))
                }
                Err(_) => Err("Usage: sv_NoPhysics <0|1>"),
            }),
            "sv_nostep" => return Some(match trimmed.parse::<i32>() {
                Ok(v) => {
                    self.no_step = v != 0;
                    Ok(("sv_nostep", i32::from(self.no_step).to_string()))
                }
                Err(_) => Err("Usage: sv_nostep <0|1>"),
            }),
            "pl_smooth_move" => return Some(match trimmed.parse::<i32>() {
                Ok(v) => {
                    self.smooth_move = v != 0;
                    Ok(("pl_smooth_move", i32::from(self.smooth_move).to_string()))
                }
                Err(_) => Err("Usage: pl_smooth_move <0|1>"),
            }),
            _ => {}
        }
        let (canonical, slot, usage): (&'static str, &mut f32, &'static str) = match lower.as_str() {
            "sv_speed" => ("sv_Speed", &mut self.player_speed, "Usage: sv_Speed <float >= 0>"),
            "pl_maxairspeed" => ("pl_maxairspeed", &mut self.max_air_speed, "Usage: pl_maxairspeed <float >= 0>"),
            "pl_accelerate" => ("pl_Accelerate", &mut self.acceleration, "Usage: pl_Accelerate <float >= 0>"),
            "pl_airaccelerate" => ("pl_AirAccelerate", &mut self.air_acceleration, "Usage: pl_AirAccelerate <float >= 0>"),
            "pl_friction" => ("pl_Friction", &mut self.friction, "Usage: pl_Friction <float >= 0>"),
            "pl_stopspeed" => ("pl_StopSpeed", &mut self.stop_speed, "Usage: pl_StopSpeed <float >= 0>"),
            "pl_jump_speed" => ("pl_jump_speed", &mut self.jump_speed, "Usage: pl_jump_speed <float >= 0>"),
            "pl_waterfriction" => ("pl_WaterFriction", &mut self.water_friction, "Usage: pl_WaterFriction <float >= 0>"),
            "pl_flightfriction" => ("pl_FlightFriction", &mut self.flight_friction, "Usage: pl_FlightFriction <float >= 0>"),
            "pl_duckscale" => ("pl_DuckScale", &mut self.duck_scale, "Usage: pl_DuckScale <float >= 0>"),
            "pl_swimscale" => ("pl_SwimScale", &mut self.swim_scale, "Usage: pl_SwimScale <float >= 0>"),
            "pl_wadescale" => ("pl_WadeScale", &mut self.wade_scale, "Usage: pl_WadeScale <float >= 0>"),
            "pl_wateraccelerate" => ("pl_WaterAccelerate", &mut self.water_accelerate, "Usage: pl_WaterAccelerate <float >= 0>"),
            "pl_flyaccelerate" => ("pl_FlyAccelerate", &mut self.fly_accelerate, "Usage: pl_FlyAccelerate <float >= 0>"),
            "pl_waterjump_factor" => ("pl_waterjump_factor", &mut self.waterjump_factor, "Usage: pl_waterjump_factor <float >= 0>"),
            "pl_maxladderspeed" => ("pl_maxladderspeed", &mut self.max_ladder_speed, "Usage: pl_maxladderspeed <float >= 0>"),
            "pl_maxladder_h_speed" => ("pl_maxladder_h_speed", &mut self.max_ladder_h_speed, "Usage: pl_maxladder_h_speed <float >= 0>"),
            "pl_ladder_h_deccel" => ("pl_ladder_h_deccel", &mut self.ladder_h_deccel, "Usage: pl_ladder_h_deccel <float >= 0>"),
            "sv_floor_stopvelocity" => ("sv_floor_stopvelocity", &mut self.floor_stop_velocity, "Usage: sv_floor_stopvelocity <float >= 0>"),
            "sv_laddercontrol" => ("sv_laddercontrol", &mut self.ladder_control, "Usage: sv_laddercontrol <float >= 0>"),
            "sv_maxvelocity" => ("sv_maxvelocity", &mut self.max_velocity, "Usage: sv_maxvelocity <float >= 0>"),
            _ => return None,
        };
        match trimmed.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
            Some(v) => {
                *slot = v;
                Some(Ok((canonical, v.to_string())))
            }
            None => Some(Err(usage)),
        }
    }
}

// Dry, ordinary-ground subset of PlayerApplyMovementFriction (0x1011f9f0).
pub(super) fn apply_ground_friction(velocity: &mut [f32; 3], normal: [f32; 3], settings: MovementSettings, dt: f32) {
    let normal_speed = (0..3).map(|i| velocity[i] * normal[i]).sum::<f32>();
    let normal_velocity = normal.map(|v| v * normal_speed);
    let tangent: [f32; 3] = std::array::from_fn(|i| velocity[i] - normal_velocity[i]);
    let speed = tangent.iter().map(|v| v * v).sum::<f32>().sqrt();
    if speed < 1.0 {
        *velocity = normal_velocity;
        return;
    }
    let total_speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    let control = if speed < settings.stop_speed { settings.stop_speed } else { total_speed };
    let scale = (speed - control * dt * settings.friction).max(0.0) / speed;
    *velocity = std::array::from_fn(|i| normal_velocity[i] + tangent[i] * scale);
}

// The original caps the component along the wish direction, not total speed.
pub(super) fn accelerate_horizontal(velocity: &mut [f32; 3], wish: [f32; 2], speed: f32, acceleration: f32, dt: f32) {
    let remaining = speed - (velocity[0] * wish[0] + velocity[1] * wish[1]);
    if remaining > 0.0 {
        let amount = (speed * dt * acceleration).min(remaining);
        velocity[0] += amount * wish[0];
        velocity[1] += amount * wish[1];
    }
}

// Ground-move velocity projection in FUN_10121200; preserve the pre-clip speed.
pub(super) fn project_ground_velocity(velocity: &mut [f32; 3], normal: [f32; 3]) {
    let speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    let dot = (0..3).map(|i| velocity[i] * normal[i]).sum::<f32>();
    if dot < 0.0 {
        for i in 0..3 { velocity[i] -= dot * normal[i]; }
    }
    let clipped_speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    if clipped_speed > 1e-4 {
        for v in velocity { *v *= speed / clipped_speed; }
    } else {
        *velocity = [0.0; 3];
    }
}

// Candidate for PlayerSlideMoveWithGravity (1011eb00). Live movement uses
// approximate traces; the original collision rules are not complete yet.
pub(super) fn slide_move_candidate(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>,
    trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) -> bool {
    slide_move_candidate_ex(position, velocity, dt, gravity, ground_plane, false, trace)
}

pub(super) fn slide_move_candidate_ex(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>, restore_velocity: bool,
    mut trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) -> bool {
    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| a[i] * b[i]).sum()
    }
    fn clip(v: [f32; 3], n: [f32; 3]) -> [f32; 3] {
        let d = dot(v, n);
        if d < 0.0 { std::array::from_fn(|i| v[i] - d * 1.001 * n[i]) } else { v }
    }
    let primal = [velocity[0], velocity[1], velocity[2] - gravity * dt];
    let mut end_velocity = *velocity;
    end_velocity[2] -= gravity * dt;
    velocity[2] = (velocity[2] + end_velocity[2]) * 0.5;
    if let Some(n) = ground_plane { *velocity = clip(*velocity, n); }
    let length = dot(*velocity, *velocity).sqrt();
    let mut planes = Vec::with_capacity(5);
    if let Some(n) = ground_plane { planes.push(n); }
    planes.push(if length > 0.0 { velocity.map(|v| v / length) } else { [0.0; 3] });
    let mut remaining = dt;
    let mut blocked = false;
    for _ in 0..6 {
        let end = std::array::from_fn(|i| position[i] + remaining * velocity[i]);
        let hit = trace(*position, end);
        if hit.all_solid && (hit.normal == [0.0; 3] || trace(*position, *position).all_solid) {
            velocity[2] = 0.0;
            return true;
        }
        if !hit.start_solid && hit.fraction > 0.001024 {
            *position = std::array::from_fn(|i| position[i] + hit.fraction * (end[i] - position[i]));
            planes.clear();
        }
        if hit.fraction >= 1.0 { break; }
        blocked = true;
        remaining *= 1.0 - hit.fraction;
        if planes.len() >= 5 {
            *velocity = [0.0; 3];
            return true;
        }
        if planes.iter().any(|&p| dot(p, hit.normal) > 0.99) {
            for i in 0..3 { velocity[i] += hit.normal[i]; }
            continue;
        }
        planes.push(hit.normal);
        for i in 0..planes.len() {
            if dot(*velocity, planes[i]) >= 0.1 { continue; }
            let mut next = clip(*velocity, planes[i]);
            let mut end_next = clip(end_velocity, planes[i]);
            for j in 0..planes.len() {
                if i == j || dot(next, planes[j]) >= 0.1 { continue; }
                next = clip(next, planes[j]);
                end_next = clip(end_next, planes[j]);
                if dot(next, planes[i]) < 0.0 {
                    let a = planes[i];
                    let b = planes[j];
                    let mut crease = [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
                    let len = dot(crease, crease).sqrt();
                    if len != 0.0 { crease = crease.map(|v| v / len); }
                    let d = dot(*velocity, crease);
                    let e = dot(end_velocity, crease);
                    next = crease.map(|v| v * d);
                    end_next = crease.map(|v| v * e);
                    if (0..planes.len()).any(|k| k != i && k != j && dot(next, planes[k]) < 0.01) {
                        *velocity = [0.0; 3];
                        return true;
                    }
                }
            }
            *velocity = next;
            end_velocity = end_next;
            break;
        }
    }
    *velocity = end_velocity;
    // PlayerSlideMoveWithGravity (0x1011eb00:122 vs 159/255/284): restore primal
    // velocity on normal loop exit while pm_time != 0, NOT on early-return stops,
    // and BEFORE PlayerStepSlideMove's final step-down ClipVelocityVector.
    if restore_velocity {
        *velocity = primal;
    }
    blocked
}

// Candidate transcription of PlayerStepSlideMove (1011f300), including its
// point-at-raised-position test and all-solid fallback. Trace validity and
// collision callbacks remain the caller's responsibility.
#[cfg(test)]
pub(super) fn step_slide_candidate(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>,
    trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) {
    step_slide_candidate_ex(position, velocity, dt, gravity, ground_plane, false, trace);
}

pub(super) fn step_slide_candidate_ex(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>, restore_velocity: bool,
    trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) {
    step_slide_candidate_with_height(position, velocity, dt, gravity, ground_plane, restore_velocity, 18.0, trace);
}

pub(super) fn step_slide_candidate_with_height(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>, restore_velocity: bool, step_height: f32,
    mut trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) {
    let start = *position;
    let original_velocity = *velocity;
    if !slide_move_candidate_ex(position, velocity, dt, gravity, ground_plane, restore_velocity, &mut trace)
        || step_height <= 0.0
    {
        return;
    }
    let down = [start[0], start[1], start[2] - step_height];
    let ground = trace(start, down);
    if velocity[2] > 0.0 && (ground.fraction == 1.0 || ground.normal[2] < 0.7) {
        return;
    }
    let raised = [start[0], start[1], start[2] + step_height];
    if trace(raised, raised).all_solid { return; }
    let unstepped = *position;
    *position = raised;
    *velocity = original_velocity;
    slide_move_candidate_ex(position, velocity, dt, gravity, ground_plane, restore_velocity, &mut trace);
    let down = [position[0], position[1], position[2] - step_height];
    let mut hit = trace(*position, down);
    if hit.all_solid {
        let distance = (0..3).map(|i| (position[i] - raised[i]).powi(2)).sum::<f32>().sqrt();
        if distance < 1.0 {
            *position = unstepped;
        } else {
            *position = std::array::from_fn(|i| (raised[i] + position[i]) * 0.5);
            let down = [position[0], position[1], position[2] - step_height];
            hit = trace(*position, down);
            if hit.all_solid {
                *position = unstepped;
            } else {
                *position = std::array::from_fn(|i| position[i] + hit.fraction * (down[i] - position[i]));
            }
        }
    } else {
        *position = std::array::from_fn(|i| position[i] + hit.fraction * (down[i] - position[i]));
    }
    if hit.fraction < 1.0 {
        let dot = (0..3).map(|i| velocity[i] * hit.normal[i]).sum::<f32>();
        if dot < 0.0 {
            for i in 0..3 { velocity[i] -= dot * 1.001 * hit.normal[i]; }
        }
    }
}

// Sample the entire up/across/down path rather than teleporting upward.
// This remains an approximation until swept traces are complete.
pub(super) fn try_sampled_step(
    start: [f32; 3], axis: usize, delta: f32, height: f32,
    mut solid: impl FnMut([f32; 3]) -> bool,
) -> Option<[f32; 3]> {
    let steps = (height / 2.0).ceil().max(1.0) as usize;
    let mut raised = start;
    for i in 1..=steps {
        raised[2] = start[2] + height * i as f32 / steps as f32;
        if solid(raised) { return None; }
    }
    raised[axis] += delta;
    if solid(raised) { return None; }
    for i in (0..steps).rev() {
        let mut probe = raised;
        probe[2] = start[2] + height * i as f32 / steps as f32;
        if solid(probe) { break; }
        raised = probe;
    }
    Some(raised)
}

pub(super) fn resolve_entity_bounds(
    ent: &ParsedEntity<'_>,
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> Option<([f32; 3], [f32; 3])> {
    if let Some(model) = ent.get("model") {
        if let Some(idx_str) = model.trim().strip_prefix('*') {
            if let Ok(idx) = idx_str.parse::<usize>() {
                if let Some(sub) = submodels.get(idx) {
                    return Some((sub.bounds_min, sub.bounds_max));
                }
            }
        }
    }
    if let Some(origin) = ent.get("origin").and_then(parse_vec3) {
        return Some((
            [origin[0] - 24.0, origin[1] - 24.0, origin[2] - 24.0],
            [origin[0] + 24.0, origin[1] + 24.0, origin[2] + 48.0],
        ));
    }
    None
}

pub(super) fn ent_f32(ent: &ParsedEntity<'_>, key: &str, default: f32, valid: fn(&f32) -> bool) -> f32 {
    ent.get(key).and_then(|s| s.trim().parse::<f32>().ok()).filter(valid).unwrap_or(default)
}

pub(super) fn ent_u32(ent: &ParsedEntity<'_>, key: &str) -> u32 {
    ent.get(key).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0)
}

fn ent_lower_nonempty(ent: &ParsedEntity<'_>, key: &str) -> Option<String> {
    ent.get(key).map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty())
}

pub(super) fn parse_lifts(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel])
    -> Vec<(usize, Lift)>
{
    let text = String::from_utf8_lossy(objects);
    let entities = parse_entities(&text);
    let path_corners: std::collections::HashMap<String, ([f32; 3], Option<String>, f32, bool)> = entities
        .iter()
        .filter(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("path_corner")))
        .filter_map(|e| {
            let name = e.get("targetname")?.trim().to_ascii_lowercase();
            let origin = e.get("origin").and_then(parse_vec3)?;
            let next = ent_lower_nonempty(e, "target");
            let wait = ent_f32(e, "wait", 0.0, |v| v.is_finite());
            let teleport = ent_u32(e, "spawnflags") & 1 != 0;
            Some((name, (origin, next, wait, teleport)))
        })
        .collect();
    let mut lifts = Vec::new();
    for door in &entities {
        let Some(classname) = door.get("classname") else {
            continue;
        };
        let is_door = classname.eq_ignore_ascii_case("func_door");
        let is_plat = classname.eq_ignore_ascii_case("func_plat");
        let is_train = classname.eq_ignore_ascii_case("func_train");
        let is_button = classname.eq_ignore_ascii_case("func_button");
        if !is_door && !is_plat && !is_train && !is_button {
            continue;
        }
        let Some(model) = door.get("model").and_then(|s| s.strip_prefix('*'))
            .and_then(|s| s.parse::<usize>().ok()).filter(|&i| i > 0) else { continue };
        let Some(sub) = submodels.get(model) else { continue };
        if is_train {
            let mut waypoints = Vec::new();
            let mut cur = door.get("target").map(|s| s.trim().to_ascii_lowercase());
            let mut visited = std::collections::HashSet::new();
            while let Some(name) = cur {
                if !visited.insert(name.clone()) {
                    break;
                }
                if let Some((origin, next, wait, teleport)) = path_corners.get(&name) {
                    waypoints.push(TrainWaypoint {
                        pos: [
                            origin[0] - sub.bounds_min[0],
                            origin[1] - sub.bounds_min[1],
                            origin[2] - sub.bounds_min[2],
                        ],
                        wait: *wait,
                        teleport: *teleport,
                    });
                    cur = next.clone();
                } else {
                    break;
                }
            }
            if waypoints.len() < 2 {
                continue;
            }
            let start_pos = waypoints[0].pos;
            let bounds_min = std::array::from_fn(|i| sub.bounds_min[i] + start_pos[i]);
            let bounds_max = std::array::from_fn(|i| sub.bounds_max[i] + start_pos[i]);
            let delta = [
                waypoints[1].pos[0] - waypoints[0].pos[0],
                waypoints[1].pos[1] - waypoints[0].pos[1],
                waypoints[1].pos[2] - waypoints[0].pos[2],
            ];
            let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt().max(1.0);
            let direction = [delta[0] / distance, delta[1] / distance, delta[2] / distance];
            let speed = ent_f32(door, "speed", 100.0, |v| v.is_finite() && *v > 0.0);
            let spawnflags = ent_u32(door, "spawnflags");
            // OG InitializeTrainEntityOnSpawn (0x100723d0):
            // spawnflags & 4 disables block damage; otherwise dmg == 0.0 defaults to 100.0.
            let damage = if spawnflags & 4 != 0 {
                0.0
            } else {
                let d = ent_f32(door, "dmg", 0.0, |v| v.is_finite());
                if d == 0.0 { 100.0 } else { d }
            };
            lifts.push((model, Lift {
                submodel: model, demo_translation: None,
                targetname: door.get("targetname").map(|s| s.to_ascii_lowercase()),
                target: ent_lower_nonempty(door, "target"),
                spawnflags,
                first_node: sub.source_words[0],
                initial_bounds_min: sub.bounds_min,
                bounds_min,
                bounds_max,
                trigger_min: bounds_min,
                trigger_max: bounds_max,
                extra_triggers: Vec::new(),
                wait: 0.0,
                distance,
                direction,
                automatic: true,
                speed,
                offset: 0.0,
                phase: LiftPhase::Up,
                sounds: parse_mover_sounds(door, true),
                waypoints,
                waypoint_idx: 0,
                waypoint_wait: 0.0,
                train_time: 1.2,
                train_leg: None,
                correction: None,
                door_time: 0.0,
                door_leg: None,
                door_correction: None,
                trigger_cooldown_until: 0.0,
                trigger_cooldown_sec: 0.0,
                damage,
                damage_cooldown: 0.0,
                portal_areas: None,
                portal_open: false,
            }));
            continue;
        }
        let direction = if is_plat {
            [0.0, 0.0, 1.0]
        } else {
            let angle = door.get("angle").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            if !angle.is_finite() { continue; }
            if angle == -1.0 { [0.0, 0.0, 1.0] } else if angle == -2.0 {
                [0.0, 0.0, -1.0]
            } else {
                let radians = angle.to_radians();
                [radians.cos(), radians.sin(), 0.0]
            }
        };
        let origin = door.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
        let bounds_min = std::array::from_fn(|i| sub.bounds_min[i] + origin[i]);
        let bounds_max = std::array::from_fn(|i| sub.bounds_max[i] + origin[i]);
        let automatic = !is_button && door.get("targetname").is_none();
        // InitializeButtonEntityOnSpawn (0x1006d1c0) defaults: lip=4.0, speed=40.0, no default MGM door sounds.
        let lip = ent_f32(door, "lip", if is_button { 4.0 } else { 8.0 }, |v| v.is_finite());
        let speed = ent_f32(door, "speed", if is_plat { 200.0 } else if is_button { 40.0 } else { 100.0 }, |v| v.is_finite() && *v > 0.0);
        let raw_wait = ent_f32(door, "wait", if is_button { 1.0 } else { 3.0 }, |v| v.is_finite());
        let wait = if !is_button && raw_wait == 0.0 { 3.0 } else { raw_wait };
        let height_override = is_plat.then(|| {
            door.get("height").and_then(|s| s.trim().parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0)
        }).flatten();
        // WorldInitializeInlineModels (0x10127d50), InitializeDoorEntityOnSpawn (0x1006f970),
        // InitializePlatEntityOnSpawn (0x10070e80), and InitializeButtonEntityOnSpawn (0x1006d1c0)
        // all compute travel distance directly from the inflated inline-model bounds without subtracting 2.0.
        let distance = height_override.unwrap_or_else(|| {
            (0..3).map(|i|
                direction[i].abs() * (sub.bounds_max[i] - sub.bounds_min[i])
            ).sum::<f32>() - lip
        });
        if !distance.is_finite() || distance <= 0.0 { continue; }
        let spawnflags = ent_u32(door, "spawnflags");
        let (trigger_min, trigger_max, extra_triggers, trigger_cooldown_sec) = if is_button {
            // Driven by EffectTrigger / damage_button_ray instead of an auto-door box.
            ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3], Vec::new(), 0.0)
        } else if is_plat && automatic {
            // CreateDoorTriggerVolumeEntity (0x100710f0): inset 25u XY trigger; PLAT_LOW_TRIGGER (spawnflags & 1) caps z_max.
            let mut min_x = bounds_min[0] + 25.0;
            let mut max_x = bounds_max[0] - 25.0;
            if max_x <= min_x {
                min_x = (bounds_min[0] + bounds_max[0]) * 0.5;
                max_x = min_x + 1.0;
            }
            let mut min_y = bounds_min[1] + 25.0;
            let mut max_y = bounds_max[1] - 25.0;
            if max_y <= min_y {
                min_y = (bounds_min[1] + bounds_max[1]) * 0.5;
                max_y = min_y + 1.0;
            }
            let mut max_z = bounds_max[2] + 8.0;
            let min_z = max_z - (distance + lip);
            if spawnflags & 1 != 0 {
                max_z = min_z + 8.0;
            }
            ([min_x, min_y, min_z], [max_x, max_y, max_z], Vec::new(), 0.2)
        } else if automatic {
            // CreateDoorProximityTrigger (0x10070080) + touch callback (0x1007006a): 1.0s debounce.
            (std::array::from_fn(|i| bounds_min[i] - if i < 2 { 60.0 } else { 0.0 }),
             std::array::from_fn(|i| bounds_max[i] + if i < 2 { 60.0 } else { 0.0 }),
             Vec::new(),
             1.0)
        } else {
            let name = door.get("targetname").unwrap();
            // Triggered via `trigger_targets` (e.g. `func_button`, `trigger_once`, `trigger_relay`) when no `trigger_multiple` matches.
            let matching_ents: Vec<_> = entities.iter()
                .filter(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("trigger_multiple"))
                    && e.get("target").is_some_and(|s| s.eq_ignore_ascii_case(name)))
                .collect();
            // InitializeTriggerMultipleEntity (0x1011a410): default wait cooldown is 0.2s.
            let trig_wait = matching_ents.first()
                .map(|e| {
                    let w = ent_f32(e, "wait", 0.2, |v| v.is_finite() && *v >= 0.0);
                    if w == 0.0 { 0.2 } else { w }
                })
                .unwrap_or(0.2);
            let mut matching = matching_ents.into_iter()
                .filter_map(|trigger| resolve_entity_bounds(trigger, submodels));
            if let Some((first_min, first_max)) = matching.next() {
                (first_min, first_max, matching.collect(), trig_wait)
            } else {
                ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3], Vec::new(), trig_wait)
            }
        };
        // InitializeDoorEntityOnSpawn (0x1006f970): func_door START_OPEN (spawnflags & 1)
        // opens the area portal, moves origin to aPos2 (bounds + direction * distance), and
        // swaps aPos1/aPos2 so travel proceeds in -direction back to the closed doorway.
        let start_open = is_door && (spawnflags & 1 != 0);
        let (bounds_min, bounds_max, direction) = if start_open {
            let shift: [f32; 3] = std::array::from_fn(|i| direction[i] * distance);
            (
                std::array::from_fn(|i| bounds_min[i] + shift[i]),
                std::array::from_fn(|i| bounds_max[i] + shift[i]),
                std::array::from_fn(|i| -direction[i]),
            )
        } else if is_plat && automatic {
            // InitializePlatEntityOnSpawn (0x10070e80) builds the trigger
            // at the authored top position, then links the brush at aPos2.
            let mut bottom_min = bounds_min;
            let mut bottom_max = bounds_max;
            bottom_min[2] -= distance;
            bottom_max[2] -= distance;
            (bottom_min, bottom_max, direction)
        } else {
            (bounds_min, bounds_max, direction)
        };
        // OG InitializeDoorEntityOnSpawn (0x1006f970): flTouch_debounce_time (used as dmg by
        // DoorOnBlocked 0x10070980) defaults to 2.0 when unset or 0.0.
        let damage = if is_door {
            let d = ent_f32(door, "dmg", 2.0, |v| v.is_finite() && *v >= 0.0);
            if d == 0.0 { 2.0 } else { d }
        } else {
            0.0
        };
        lifts.push((model, Lift {
            submodel: model, demo_translation: None,
            targetname: (!is_button).then(|| door.get("targetname").map(|s| s.to_ascii_lowercase())).flatten(),
            target: ent_lower_nonempty(door, "target"),
            spawnflags,
            first_node: sub.source_words[0], initial_bounds_min: sub.bounds_min, bounds_min,
            bounds_max, trigger_min, trigger_max, extra_triggers, wait,
            distance, direction, automatic, speed, offset: 0.0, phase: LiftPhase::Bottom,
            sounds: parse_mover_sounds(door, !is_button),
            waypoints: Vec::new(),
            waypoint_idx: 0,
            waypoint_wait: 0.0,
            train_time: 0.,
            train_leg: None,
            correction: None,
            door_time: 0.0,
            door_leg: None,
            door_correction: None,
            trigger_cooldown_until: 0.0,
            trigger_cooldown_sec,
            damage,
            damage_cooldown: 0.0,
            portal_areas: None,
            portal_open: start_open,
        }));
    }
    lifts
}

pub(super) fn parse_rotating_brushes(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel])
    -> Vec<(usize, RotatingBrush)>
{
    let text = String::from_utf8_lossy(objects);
    parse_entities(&text).into_iter().filter_map(|ent| {
        let classname = ent.get("classname")?;
        let is_rot = classname.eq_ignore_ascii_case("func_rotating");
        let is_rot_door = classname.eq_ignore_ascii_case("func_door_rotating");
        if !is_rot && !is_rot_door { return None; }
        let model = ent.get("model")?.trim().strip_prefix('*')?.parse::<usize>().ok()?;
        if model == 0 || model >= submodels.len() { return None; }
        let origin = ent.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
        let flags = ent_u32(&ent, "spawnflags");
        let direction = if flags & 2 != 0 { -1.0 } else { 1.0 };
        // RotDoor (0x10071df0): 0x40 = X, 0x80 = Y, else Z.
        // Rotating (0x10071620): 4 = X (roll), 8 = Y (pitch per 0x10148e70), else Z (yaw); 2 reverses.
        let (x_bit, y_bit) = if is_rot_door { (0x40, 0x80) } else { (4, 8) };
        let axis = if flags & x_bit != 0 {
            [direction, 0.0, 0.0]
        } else if flags & y_bit != 0 {
            [0.0, direction, 0.0]
        } else {
            [0.0, 0.0, direction]
        };
        let speed = ent_f32(&ent, "speed", 100.0, |s| s.is_finite() && *s != 0.0);
        let default_dmg = if is_rot_door { 3 } else { 2 };
        let damage = ent.get("dmg").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map(|v| if v == 0.0 { default_dmg } else { v.clamp(0.0, 10000.0) as i32 })
            .unwrap_or(default_dmg);
        let sub = &submodels[model];
        let starts_on = flags & 1 != 0;
        let (door_target_angle, door_wait, door_phase, door_angle, door_automatic, trigger_min, trigger_max, portal_open) = if is_rot_door {
            let distance = ent_f32(&ent, "distance", 90.0, |v| v.is_finite() && *v != 0.0);
            let wait = ent_f32(&ent, "wait", 2.0, |v| v.is_finite() && *v >= 0.0);
            let tmin = std::array::from_fn(|i| sub.bounds_min[i] - if i < 2 { 60.0 } else { 0.0 });
            let tmax = std::array::from_fn(|i| sub.bounds_max[i] + if i < 2 { 60.0 } else { 0.0 });
            (
                Some(distance),
                wait,
                if starts_on { LiftPhase::Waiting(wait) } else { LiftPhase::Bottom },
                if starts_on { distance } else { 0.0 },
                ent.get("targetname").is_none(),
                tmin,
                tmax,
                starts_on,
            )
        } else {
            (None, 0.0, LiftPhase::Bottom, 0.0, false, [0.0; 3], [0.0; 3], false)
        };
        Some((model, RotatingBrush {
            submodel: model,
            targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
            origin,
            axis,
            speed,
            starts_on,
            active: starts_on,
            base_angle: 0.0,
            changed_at: 0.0,
            simulation_time: None,
            damage,
            first_node: sub.source_words[0],
            bounds_min: sub.bounds_min,
            bounds_max: sub.bounds_max,
            // InitializeRotDoorEntityOnSpawn (0x10071df0) does NOT apply g_usedefaultMGMsounds;
            // only InitializeDoorEntityOnSpawn (0x1006f970, func_door) does.
            sounds: parse_mover_sounds(&ent, false),
            door_target_angle,
            door_wait,
            door_phase,
            door_angle,
            door_automatic,
            trigger_min,
            trigger_max,
            portal_areas: None,
            portal_open,
        }))
    }).collect()
}

#[cfg(feature = "frontend")]
pub(super) fn parse_portal_cameras(
    entities: &[ParsedEntity<'_>],
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> Vec<(usize, PortalCamera)> {
    let mut targets: std::collections::HashMap<String, ([f32; 3], [f32; 3])> =
        std::collections::HashMap::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("target_portal") {
            continue;
        }
        let Some(name) = ent.get("targetname") else { continue };
        let origin = ent.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
        let angles = ent
            .get("angles")
            .and_then(parse_vec3)
            .unwrap_or_else(|| [0.0, ent_f32(ent, "angle", 0.0, |v| v.is_finite()), 0.0]);
        targets.insert(name.to_ascii_lowercase(), (origin, angles));
    }

    entities
        .iter()
        .filter_map(|ent| {
            let classname = ent.get("classname")?;
            if !classname.eq_ignore_ascii_case("func_portal") {
                return None;
            }
            let model = ent.get("model")?.trim().strip_prefix('*')?.parse::<usize>().ok()?;
            if model == 0 || model >= submodels.len() {
                return None;
            }
            let target = ent.get("target")?.to_ascii_lowercase();
            let &(target_origin, target_angles) = targets.get(&target)?;
            let rotate_speed = ent
                .get("rotate")
                .or_else(|| ent.get("speed"))
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            Some((
                model,
                PortalCamera {
                    target_origin,
                    target_angles,
                    rotate_speed,
                },
            ))
        })
        .collect()
}

#[derive(Clone, Debug)]
pub(super) struct EffectTrigger {
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) target: String,
    pub(super) once: bool,
    pub(super) fired: bool,
    pub(super) inside: bool,
    pub(super) delay: f32,
    pub(super) wait: f32,
    pub(super) next_fire_time: f32,
    pub(super) is_button: bool,
    pub(super) health: f32,
    pub(super) max_health: f32,
    pub(super) button_lift: Option<usize>,
}

#[derive(Clone, Debug)]
pub(super) struct TriggerRelay {
    pub(super) targetname: String,
    pub(super) target: String,
    pub(super) delay: f32,
}

#[derive(Clone, Debug)]
pub(super) struct PendingTrigger {
    pub(super) target: String,
    pub(super) fire_time: f32,
}

pub(super) fn parse_effect_triggers(
    entities: &[ParsedEntity<'_>],
    submodels: &[crate::renderer::formats::slv::Submodel],
    parsed_lifts: &[(usize, Lift)],
) -> Vec<EffectTrigger> {
    entities
        .iter()
        .filter_map(|ent| {
            let class = ent.get("classname")?;
            let is_once = class.eq_ignore_ascii_case("trigger_once");
            let is_button = class.eq_ignore_ascii_case("func_button");
            let is_trigger = is_once
                || class.eq_ignore_ascii_case("trigger_multiple")
                || is_button;
            if !is_trigger {
                return None;
            }
            let target = ent.get("target")?.trim();
            if target.is_empty() {
                return None;
            }
            let (bounds_min, bounds_max) = resolve_entity_bounds(ent, submodels)?;
            let delay = ent
                .get("delay")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(0.0);
            let wait = ent
                .get("wait")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(if is_once { 0.0 } else { 0.2 });
            let max_health = if is_button {
                ent.get("health")
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            let button_lift = if is_button {
                let model = ent
                    .get("model")
                    .and_then(|s| s.strip_prefix('*'))
                    .and_then(|s| s.parse::<usize>().ok());
                model.and_then(|m| parsed_lifts.iter().position(|(lm, _)| *lm == m))
            } else {
                None
            };
            Some(EffectTrigger {
                bounds_min,
                bounds_max,
                target: target.to_ascii_lowercase(),
                once: is_once,
                fired: false,
                inside: false,
                delay,
                wait,
                next_fire_time: 0.0,
                is_button,
                health: max_health,
                max_health,
                button_lift,
            })
        })
        .collect()
}

pub(super) fn parse_trigger_relays(entities: &[ParsedEntity<'_>]) -> Vec<TriggerRelay> {
    entities
        .iter()
        .filter_map(|ent| {
            if !ent
                .get("classname")
                .is_some_and(|s| s.eq_ignore_ascii_case("trigger_relay"))
            {
                return None;
            }
            let targetname = ent.get("targetname")?.trim();
            let target = ent.get("target")?.trim();
            if targetname.is_empty() || target.is_empty() {
                return None;
            }
            let delay = ent
                .get("delay")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(0.0);
            Some(TriggerRelay {
                targetname: targetname.to_ascii_lowercase(),
                target: target.to_ascii_lowercase(),
                delay,
            })
        })
        .collect()
}

pub(super) fn parse_rotator_triggers(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel],
    rotators: &[(usize, RotatingBrush)]) -> Vec<RotatorTrigger>
{
    let text = String::from_utf8_lossy(objects);
    let entities = parse_entities(&text);
    entities.iter().filter_map(|trigger| {
        if !trigger.get("classname")?.eq_ignore_ascii_case("trigger_multiple") { return None; }
        let target = trigger.get("target")?;
        let targets: Vec<_> = rotators.iter().enumerate().filter_map(|(i, (model, _))| {
            entities.iter().any(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("func_rotating"))
                && e.get("targetname").is_some_and(|s| s.eq_ignore_ascii_case(target))
                && e.get("model").and_then(|s| s.trim().strip_prefix('*'))
                    .and_then(|s| s.parse::<usize>().ok()) == Some(*model)).then_some(i)
        }).collect();
        if targets.is_empty() { return None; }
        let (bounds_min, bounds_max) = resolve_entity_bounds(trigger, submodels)?;
        Some(RotatorTrigger { bounds_min, bounds_max, targets, inside: false })
    }).collect()
}

pub(super) fn parse_gravity_triggers(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel]) -> Vec<GravityTrigger> {
    let text = String::from_utf8_lossy(objects);
    parse_entities(&text).iter().filter_map(|ent| {
        if !ent.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("trigger_gravity")) {
            return None;
        }
        let (bounds_min, bounds_max) = resolve_entity_bounds(ent, submodels)?;
        let gravity = ent.get("gravity").and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v != 0.0).unwrap_or(400.0);
        let active = ent.get("run").and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(1) != 0;
        let targetname = ent.get("targetname").map(|v| v.to_string());
        Some(GravityTrigger { bounds_min, bounds_max, gravity, active, targetname })
    }).collect()
}

pub(super) fn parse_gravity_controls(
    objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel],
    gravity_triggers: &[GravityTrigger],
) -> Vec<RotatorTrigger> {
    let text = String::from_utf8_lossy(objects);
    parse_entities(&text).iter().filter_map(|ent| {
        if !ent.get("classname")?.eq_ignore_ascii_case("trigger_multiple") { return None; }
        let target = ent.get("target")?;
        let targets: Vec<_> = gravity_triggers.iter().enumerate().filter_map(|(i, gravity)| {
            gravity.targetname.as_ref().is_some_and(|name| name.eq_ignore_ascii_case(target)).then_some(i)
        }).collect();
        if targets.is_empty() { return None; }
        let (bounds_min, bounds_max) = resolve_entity_bounds(ent, submodels)?;
        Some(RotatorTrigger { bounds_min, bounds_max, targets, inside: false })
    }).collect()
}

pub(super) fn update_gravity_controls(controls: &mut [RotatorTrigger], triggers: &mut [GravityTrigger], feet: [f32; 3]) {
    for control in controls {
        let inside = (0..2).all(|i| feet[i] + PLAYER_RADIUS >= control.bounds_min[i]
            && feet[i] - PLAYER_RADIUS <= control.bounds_max[i])
            && feet[2] + PLAYER_HEIGHT >= control.bounds_min[2]
            && feet[2] <= control.bounds_max[2];
        if inside && !control.inside {
            for &index in &control.targets {
                if let Some(trigger) = triggers.get_mut(index) { trigger.active = !trigger.active; }
            }
        }
        control.inside = inside;
    }
}

pub(super) fn gravity_trigger_velocity_delta(
    triggers: &[GravityTrigger], feet: [f32; 3], world_gravity: f32, dt: f32,
) -> f32 {
    let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
    let max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT];
    triggers.iter().filter(|t| t.active && (0..3).all(|i|
        min[i] <= t.bounds_max[i] && max[i] >= t.bounds_min[i]))
        .map(|t| (world_gravity - t.gravity) * dt).sum()
}

pub(super) fn parse_map_triggers(
    objects: &[u8],
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> (Vec<JumpPadTrigger>, Vec<TeleportTrigger>, Vec<HurtTrigger>) {
    let text = String::from_utf8_lossy(objects);
    let entities = parse_entities(&text);

    let mut targets: std::collections::HashMap<String, ([f32; 3], f32, Option<f32>)> =
        std::collections::HashMap::new();
    for ent in &entities {
        let Some(targetname) = ent.get("targetname") else {
            continue;
        };
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else {
            continue;
        };
        let yaw = ent
            .get("angle")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .or_else(|| ent.get("angles").and_then(parse_vec3).map(|a| a[1]))
            .unwrap_or(0.0);
        let speed = ent
            .get("speed")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite());
        targets.insert(targetname.to_ascii_lowercase(), (origin, yaw, speed));
    }

    let mut jumppads = Vec::new();
    let mut teleports = Vec::new();
    let mut hurts = Vec::new();

    for ent in &entities {
        let Some(classname) = ent.get("classname") else {
            continue;
        };
        if classname.eq_ignore_ascii_case("trigger_jumppad")
            || classname.eq_ignore_ascii_case("trigger_push")
        {
            let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else {
                continue;
            };
            let is_push = classname.eq_ignore_ascii_case("trigger_push");
            let speed = ent
                .get("speed")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(if is_push { 1000.0 } else { 800.0 });
            let velocity = if let Some(mangle) = ent.get("mangle").and_then(parse_vec3) {
                let p = mangle[0].to_radians();
                let y = mangle[1].to_radians();
                [p.cos() * y.cos() * speed, p.cos() * y.sin() * speed, p.sin() * speed]
            } else if let Some(angles) = ent.get("angles").and_then(parse_vec3) {
                let p = angles[0].to_radians();
                let y = angles[1].to_radians();
                let z_sign = if is_push { -1.0 } else { 1.0 };
                [
                    p.cos() * y.cos() * speed,
                    p.cos() * y.sin() * speed,
                    z_sign * p.sin() * speed,
                ]
            } else if let Some(angle) = ent
                .get("angle")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
            {
                if (angle - -1.0).abs() < 0.01 {
                    [0.0, 0.0, speed]
                } else if (angle - -2.0).abs() < 0.01 {
                    [0.0, 0.0, -speed]
                } else {
                    let y = angle.to_radians();
                    [y.cos() * speed, y.sin() * speed, 0.0]
                }
            } else if let Some((dest, _, _)) = ent
                .get("target")
                .and_then(|t| targets.get(&t.to_ascii_lowercase()))
            {
                let center = [
                    (bounds_min[0] + bounds_max[0]) * 0.5,
                    (bounds_min[1] + bounds_max[1]) * 0.5,
                    (bounds_min[2] + bounds_max[2]) * 0.5,
                ];
                let dz = (dest[2] - center[2]).max(32.0);
                let time = (2.0 * dz / 800.0).sqrt().max(0.2);
                [
                    (dest[0] - center[0]) / time,
                    (dest[1] - center[1]) / time,
                    800.0 * time,
                ]
            } else {
                [0.0, 0.0, speed]
            };
            jumppads.push(JumpPadTrigger {
                bounds_min,
                bounds_max,
                velocity,
                continuous_push: is_push,
            });
        } else if classname.eq_ignore_ascii_case("teleport")
            || classname.eq_ignore_ascii_case("misc_teleporter")
            || classname.eq_ignore_ascii_case("teleporter")
            || classname.eq_ignore_ascii_case("trigger_teleport")
        {
            let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else {
                continue;
            };
            if let Some((dest_origin, dest_yaw, max_speed)) = ent
                .get("target")
                .and_then(|t| targets.get(&t.to_ascii_lowercase()))
            {
                teleports.push(TeleportTrigger {
                    bounds_min,
                    bounds_max,
                    dest_origin: *dest_origin,
                    dest_yaw: *dest_yaw,
                    max_speed: *max_speed,
                });
            }
        } else if classname.eq_ignore_ascii_case("trigger_hurt") {
            let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else {
                continue;
            };
            let damage = ent
                .get("dmg")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(5.0)
                .round() as i32;
            let spawnflags = ent
                .get("spawnflags")
                .and_then(|v| v.trim().parse::<u32>().ok())
                .unwrap_or(0);
            let interval = if (spawnflags & 0x10) != 0 { 1.0 } else { 0.1 };
            hurts.push(HurtTrigger {
                bypass_armor: spawnflags & 8 != 0,
                next_touch: Default::default(),
                bounds_min,
                bounds_max,
                damage,
                interval,
                active: (spawnflags & 1) == 0,
                targetname: ent.get("targetname").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()),
                toggleable: (spawnflags & 2) != 0,
            });
        }
    }

    (jumppads, teleports, hurts)
}

/// Find `<map_name>.slv` case-insensitively inside `maps_dir`.
pub fn find_map_file_ci(maps_dir: &std::path::Path, map_name: &str) -> Option<std::path::PathBuf> {
    let trimmed = map_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stem = trimmed
        .strip_suffix(".slv")
        .or_else(|| trimmed.strip_suffix(".SLV"))
        .unwrap_or(trimmed);
    let wanted = format!("{stem}.slv");
    let direct = maps_dir.join(&wanted);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(maps_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case(&wanted) && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

/// Parse `SObjects` Quake-style entity text to locate a player spawn (`origin` + `angle`).
pub fn parse_spawn_point(objects: &[u8]) -> Option<([f32; 3], f32)> {
    let text = String::from_utf8_lossy(objects);
    let mut best_fallback: Option<([f32; 3], f32)> = None;

    for block in text.split('{').skip(1) {
        let body = block.split('}').next().unwrap_or("");
        let mut tokens = Vec::new();
        let mut rest = body;
        while let Some(start) = rest.find('"') {
            let after_start = &rest[start + 1..];
            let Some(end) = after_start.find('"') else { break };
            tokens.push(&after_start[..end]);
            rest = &after_start[end + 1..];
        }

        let mut classname = "";
        let mut origin: Option<[f32; 3]> = None;
        let mut angle = 0.0f32;
        for pair in tokens.chunks_exact(2) {
            let key = pair[0];
            let val = pair[1];
            if key.eq_ignore_ascii_case("classname") {
                classname = val;
            } else if key.eq_ignore_ascii_case("origin") {
                let nums: Vec<f32> = val
                    .split_whitespace()
                    .filter_map(|s| s.parse::<f32>().ok())
                    .collect();
                if nums.len() >= 3 && nums[..3].iter().all(|v| v.is_finite()) {
                    origin = Some([nums[0], nums[1], nums[2]]);
                }
            } else if key.eq_ignore_ascii_case("angle") {
                if let Ok(a) = val.trim().parse::<f32>() {
                    if a.is_finite() {
                        angle = a;
                    }
                }
            }
        }

        if let Some(pos) = origin {
            if classname.eq_ignore_ascii_case("info_player_start") {
                return Some((pos, angle));
            }
            if best_fallback.is_none()
                && (classname.eq_ignore_ascii_case("info_player_deathmatch")
                    || classname.to_ascii_lowercase().starts_with("info_player_"))
            {
                best_fallback = Some((pos, angle));
            }
        }
    }

    best_fallback
}

pub(in crate::frontend::map_view) fn normalize_speaker_sound(raw: &str) -> Option<String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() { return None; }
    let rel = trimmed.strip_prefix("Sounds/").or_else(|| trimmed.strip_prefix("sounds/")).unwrap_or(&trimmed);
    let mut out = rel.to_string();
    if !out.rsplit('/').next().is_some_and(|name| name.contains('.')) {
        out.push_str(".wav");
    }
    Some(out)
}

pub(in crate::frontend::map_view) type SpeakerSoundEvent = (String, f32, Option<[f32; 3]>);
pub(in crate::frontend::map_view) type RotatorSoundEvent = (String, [f32; 3]);

pub(in crate::frontend::map_view) fn step_target_speaker_list(
    speakers: &mut [TargetSpeaker],
    listener: [f32; 3],
    dt: f32,
) -> (Vec<SpeakerSoundEvent>, Vec<SpeakerSoundEvent>) {
    let mut one_shots = Vec::new();
    let mut active_loops: Vec<SpeakerSoundEvent> = Vec::new();
    if !dt.is_finite() || dt <= 0.0 {
        return (one_shots, active_loops);
    }
    for spk in speakers {
        let is_global = (spk.spawnflags & 4) != 0 || spk.attenuation <= 0.0;
        let pos = (!is_global).then_some(spk.origin);
        let gain = if is_global {
            spk.volume
        } else {
            let dx = spk.origin[0] - listener[0];
            let dy = spk.origin[1] - listener[1];
            let dz = spk.origin[2] - listener[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let max_dist = 1000.0 / spk.attenuation.max(0.1);
            ((1.0 - dist / max_dist).clamp(0.0, 1.0)) * spk.volume
        };
        if (spk.spawnflags & 1) != 0 {
            if spk.loop_active && gain > 0.01 {
                if let Some(existing) = active_loops.iter_mut().find(|(p, _, _)| p.eq_ignore_ascii_case(&spk.noises[0])) {
                    if gain > existing.1 {
                        existing.1 = gain;
                        existing.2 = pos;
                    }
                } else {
                    active_loops.push((spk.noises[0].clone(), gain, pos));
                }
            }
        } else if (spk.spawnflags & 3) == 0 {
            spk.next_play_time -= dt;
            if spk.next_play_time <= 0.0 {
                let mut total_w = 0.0f32;
                let mut weights = [0.0f32; 8];
                let count = spk.noises.len().min(8);
                for (i, weight) in weights[..count].iter_mut().enumerate() {
                    total_w += if spk.last_index == Some(i) { 0.25 } else { 1.0 };
                    *weight = total_w;
                }
                let r = lcg_unit_f32(&mut spk.rng) * total_w;
                let mut chosen = 0usize;
                for (i, &weight) in weights[..count].iter().enumerate() {
                    chosen = i;
                    if r <= weight { break; }
                }
                spk.last_index = Some(chosen);
                if gain > 0.01 {
                    one_shots.push((spk.noises[chosen].clone(), gain, pos));
                }
                let r2 = lcg_unit_f32(&mut spk.rng);
                spk.next_play_time = spk.tradius + r2 * spk.randomwait;
            }
        }
    }
    (one_shots, active_loops)
}

pub(in crate::frontend::map_view) fn parse_target_speakers(entities: &[ParsedEntity<'_>]) -> Vec<TargetSpeaker> {
    let mut speakers = Vec::new();
    for (idx, ent) in entities.iter().enumerate() {
        if !ent.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("target_speaker")) {
            continue;
        }
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        let mut noises = Vec::new();
        for key in ["noise0", "noise1", "noise2", "noise3", "noise4", "noise5", "noise6", "noise7"] {
            if let Some(path) = ent.get(key).and_then(normalize_speaker_sound) {
                noises.push(path);
            }
        }
        if noises.is_empty() {
            if let Some(path) = ent.get("noise").and_then(normalize_speaker_sound) {
                noises.push(path);
            }
        }
        if noises.is_empty() { continue; }
        let mut volume = ent_f32(ent, "volume", 1.0, |v| v.is_finite());
        if volume <= 0.0 { volume = 1.0; }
        if volume > 1.0 { volume *= 0.00390625; }
        let volume = (volume.clamp(0.0, 1.0)) * 0.5;
        let raw_atten = ent_f32(ent, "attenuation", 0.0, |v| v.is_finite());
        let attenuation = if raw_atten == 0.0 { 1.0 } else if raw_atten == -1.0 { 0.0 } else { raw_atten.max(0.0) };
        let tradius = ent.get("tradius")
            .or_else(|| ent.get("wait"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(10.0);
        let randomwait = ent_f32(ent, "randomwait", 0.0, |v| v.is_finite() && *v >= 0.0);
        let spawnflags = ent_u32(ent, "spawnflags");
        let targetname = ent.get("targetname")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());
        let mut rng = 0x51a7_3c1du32.wrapping_add((idx as u32 + 1).wrapping_mul(2_654_435_761));
        let mut next_f32 = || lcg_unit_f32(&mut rng);
        let next_play_time = if (spawnflags & 3) == 0 {
            next_f32() * tradius + next_f32() * randomwait
        } else {
            0.0
        };
        speakers.push(TargetSpeaker {
            origin,
            noises,
            volume,
            attenuation,
            tradius,
            randomwait,
            spawnflags,
            next_play_time,
            last_index: None,
            rng,
            pvs_gated: false,
            targetname,
            loop_active: (spawnflags & 1) != 0,
        });
    }
    speakers
}

pub(in crate::frontend::map_view) fn parse_breakables(
    entities: &[ParsedEntity<'_>],
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> Vec<BreakableBrush> {
    let mut breakables = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("func_breakable") { continue; }
        let Some(model_str) = ent.get("model") else { continue };
        let Ok(model) = model_str.trim().trim_start_matches('*').parse::<usize>() else { continue };
        if model == 0 || model >= submodels.len() { continue; }
        let sub = &submodels[model];
        let origin = ent.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
        let bounds_min = std::array::from_fn(|i| sub.bounds_min[i] + origin[i]);
        let bounds_max = std::array::from_fn(|i| sub.bounds_max[i] + origin[i]);
        let health = ent.get("inithealth")
            .or_else(|| ent.get("init_health"))
            .or_else(|| ent.get("health"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(30.0);
        let respawn_time = ent.get("respawntime")
            .or_else(|| ent.get("respawn_time"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(0.0);
        let debris_count = ent.get("ndebris")
            .or_else(|| ent.get("debriscount"))
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(10);
        let target = ent.get("target").map(|s| s.to_ascii_lowercase());
        let sound_start = ent.get("sound_start")
            .or_else(|| ent.get("soundstart"))
            .or_else(|| ent.get("sound"))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.replace('\\', "/"));
        breakables.push(BreakableBrush {
            model,
            first_node: sub.source_words[0],
            origin,
            bounds_min,
            bounds_max,
            health,
            max_health: health,
            respawn_time,
            respawn_timer: 0.0,
            debris_count,
            target,
            sound_start,
            broken: false,
        });
    }
    breakables
}

pub(crate) fn pickup_spec_for_classname(classname: &str) -> Option<(&'static str, PickupKind)> {
    match classname.to_ascii_lowercase().as_str() {
        "item_health_small" => Some(("level/health10.smd", PickupKind::Health { amount: 10, overheal: false })),
        "item_health" => Some(("level/health25.smd", PickupKind::Health { amount: 25, overheal: false })),
        "item_health_large" => Some(("level/health50.smd", PickupKind::Health { amount: 50, overheal: false })),
        "item_health_mega" => Some(("level/health100.smd", PickupKind::Health { amount: 100, overheal: true })),
        "item_armor_jacket" | "item_armor_shard" => {
            Some(("level/armor_kevlar.smd", PickupKind::Armor { amount: 25, max_armor: 200 }))
        }
        "item_armor_combat" => Some(("level/armor_kevlar.smd", PickupKind::Armor { amount: 50, max_armor: 200 })),
        "item_armor_body" => Some(("level/armor_titanium.smd", PickupKind::Armor { amount: 100, max_armor: 200 })),
        "weapon_pistol" => Some(("level/pistol.smd", PickupKind::Weapon { weapon_idx: 0, ammo_amount: 0 })),
        "weapon_machinegun" => Some(("level/machinegun.smd", PickupKind::Weapon { weapon_idx: 1, ammo_amount: 50 })),
        "weapon_shotgun" => Some(("level/shotgun.smd", PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 })),
        "weapon_grenadelauncher" => Some(("level/glauncher.smd", PickupKind::Weapon { weapon_idx: 3, ammo_amount: 6 })),
        "weapon_railgun" | "weapon_rifle" => Some(("level/rifle.smd", PickupKind::Weapon { weapon_idx: 4, ammo_amount: 5 })),
        "weapon_rocketlauncher" => Some(("level/rlauncher.smd", PickupKind::Weapon { weapon_idx: 5, ammo_amount: 5 })),
        "weapon_hyperblaster" => Some(("level/hyperblaster.smd", PickupKind::Weapon { weapon_idx: 6, ammo_amount: 50 })),
        "weapon_elektra" => Some(("level/elektra.smd", PickupKind::Weapon { weapon_idx: 7, ammo_amount: 50 })),
        "weapon_supersonic" | "weapon_bfg" => Some(("level/supersonic.smd", PickupKind::Weapon { weapon_idx: 8, ammo_amount: 100 })),
        "ammo_bullets" => Some(("level/ammob1.smd", PickupKind::Ammo { weapon_idx: 1, amount: 50 })),
        "ammo_shells" => Some(("level/ammob2.smd", PickupKind::Ammo { weapon_idx: 2, amount: 10 })),
        "ammo_slugs" | "ammo_nails" => Some(("level/ammob3.smd", PickupKind::Ammo { weapon_idx: 4, amount: 5 })),
        "ammo_grenades" => Some(("level/gbox.smd", PickupKind::Ammo { weapon_idx: 3, amount: 6 })),
        "ammo_rockets" => Some(("level/rbox.smd", PickupKind::Ammo { weapon_idx: 5, amount: 5 })),
        "ammo_cells" => Some(("level/cells.smd", PickupKind::Ammo { weapon_idx: 6, amount: 50 })),
        "ammo_elektra" => Some(("level/ete_pack.smd", PickupKind::Ammo { weapon_idx: 7, amount: 50 })),
        "item_quad" | "item_fatality" => Some(("level/fatality.smd", PickupKind::Powerup(PowerupKind::Fatality))),
        "item_protector" => Some(("level/protector.smd", PickupKind::Powerup(PowerupKind::Protector))),
        "item_boomerang" => Some(("level/boomerang.smd", PickupKind::Powerup(PowerupKind::Boomer))),
        "item_pack" => Some(("level/ete_pack.smd", PickupKind::Powerup(PowerupKind::Pack))),
        "item_medipack" => Some(("level/mediKit.smd", PickupKind::Medipack)),
        _ => None,
    }
}

pub(in crate::frontend::map_view) use crate::engine::custom_maps::find_relative_file_ci;

/// Reads `<subdir>/<stem>.7z` when present (preferring it over `<stem>.map`),
/// falling back to `<subdir>/<stem>.map`. Paths are matched case-insensitively.
fn read_map_or_7z_ci_entry(
    root: &std::path::Path,
    subdir: &str,
    stem: &str,
) -> Option<(std::path::PathBuf, u64, Option<std::time::SystemTime>, std::sync::Arc<[u8]>)> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::SystemTime;

    type CacheKey = (std::path::PathBuf, u64, Option<SystemTime>);
    static CACHE: OnceLock<Mutex<HashMap<CacheKey, Arc<[u8]>>>> = OnceLock::new();

    let stat_key = |path: &std::path::Path| -> Option<CacheKey> {
        let meta = std::fs::metadata(path).ok()?;
        Some((path.to_path_buf(), meta.len(), meta.modified().ok()))
    };
    let archive_name = format!("{stem}.7z");
    if let Some(archive_path) = find_relative_file_ci(root, &[subdir, &archive_name])
        && let Some(key) = stat_key(&archive_path)
    {
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock()
            && let Some(bytes) = guard.get(&key)
        {
            return Some((key.0, key.1, key.2, Arc::clone(bytes)));
        }
        if let Ok(file) = std::fs::File::open(&archive_path)
            && let Ok(mut archive) =
                sevenz_turbo::ArchiveReader::new(file, sevenz_turbo::Password::empty())
        {
            let mut extracted = None;
            let _ = archive.for_each_entries(|entry, reader| {
                if !entry.is_directory() && extracted.is_none() {
                    let entry_name = entry.name().replace('\\', "/");
                    let filename = entry_name.rsplit('/').next().unwrap_or(&entry_name);
                    if filename.to_ascii_lowercase().ends_with(".map") {
                        let mut buf = Vec::new();
                        reader.read_to_end(&mut buf)?;
                        extracted = Some(buf);
                        return Ok(false);
                    }
                }
                Ok(true)
            });
            if let Some(buf) = extracted {
                let arc: Arc<[u8]> = Arc::from(buf);
                if let Ok(mut guard) = cache.lock() {
                    guard.insert(key.clone(), Arc::clone(&arc));
                }
                return Some((key.0, key.1, key.2, arc));
            }
        }
    }
    let map_name = format!("{stem}.map");
    let path = find_relative_file_ci(root, &[subdir, &map_name])?;
    let key = stat_key(&path)?;
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(bytes) = guard.get(&key)
    {
        return Some((key.0, key.1, key.2, Arc::clone(bytes)));
    }
    let buf = std::fs::read(&path).ok()?;
    let arc: Arc<[u8]> = Arc::from(buf);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key.clone(), Arc::clone(&arc));
    }
    Some((key.0, key.1, key.2, arc))
}

#[cfg(test)]
pub(in crate::frontend::map_view) fn read_map_or_7z_ci(
    root: &std::path::Path,
    subdir: &str,
    stem: &str,
) -> Option<Vec<u8>> {
    read_map_or_7z_ci_entry(root, subdir, stem).map(|(_, _, _, arc)| arc.to_vec())
}

/// Reads `<subdir>/<stem>.{7z,map}` from the highest-priority layer in `layers`,
/// returning its stat-validated cache key alongside shared bytes.
pub(in crate::frontend::map_view) fn read_map_or_7z_ci_layered_arc(
    layers: &crate::engine::custom_maps::DataLayers,
    subdir: &str,
    stem: &str,
) -> Option<(std::path::PathBuf, u64, Option<std::time::SystemTime>, std::sync::Arc<[u8]>)> {
    for root in &layers.roots {
        if let Some(entry) = read_map_or_7z_ci_entry(root, subdir, stem) {
            return Some(entry);
        }
    }
    None
}

/// Reads `<subdir>/<stem>.{7z,map}` from the highest-priority layer in `layers`.
#[cfg(test)]
pub(in crate::frontend::map_view) fn read_map_or_7z_ci_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    subdir: &str,
    stem: &str,
) -> Option<Vec<u8>> {
    read_map_or_7z_ci_layered_arc(layers, subdir, stem).map(|(_, _, _, arc)| arc.to_vec())
}

