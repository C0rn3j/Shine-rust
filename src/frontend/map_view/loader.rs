use std::collections::HashMap;
use std::os::raw::c_int;
use std::path::{Path, PathBuf};

use crate::renderer::formats::effector::{parse_ui_effector_body, EffectorScriptIndex};
use crate::renderer::formats::lightmap::{self, SIDE as LIGHTMAP_SIDE};
use crate::renderer::formats::resource::{
    additive_wall_sequence, cutout_wall_script, direct_wall_texture_name,
    environment_wall_script, first_frame_environment_wall_sequence, first_frame_wall_sequence,
    flare_wall_script_base, invisible_clip_wall_script, layered_wreck_wall_script,
    lightflow_wall_preview, lava_wall_preview,
    lighting_n10_layers, lighting_n11_script, normalize_archive_texture_name,
    parse_orient_table, parse_poly_blend_spec, parse_sun_flares, parse_tree_spec,
    single_layer_additive_tcmod, surface_detail_texture,
    translucent_glass_wall_script, wall_effect_spec, wall_script_texture,
    wall_texture_sequence, fallback_wall_script_texture, FallbackWallBlend,
    OrientBasis, PolyBlendSpec, ShaderColorMode, ShaderWave, TexCoordMod, TexGenMode,
    WallEffectBlend,
};
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::{LitGeometry, Vertex};

use super::gl::*;
use super::types::*;
use super::*;

/// Find `<map_name>.slv` case-insensitively inside `maps_dir`.
pub fn find_map_file_ci(maps_dir: &Path, map_name: &str) -> Option<PathBuf> {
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
        .and_then(|e| e.get("sv_gravity"))
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .unwrap_or(800.0)
}

#[derive(Clone, Copy, Debug)]
pub(super) struct MovementSettings {
    pub(super) player_speed: f32,
    pub(super) max_speed: f32,
    pub(super) max_air_speed: f32,
    pub(super) acceleration: f32,
    pub(super) air_acceleration: f32,
    pub(super) friction: f32,
    pub(super) stop_speed: f32,
    pub(super) jump_speed: f32,
}

impl MovementSettings {
    pub(super) fn from_worldspawn(entities: &[ParsedEntity<'_>]) -> Self {
        let world = entities.iter().find(|e|
            e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("worldspawn")));
        let value = |key: &str, default| world.and_then(|e| e.get(key))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default);
        Self {
            player_speed: value("sv_speed", 320.0),
            max_speed: value("pl_maxspeed", 320.0),
            max_air_speed: value("pl_maxairspeed", 320.0),
            acceleration: value("pl_accelerate", 10.0),
            air_acceleration: value("pl_airaccelerate", 2.0),
            friction: value("pl_friction", 6.0),
            stop_speed: value("pl_stopspeed", 100.0),
            jump_speed: value("pl_jump_speed", 300.0),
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
    mut trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) -> bool {
    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| a[i] * b[i]).sum()
    }
    fn clip(v: [f32; 3], n: [f32; 3]) -> [f32; 3] {
        let d = dot(v, n);
        if d < 0.0 { std::array::from_fn(|i| v[i] - d * 1.001 * n[i]) } else { v }
    }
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
    blocked
}

// Candidate transcription of PlayerStepSlideMove (1011f300), including its
// point-at-raised-position test and all-solid fallback. Trace validity and
// collision callbacks remain the caller's responsibility.
pub(super) fn step_slide_candidate(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>,
    mut trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) {
    let start = *position;
    let original_velocity = *velocity;
    if !slide_move_candidate(position, velocity, dt, gravity, ground_plane, &mut trace) {
        return;
    }
    let down = [start[0], start[1], start[2] - 18.0];
    let ground = trace(start, down);
    if velocity[2] > 0.0 && (ground.fraction == 1.0 || ground.normal[2] < 0.7) {
        return;
    }
    let raised = [start[0], start[1], start[2] + 18.0];
    if trace(raised, raised).all_solid { return; }
    let unstepped = *position;
    *position = raised;
    *velocity = original_velocity;
    slide_move_candidate(position, velocity, dt, gravity, ground_plane, &mut trace);
    let down = [position[0], position[1], position[2] - 18.0];
    let mut hit = trace(*position, down);
    if hit.all_solid {
        let distance = (0..3).map(|i| (position[i] - raised[i]).powi(2)).sum::<f32>().sqrt();
        if distance < 1.0 {
            *position = unstepped;
        } else {
            *position = std::array::from_fn(|i| (raised[i] + position[i]) * 0.5);
            let down = [position[0], position[1], position[2] - 18.0];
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
            let next = e.get("target").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
            let wait = e.get("wait").and_then(|s| s.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
            let teleport = e.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).is_some_and(|f| f & 1 != 0);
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
            let speed = door.get("speed").and_then(|s| s.parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(100.0);
            let spawnflags = door.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
            lifts.push((model, Lift {
                targetname: door.get("targetname").map(|s| s.to_ascii_lowercase()),
                target: door.get("target").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()),
                spawnflags,
                first_node: sub.source_words[0],
                initial_bounds_min: sub.bounds_min,
                bounds_min,
                bounds_max,
                trigger_min: bounds_min,
                trigger_max: bounds_max,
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
        let automatic = !is_button && door.get("targetname").is_none();
        let (trigger_min, trigger_max) = if is_button {
            // Driven by EffectTrigger / damage_button_ray instead of an auto-door box.
            ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3])
        } else if automatic {
            (std::array::from_fn(|i| sub.bounds_min[i] - if i < 2 { 60.0 } else { 0.0 }),
             std::array::from_fn(|i| sub.bounds_max[i] + if i < 2 { 60.0 } else { 0.0 }))
        } else {
            let name = door.get("targetname").unwrap();
            // Triggered via `trigger_targets` (e.g. `func_button`, `trigger_once`, `trigger_relay`) when no `trigger_multiple` matches.
            entities.iter()
                .find(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("trigger_multiple"))
                    && e.get("target").is_some_and(|s| s.eq_ignore_ascii_case(name)))
                .and_then(|trigger| resolve_entity_bounds(trigger, submodels))
                .unwrap_or(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]))
        };
        // InitializeButtonEntityOnSpawn (0x1006d1c0) defaults: lip=4.0, speed=40.0, no default MGM door sounds.
        let lip = door.get("lip").and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite()).unwrap_or(if is_button { 4.0 } else { 8.0 });
        let speed = door.get("speed").and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(if is_plat { 200.0 } else if is_button { 40.0 } else { 100.0 });
        let height_override = is_plat.then(|| {
            door.get("height").and_then(|s| s.trim().parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0)
        }).flatten();
        // OG InitializeButtonEntityOnSpawn (0x1006d1c0) computes travel distance directly from
        // the inflated inline-model bounds (aMaxs - aMins) - lip.
        let inflate_trim = if is_button { 0.0 } else { 2.0 };
        let distance = height_override.unwrap_or_else(|| {
            (0..3).map(|i|
                direction[i].abs() * (sub.bounds_max[i] - sub.bounds_min[i] - inflate_trim)
            ).sum::<f32>() - lip
        });
        if !distance.is_finite() || distance <= 0.0 { continue; }
        let spawnflags = door.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
        lifts.push((model, Lift {
            targetname: (!is_button).then(|| door.get("targetname").map(|s| s.to_ascii_lowercase())).flatten(),
            target: door.get("target").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()),
            spawnflags,
            first_node: sub.source_words[0], initial_bounds_min: sub.bounds_min, bounds_min: sub.bounds_min,
            bounds_max: sub.bounds_max, trigger_min, trigger_max,
            distance, direction, automatic, speed, offset: 0.0, phase: LiftPhase::Bottom,
            sounds: parse_mover_sounds(door, !is_button),
            waypoints: Vec::new(),
            waypoint_idx: 0,
            waypoint_wait: 0.0,
            portal_areas: None,
            portal_open: is_door && (spawnflags & 1 != 0),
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
        let flags = ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
        let direction = if flags & 2 != 0 { -1.0 } else { 1.0 };
        let axis = if is_rot_door {
            // InitializeRotDoorEntityOnSpawn (0x10071df0): 0x40 = X-axis, 0x80 = Y-axis, default Z-axis.
            if flags & 0x40 != 0 { [direction, 0.0, 0.0] }
            else if flags & 0x80 != 0 { [0.0, direction, 0.0] }
            else { [0.0, 0.0, direction] }
        } else {
            // 0x10071620 selects roll (4 -> +X), pitch (8 -> +Y, per 0x10148e70), otherwise yaw (+Z); 2 reverses.
            if flags & 4 != 0 { [direction, 0.0, 0.0] }
            else if flags & 8 != 0 { [0.0, direction, 0.0] }
            else { [0.0, 0.0, direction] }
        };
        let speed = ent.get("speed").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s != 0.0).unwrap_or(100.0);
        let damage = ent.get("dmg").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite()).map(|v| if v == 0.0 { if is_rot_door { 3 } else { 2 } } else { v.clamp(0.0, 10000.0) as i32 })
            .unwrap_or(if is_rot_door { 3 } else { 2 });
        let sub = &submodels[model];
        if is_rot_door {
            let distance = ent.get("distance").and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v != 0.0).unwrap_or(90.0);
            let wait = ent.get("wait").and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(2.0);
            let start_open = flags & 1 != 0;
            let trigger_min = std::array::from_fn(|i| sub.bounds_min[i] - if i < 2 { 60.0 } else { 0.0 });
            let trigger_max = std::array::from_fn(|i| sub.bounds_max[i] + if i < 2 { 60.0 } else { 0.0 });
            return Some((model, RotatingBrush {
                targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
                origin,
                axis,
                speed,
                starts_on: start_open,
                active: start_open,
                base_angle: 0.0,
                changed_at: 0.0,
                damage,
                first_node: sub.source_words[0],
                bounds_min: sub.bounds_min,
                bounds_max: sub.bounds_max,
                // InitializeRotDoorEntityOnSpawn (0x10071df0) does NOT apply g_usedefaultMGMsounds;
                // only InitializeDoorEntityOnSpawn (0x1006f970, func_door) does.
                sounds: parse_mover_sounds(&ent, false),
                door_target_angle: Some(distance),
                door_wait: wait,
                door_phase: if start_open { LiftPhase::Waiting(wait) } else { LiftPhase::Bottom },
                door_angle: if start_open { distance } else { 0.0 },
                door_automatic: ent.get("targetname").is_none(),
                trigger_min,
                trigger_max,
                portal_areas: None,
                portal_open: start_open,
            }));
        }
        let starts_on = flags & 1 != 0;
        Some((model, RotatingBrush {
            targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
            origin, axis, speed, starts_on, active: starts_on,
            base_angle: 0.0, changed_at: 0.0, damage,
            first_node: sub.source_words[0], bounds_min: sub.bounds_min, bounds_max: sub.bounds_max,
            sounds: parse_mover_sounds(&ent, false),
            door_target_angle: None,
            door_wait: 0.0,
            door_phase: LiftPhase::Bottom,
            door_angle: 0.0,
            door_automatic: false,
            trigger_min: [0.0; 3],
            trigger_max: [0.0; 3],
            portal_areas: None,
            portal_open: false,
        }))
    }).collect()
}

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
            .unwrap_or_else(|| {
                let yaw = ent
                    .get("angle")
                    .and_then(|s| s.trim().parse::<f32>().ok())
                    .filter(|v| v.is_finite())
                    .unwrap_or(0.0);
                [0.0, yaw, 0.0]
            });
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

pub(super) fn fallback_script_texture(tokens: &[String]) -> Option<(Vec<u8>, SurfaceBlend)> {
    let (name, blend) = fallback_wall_script_texture(tokens)?;
    Some((name, match blend {
        FallbackWallBlend::Opaque => SurfaceBlend::Opaque,
        FallbackWallBlend::Alpha(alpha) => SurfaceBlend::Alpha(alpha),
        FallbackWallBlend::Additive => SurfaceBlend::Additive,
        FallbackWallBlend::AdditiveAlpha => SurfaceBlend::AdditiveAlpha,
    }))
}

// The material gate is deliberately exact: unknown modifiers use fallback.
pub(super) fn purple_floor_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", "nospots", ")", "layer", "0", "(", "map", "=",
        "test/purplegradient05", "procedure", "=", "hellfire05", ")"])
}

pub(super) fn blue_ctf_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=",
        "test/bluegradient1", "procedure", "=", "ctf_base", ")"])
}

pub(super) fn red_ctf_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=",
        "test/redgradient1", "procedure", "=", "ctf_base", ")"])
}

pub(super) fn upload_ctf_fire(data_dir: &Path, palette_name: &[u8]) -> Option<(u32, crate::renderer::fire::DeskFire, u32)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, palette_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let script = std::fs::read(find_relative_file_ci(data_dir, &["Effectors", "basic", "spark_procedures.ses"])?).ok()?;
    let mut fire = crate::renderer::fire::DeskFire::from_ctf_script(&script, source.indexed?.palette).ok()?;
    let pixels = fire.advance(0);
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, fire, 0))
}

pub(super) fn upload_purple_floor(data_dir: &Path) -> Option<(u32, crate::renderer::fire::PurpleFloorFire)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, b"test/purplegradient05", 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let path = find_relative_file_ci(data_dir, &["Effectors", "basic", "spark_procedures.ses"])?;
    let script = std::fs::read(path).ok()?;
    let mut fire = crate::renderer::fire::PurpleFloorFire::from_script(&script, source.indexed?.palette)?;
    let pixels = fire.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, fire))
}

pub(super) fn upload_spark_procedure(
    data_dir: &Path,
    tex_name: &[u8],
    proc_name: &str,
) -> Option<(u32, crate::renderer::fire::GenericSparkFire)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, tex_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let path = find_relative_file_ci(data_dir, &["Effectors", "basic", "spark_procedures.ses"])?;
    let script = std::fs::read(path).ok()?;
    let mut fire = crate::renderer::fire::GenericSparkFire::from_named_script(
        &script, proc_name, source.indexed?.palette)?;
    let w = fire.width() as c_int;
    let h = fire.height() as c_int;
    let pixels = fire.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, w, h, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, fire))
}

pub(super) fn upload_water_procedure(
    data_dir: &Path,
    tex_name: &[u8],
    proc_name: &str,
) -> Option<(u32, crate::renderer::water::WaterProcedure)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, tex_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let lower = proc_name.to_ascii_lowercase();
    let candidates: Vec<String> = if lower.contains("::") {
        vec![lower]
    } else {
        vec![format!("water::{lower}"), format!("waterphong::{lower}")]
    };
    let mut water = None;
    'outer: for script_name in ["special_procedures.ses", "liquid_procedures.ses", "liquid_procedures_bump.ses"] {
        let Some(path) = find_relative_file_ci(data_dir, &["Effectors", "basic", script_name]) else {
            continue;
        };
        let Ok(script) = std::fs::read(path) else {
            continue;
        };
        for cand in &candidates {
            if let Some(inst) = crate::renderer::water::WaterProcedure::from_named_script(
                &script, cand, source.width, source.height, &source.pixels,
            ) {
                water = Some(inst);
                break 'outer;
            }
        }
    }
    let mut water = water?;
    let w = water.width() as c_int;
    let h = water.height() as c_int;
    let pixels = water.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, w, h, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, water))
}

pub(super) fn generic_spark_proc_spec(tokens: &[String]) -> Option<(Vec<u8>, &'static str)> {
    let map_tex = tokens
        .windows(3)
        .find(|w| w[0] == "map" && w[1] == "=")
        .and_then(|w| normalize_archive_texture_name(w[2].as_bytes()));
    for w in tokens.windows(3) {
        if w[0] == "procedure" && w[1] == "=" {
            let (default_tex, proc_name): (&[u8], &'static str) = match w[2].as_str() {
                "monitornoise" => (b"test/graygradient", "sparks::monitornoise"),
                "hellfire01" => (b"test/firegradient01", "sparks::hellfire01"),
                "hellfire02" => (b"test/firegradient02", "sparks::hellfire02"),
                "hellfire03" => (b"test/firegradient03", "sparks::hellfire03"),
                "hellfire04" => (b"test/firegradient04", "sparks::hellfire04"),
                "hellfire06" => (b"test/firegradient06", "sparks::hellfire06"),
                "hellfire07" => (b"test/firegradient07", "sparks::hellfire07"),
                "hellfire08" => (b"test/firegradient08", "sparks::hellfire08"),
                "hellfire09" => (b"test/firegradient09", "sparks::hellfire09"),
                "hellfire10" => (b"test/firegradient10", "sparks::hellfire10"),
                "hellfire11" => (b"test/firegradient11", "sparks::hellfire11"),
                "hellfire12" => (b"test/firegradient12", "sparks::hellfire12"),
                "hellfire13" => (b"test/firegradient13", "sparks::hellfire13"),
                "hellrising01" => (b"test/hellredgradient02", "sparks::hellrising01"),
                "hellslime01" => (b"test/slimegradient01", "sparks::hellslime01"),
                "helllightning01" => (b"test/hellbluegradient01", "sparks::helllightning01"),
                "lightningblue256_01" => (b"test/hellbluegradient01", "sparks::lightningblue256_01"),
                "lightningblue256_02" => (b"test/hellbluegradient01", "sparks::lightningblue256_02"),
                _ => return None,
            };
            return Some((map_tex.unwrap_or_else(|| default_tex.to_vec()), proc_name));
        }
    }
    None
}

pub(super) fn water_proc_spec(tokens: &[String]) -> Option<(Vec<u8>, &'static str)> {
    let mut current_map: Option<Vec<u8>> = None;
    for w in tokens.windows(3) {
        if w[0] == "map" && w[1] == "=" {
            if w[2] != "$lightmap" {
                if let Some(tex) = normalize_archive_texture_name(w[2].as_bytes()) {
                    current_map = Some(tex);
                }
            }
        } else if w[0] == "procedure" && w[1] == "=" {
            let proc_name: &'static str = match w[2].as_str() {
                "pacific01" => "water::pacific01",
                "pacific02" => "water::pacific02",
                "lightrain01" => "water::lightrain01",
                "heavyrain01" => "water::heavyrain01",
                "proforpool01" => "water::proforpool01",
                "swamp01" => "water::swamp01",
                "noisy01" => "water::noisy01",
                "noisy02" => "water::noisy02",
                "lava01" => "water::lava01",
                "pattern01" => "water::pattern01",
                "pacific01_bump" => "waterphong::pacific01_bump",
                "pacific02_bump" => "waterphong::pacific02_bump",
                "lightrain01_bump" => "waterphong::lightrain01_bump",
                "heavyrain01_bump" => "waterphong::heavyrain01_bump",
                "swamp01_bump" => "waterphong::swamp01_bump",
                "noisy01_bump" => "waterphong::noisy01_bump",
                "noisy02_bump" => "waterphong::noisy02_bump",
                _ => continue,
            };
            if let Some(map_tex) = current_map {
                return Some((map_tex, proc_name));
            }
        }
    }
    None
}

pub(super) fn upload_lava(data_dir: &Path) -> Option<(u32, crate::renderer::lava::LavaPreview)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, b"liquids/lava01", 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let script = std::fs::read(find_relative_file_ci(data_dir, &["Effectors", "basic", "liquid_procedures.ses"])?).ok()?;
    let mut lava = crate::renderer::lava::LavaPreview::from_script(
        &script, source.width, source.height, &source.pixels)?;
    let pixels = lava.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, lava))
}

pub(super) fn is_editor_utility_texture(name: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(name) else {
        return false;
    };
    let trimmed = s.trim_end_matches('\0').trim();
    matches!(
        trimmed.to_ascii_uppercase().as_str(),
        "T00/CLIP"
            | "T00/TRIGGER"
            | "T00/ORIGIN"
            | "T00/CLGAUGE"
            | "T00/HINT"
            | "T00/SKIP"
            | "T00/PORTAL"
    )
}

pub(super) fn pickup_spec_for_classname(classname: &str) -> Option<(&'static str, PickupKind)> {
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
        "item_medipack" => Some(("level/medipack.smd", PickupKind::Medipack)),
        _ => None,
    }
}

pub(super) fn find_relative_file_ci(root: &Path, rel_parts: &[&str]) -> Option<PathBuf> {
    let mut cur = root.to_path_buf();
    for part in rel_parts {
        let direct = cur.join(part);
        if direct.exists() {
            cur = direct;
            continue;
        }
        let entries = std::fs::read_dir(&cur).ok()?;
        let mut matched = None;
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part) {
                matched = Some(entry.path());
                break;
            }
        }
        cur = matched?;
    }
    cur.is_file().then_some(cur)
}

pub(super) fn resolve_smd_texture_name(
    effector_name: &[u8],
    scripts: Option<&EffectorScriptIndex>,
) -> Option<Vec<u8>> {
    if effector_name.is_empty() {
        return None;
    }
    if let Some(tokens) = scripts.and_then(|idx| {
        std::str::from_utf8(effector_name).ok().and_then(|s| idx.get(s))
    }) {
        if let Some((tex, _)) = fallback_script_texture(tokens) {
            return Some(tex);
        }
    }
    normalize_archive_texture_name(effector_name)
}

/// Returns `true` if the effector script specifies `RgbGen = LightingDiffuse` or
/// `DynLightingDiffuse` on any layer, matching `RendOGL` `RenderSortedSurfaceRange`
/// (`0x200747d0` flag `0x8000000`) and `GenerateShaderStageVertexColors` (`0x2004a2d0`
/// default `rgb_gen_mode == 0` -> `0xffffffff`).
pub(super) fn effector_uses_lighting_diffuse(
    effector_name: &[u8],
    scripts: Option<&EffectorScriptIndex>,
) -> bool {
    let Some(tokens) = scripts.and_then(|idx| {
        std::str::from_utf8(effector_name).ok().and_then(|s| idx.get(s))
    }) else {
        return false;
    };
    let mut i = 0;
    while i + 2 < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("rgbgen")
            && tokens[i + 1] == "="
            && (tokens[i + 2].eq_ignore_ascii_case("lightingdiffuse")
                || tokens[i + 2].eq_ignore_ascii_case("dynlightingdiffuse"))
        {
            return true;
        }
        i += 1;
    }
    false
}

// Player materials are named <model>_<skin>0; model names can contain underscores.
// Only select an actual scripted team material, so custom models keep their default.
pub(super) fn player_team_texture_name(
    default_effector: &[u8],
    team_game: bool,
    team: Option<&[u8]>,
    scripts: Option<&EffectorScriptIndex>,
) -> Option<Vec<u8>> {
    let color = match (team_game, team) {
        (true, Some(b"1")) => "blue",
        (true, Some(b"2")) => "red",
        _ => return None,
    };
    let default = std::str::from_utf8(default_effector).ok()?;
    let (model, _) = default.rsplit_once('_')?;
    let candidate = format!("{model}_{color}0");
    let tokens = scripts?.get(&candidate)?;
    fallback_script_texture(tokens).map(|(texture, _)| texture)
}

pub(super) fn classify_material(
    name: &[u8],
    flags: u32,
    scripts: Option<&EffectorScriptIndex>,
) -> Option<(Vec<u8>, SurfaceBlend)> {
    if (flags & SURF_NODRAW) != 0 || is_editor_utility_texture(name) {
        return None;
    }
    let script = scripts.and_then(|idx| {
        std::str::from_utf8(name).ok().and_then(|s| idx.get(s))
    });
    if let Some(tokens) = script {
        if flags & 4 == 0 && invisible_clip_wall_script(tokens) {
            return None;
        }
        if let Some(layers) = lighting_n10_layers(tokens) {
            if let Some(first) = layers.into_iter().next() {
                return Some((first.name, SurfaceBlend::Additive));
            }
        }
        if let Some((tex, _, _, _)) = lighting_n11_script(tokens) {
            return Some((tex, SurfaceBlend::Opaque));
        }
        if let Some(wreck) = layered_wreck_wall_script(tokens) {
            return Some((wreck.base_name, SurfaceBlend::Opaque));
        }
        if let Some(tex) = wall_script_texture(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some((tex, _)) = environment_wall_script(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some(tex) = cutout_wall_script(tokens) {
            return Some((tex.name, SurfaceBlend::Cutout));
        }
        if let Some((tex, alpha)) = translucent_glass_wall_script(tokens) {
            return Some((tex, SurfaceBlend::Alpha(alpha)));
        }
        if let Some((tex, decay)) = lightflow_wall_preview(tokens) {
            return Some((tex, SurfaceBlend::VertDecay(decay)));
        }
        if let Some((tex, tint)) = lava_wall_preview(tokens) {
            return Some((tex, SurfaceBlend::Alpha(tint[3])));
        }
        if let Some(tex) = flare_wall_script_base(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some(tex) = first_frame_wall_sequence(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some((tex, _)) = first_frame_environment_wall_sequence(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some((frames, _)) = additive_wall_sequence(tokens) {
            if let Some(first) = frames.into_iter().next() {
                return Some((first, SurfaceBlend::Additive));
            }
        }
        if let Some(spec) = wall_effect_spec(tokens) {
            let blend = match spec.blend {
                WallEffectBlend::Opaque => SurfaceBlend::Opaque,
                WallEffectBlend::Alpha(a) => SurfaceBlend::Alpha(a),
                WallEffectBlend::Additive => SurfaceBlend::Additive,
                WallEffectBlend::AdditiveAlpha => SurfaceBlend::AdditiveAlpha,
                WallEffectBlend::VertDecay(d) => SurfaceBlend::VertDecay(d),
            };
            return Some((spec.base_name, blend));
        }
        if let Some(fallback) = fallback_script_texture(tokens) {
            return Some(fallback);
        }
    }
    direct_wall_texture_name(name, flags, script.is_some())
        .map(|tex| (tex, SurfaceBlend::Opaque))
}

// Only suppress lighting for script forms whose base-layer interpretation is
// already recognized. Unknown fallback scripts retain the previous behavior.
pub(super) fn recognized_wall_uses_lightmap(tokens: &[String]) -> Option<bool> {
    if lighting_n10_layers(tokens).is_some() || lighting_n11_script(tokens).is_some() {
        return Some(false);
    }
    wall_script_texture(tokens)
        .or_else(|| layered_wreck_wall_script(tokens).map(|w| crate::renderer::formats::resource::WallScriptTexture {
            name: w.base_name,
            use_lightmap: w.use_lightmap,
        }))
        .or_else(|| environment_wall_script(tokens).map(|(base, _)| base))
        .or_else(|| cutout_wall_script(tokens))
        .or_else(|| flare_wall_script_base(tokens))
        .or_else(|| first_frame_wall_sequence(tokens))
        .or_else(|| first_frame_environment_wall_sequence(tokens).map(|(base, _)| base))
        .or_else(|| wall_effect_spec(tokens).map(|w| crate::renderer::formats::resource::WallScriptTexture {
            name: w.base_name,
            use_lightmap: w.use_lightmap,
        }))
        .map(|base| base.use_lightmap)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParsedFlareSpec {
    pub(super) texture: Vec<u8>,
    pub(super) scale: f32,
    pub(super) color: [f32; 3],
    pub(super) offset: f32,
    pub(super) emit_point: bool,
    pub(super) light_style: Option<i32>,
    pub(super) no_break: bool,
}

pub(super) fn parse_flare_block(tokens: &[String]) -> Option<&[String]> {
    let start = tokens.windows(2).position(|w| w == ["flare", "("])?;
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(start + 1) {
        match tok.as_str() {
            "(" => depth += 1,
            ")" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&tokens[start + 2..idx]);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn parse_surface_flare(tokens: &[String], scripts: &EffectorScriptIndex) -> Option<ParsedFlareSpec> {
    let block = parse_flare_block(tokens)?;
    let mut flare_name: Option<&str> = None;
    let mut base_color: Option<[f32; 3]> = None;
    let mut color_scale = 1.0f32;
    let mut offset = 0.0f32;
    let mut emit_point = false;
    let mut light_style = None;
    let mut no_break = false;

    let mut i = 0usize;
    while i < block.len() {
        match block[i].as_str() {
            "flare" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    flare_name = block.get(i + 2).map(String::as_str);
                    i += 3;
                    continue;
                }
            }
            "rgbstyle" => {
                let mode = block.get(i + 1).map(String::as_str).unwrap_or("");
                if mode == "fixed" {
                    if block.get(i + 2).map(String::as_str) == Some("(")
                        && block.get(i + 7).map(String::as_str) == Some(")")
                    {
                        let r = block[i + 3].parse::<f32>().ok()?;
                        let g = block[i + 4].parse::<f32>().ok()?;
                        let b = block[i + 5].parse::<f32>().ok()?;
                        let a = block[i + 6].parse::<f32>().ok()?;
                        if !(0.0..=1.0).contains(&r)
                            || !(0.0..=1.0).contains(&g)
                            || !(0.0..=1.0).contains(&b)
                            || !(0.0..=1.0).contains(&a)
                        {
                            return None;
                        }
                        base_color = Some([r * a, g * a, b * a]);
                        i += 8;
                        continue;
                    }
                    return None;
                } else if mode == "identity" {
                    base_color = Some([1.0, 1.0, 1.0]);
                    i += 2;
                    continue;
                } else if mode == "lightstyle" {
                    let style = block.get(i + 2).and_then(|s| s.parse::<i32>().ok());
                    light_style = style;
                    base_color = Some([1.0, 1.0, 1.0]);
                    i += if style.is_some() { 3 } else { 2 };
                    continue;
                }
            }
            "colorscale" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    let val = block.get(i + 2)?.parse::<f32>().ok()?;
                    if !(0.0..=4.0).contains(&val) {
                        return None;
                    }
                    color_scale = val;
                    i += 3;
                    continue;
                }
            }
            "offset" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    let val = block.get(i + 2)?.parse::<f32>().ok()?;
                    if !val.is_finite() {
                        return None;
                    }
                    offset = val;
                    i += 3;
                    continue;
                }
            }
            "emittype" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    if block.get(i + 2).map(String::as_str) == Some("point") {
                        emit_point = true;
                    }
                    i += 3;
                    continue;
                }
            }
            "nobreak" => {
                no_break = true;
            }
            _ => {}
        }
        i += 1;
    }

    let name = flare_name?;
    let effect = scripts.get(name)?;
    if !effect.windows(2).any(|w| w == ["clienteffect", "polyblend"]) {
        return None;
    }
    let mut flare_map: Option<&str> = None;
    let mut scale = 1.0f32;
    let mut k = 0usize;
    while k < effect.len() {
        if effect[k] == "map" && effect.get(k + 1).map(String::as_str) == Some("=") {
            if let Some(m) = effect.get(k + 2) {
                flare_map = Some(m.as_str());
            }
            k += 3;
            continue;
        }
        if effect[k] == "scale" && effect.get(k + 1).map(String::as_str) == Some("=") {
            if let Some(val) = effect.get(k + 2).and_then(|s| s.parse::<f32>().ok()) {
                if val.is_finite() {
                    scale = val;
                }
            }
            k += 3;
            continue;
        }
        k += 1;
    }
    let texture = normalize_archive_texture_name(flare_map?.as_bytes())?;
    let mut color = base_color?;
    for c in &mut color {
        *c *= color_scale;
    }
    Some(ParsedFlareSpec { texture, scale, color, offset, emit_point, light_style, no_break })
}

// Approximate the shipped fixed-color N06/N07 coronas, not the general
// PolyBlend evaluator or its line-of-sight trace.
#[cfg(test)]
pub(super) fn fixed_corona_color(tokens: &[String], scripts: &EffectorScriptIndex) -> Option<[f32; 3]> {
    flare_wall_script_base(tokens)?;
    parse_surface_flare(tokens, scripts).map(|spec| spec.color)
}

pub(super) fn corona_geometry(vertices: &[Vertex]) -> Option<([f32; 3], [f32; 3], f32)> {
    if vertices.is_empty() { return None; }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut nsum = [0.0f32; 3];
    for vertex in vertices {
        for axis in 0..3 {
            let value = vertex.position[axis];
            if !value.is_finite() { return None; }
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
            if vertex.normal[axis].is_finite() {
                nsum[axis] += vertex.normal[axis];
            }
        }
    }
    let center = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
    let extent = (0..3).map(|i| max[i] - min[i]).fold(0.0f32, f32::max);
    if !(1.0..=256.0).contains(&extent) || !center.iter().all(|v| v.is_finite()) { return None; }
    let nlen = (nsum[0] * nsum[0] + nsum[1] * nsum[1] + nsum[2] * nsum[2]).sqrt();
    let normal = if nlen > 1e-4 {
        [nsum[0] / nlen, nsum[1] / nlen, nsum[2] / nlen]
    } else {
        [0.0, 0.0, 1.0]
    };
    Some((center, normal, (extent * 0.75).clamp(8.0, 96.0)))
}

pub(super) fn parse_light_styles(entities: &[ParsedEntity<'_>]) -> Vec<LightStyleState> {
    let mut named_styles: HashMap<String, i32> = HashMap::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.to_ascii_lowercase().starts_with("light") { continue; }
        let Some(targetname) = ent.get("targetname") else { continue };
        let Some(style_index) = ent.get("style")
            .or_else(|| ent.get("lightstyle"))
            .and_then(|s| s.trim().parse::<i32>().ok())
            .filter(|&s| s >= 32)
        else { continue };
        named_styles.insert(targetname.to_ascii_lowercase(), style_index);
    }

    let mut styles = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.to_ascii_lowercase().starts_with("light") { continue; }
        let style_index = ent.get("style")
            .or_else(|| ent.get("lightstyle"))
            .and_then(|s| s.trim().parse::<i32>().ok())
            .filter(|&s| s >= 32)
            .or_else(|| {
                ent.get("lightstylename")
                    .and_then(|name| named_styles.get(&name.to_ascii_lowercase()).copied())
            });
        let Some(style_index) = style_index else { continue };
        let spawnflags = ent.get("spawnflags")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let targetname = ent.get("targetname").map(|s| s.to_ascii_lowercase());
        styles.push(LightStyleState {
            style_index,
            targetname,
            on: (spawnflags & 1) == 0,
        });
    }
    styles
}

/// A shot-out lamp goes dark instantly and stays out until the break window ends.
pub(super) fn flare_fade_factor(fade_start: f32, fade_end: f32, time_sec: f32) -> f32 {
    if fade_start == 0.0 || time_sec < fade_start || fade_end <= time_sec {
        1.0
    } else {
        0.0
    }
}

pub(super) fn light_style_rgb(
    light_styles: &[LightStyleState],
    break_scale: &HashMap<i32, f32>,
    style_index: i32,
    enabled: bool,
) -> [f32; 3] {
    if !enabled {
        return [0.0, 0.0, 0.0];
    }
    let mut scale = if !(32..128).contains(&style_index) {
        light_styles
            .iter()
            .find(|s| s.style_index == style_index)
            .map_or(1.0, |s| if s.on { 1.0 } else { 0.0 })
    } else if light_styles.iter().find(|s| s.style_index == style_index).is_some_and(|s| s.on) {
        1.0
    } else {
        0.0
    };
    if let Some(&f) = break_scale.get(&style_index) {
        scale *= f;
    }
    [scale, scale, scale]
}

pub(super) fn normalize_speaker_sound(raw: &str) -> Option<String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() { return None; }
    let rel = trimmed.strip_prefix("Sounds/").or_else(|| trimmed.strip_prefix("sounds/")).unwrap_or(&trimmed);
    let mut out = rel.to_string();
    if !out.rsplit('/').next().is_some_and(|name| name.contains('.')) {
        out.push_str(".wav");
    }
    Some(out)
}

pub(super) type SpeakerSoundEvent = (String, f32, Option<[f32; 3]>);
pub(super) type RotatorSoundEvent = (String, [f32; 3]);

pub(super) fn step_target_speaker_list(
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
            if gain > 0.01 {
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
                spk.rng = spk.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let r = (((spk.rng >> 16) & 0x7fff) as f32 / 32767.0) * total_w;
                let mut chosen = 0usize;
                for (i, &weight) in weights[..count].iter().enumerate() {
                    chosen = i;
                    if r <= weight { break; }
                }
                spk.last_index = Some(chosen);
                if gain > 0.01 {
                    one_shots.push((spk.noises[chosen].clone(), gain, pos));
                }
                spk.rng = spk.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let r2 = ((spk.rng >> 16) & 0x7fff) as f32 / 32767.0;
                spk.next_play_time = spk.tradius + r2 * spk.randomwait;
            }
        }
    }
    (one_shots, active_loops)
}

pub(super) fn parse_target_speakers(entities: &[ParsedEntity<'_>]) -> Vec<TargetSpeaker> {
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
        let mut volume = ent.get("volume").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite()).unwrap_or(1.0);
        if volume <= 0.0 { volume = 1.0; }
        if volume > 1.0 { volume *= 0.00390625; }
        let volume = (volume.clamp(0.0, 1.0)) * 0.5;
        let raw_atten = ent.get("attenuation").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite()).unwrap_or(0.0);
        let attenuation = if raw_atten == 0.0 { 1.0 } else if raw_atten == -1.0 { 0.0 } else { raw_atten.max(0.0) };
        let tradius = ent.get("tradius").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(10.0);
        let randomwait = ent.get("randomwait").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(0.0);
        let spawnflags = ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
        let mut rng = 0x51a7_3c1du32.wrapping_add((idx as u32 + 1).wrapping_mul(2_654_435_761));
        let mut next_f32 = || {
            rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((rng >> 16) & 0x7fff) as f32 / 32767.0
        };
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
        });
    }
    speakers
}

pub(super) fn parse_breakables(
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
        let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else { continue };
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

pub(super) fn parse_teleporter_effects(entities: &[ParsedEntity<'_>]) -> Vec<[f32; 3]> {
    let mut origins = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("client_effect") { continue; }
        let Some(clefname) = ent.get("clefname") else { continue };
        if !clefname.eq_ignore_ascii_case("teleporter") { continue; }
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        origins.push(origin);
    }
    origins
}

pub(super) fn parse_client_effect_sprays(
    entities: &[ParsedEntity<'_>],
    scripts: Option<&EffectorScriptIndex>,
) -> Vec<ParticleSprayInstance> {
    let Some(scripts) = scripts else { return Vec::new(); };
    let mut sprays = Vec::new();
    for (i, ent) in entities.iter().enumerate() {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("client_effect")
            && !classname.eq_ignore_ascii_case("map_effect")
        {
            continue;
        }
        let Some(clefname) = ent.get("clefname") else { continue };
        if clefname.eq_ignore_ascii_case("teleporter") { continue; }
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        let yaw_deg = ent.get("angle")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .or_else(|| ent.get("angles").and_then(parse_vec3).map(|a| a[1]))
            .unwrap_or(0.0);
        let Some(tokens) = scripts.get(clefname) else { continue };
        let Some(config) = parse_particle_spray_config(tokens) else { continue };
        sprays.push(ParticleSprayInstance::new(
            origin,
            yaw_deg,
            config,
            0x51f2_3a4bu32.wrapping_add(i as u32 + 1),
        ));
    }
    sprays
}

pub(super) fn parse_map_effect_flares<F>(
    entities: &[ParsedEntity<'_>],
    scripts: Option<&EffectorScriptIndex>,
    texture_cache: &mut HashMap<Vec<u8>, u32>,
    owned_textures: &mut Vec<u32>,
    mut upload_texture: F,
) -> Vec<SurfaceFlare>
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    let Some(scripts) = scripts else { return Vec::new(); };
    let mut flares = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("map_effect") { continue };
        let Some(clefname) = ent.get("clefname") else { continue };
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        let Some(tokens) = scripts.get(clefname) else { continue };
        let Some(spec) = parse_surface_flare(tokens, scripts) else { continue };
        let key = spec.texture.to_ascii_lowercase();
        let texture_id = if let Some(&cached) = texture_cache.get(&key) {
            cached
        } else {
            let id = upload_texture(&spec.texture).unwrap_or(0);
            if id != 0 { owned_textures.push(id); }
            texture_cache.insert(key, id);
            id
        };
        if texture_id == 0 { continue; }
        flares.push(SurfaceFlare {
            texture_id,
            center: origin,
            normal: [0.0, 0.0, 1.0],
            offset: spec.offset,
            emit_point: true,
            scale: spec.scale,
            color: spec.color,
            light_style: spec.light_style,
            breakable_light_style: None,
            no_break: spec.no_break,
            fade_start_time: 0.0,
            fade_end_time: 0.0,
            fade_alpha: std::cell::Cell::new(0.0),
            attached_lift: None,
            attached_rotator: None,
            targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
            enabled: ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) & 1 == 0,
        });
    }
    flares
}

// Approximate the original visibility-dependent render batches with connected
// surfaces of the same effector and mover. Different SLV texture-info records
// can name the same effector; exact shared positions connect their faces.
pub(super) fn assign_decay_group_maxima(surfaces: &mut [LoadedSurface]) {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<usize> = (0..surfaces.len()).collect();
    let mut positions = HashMap::new();
    for (i, surface) in surfaces.iter().enumerate() {
        if !matches!(surface.blend, SurfaceBlend::VertDecay(_)) { continue; }
        for vertex in &surface.vertices {
            let bits = vertex.position.map(|x| if x == 0.0 { 0 } else { x.to_bits() });
            let key = (surface.decay_material, surface.mover, surface.rotator, bits);
            if let Some(&other) = positions.get(&key) {
                let a = root(&mut parent, i);
                let b = root(&mut parent, other);
                parent[a] = b;
            } else {
                positions.insert(key, i);
            }
        }
    }
    let mut maxima = vec![-99999.0f32; surfaces.len()];
    for (i, surface) in surfaces.iter().enumerate() {
        if !matches!(surface.blend, SurfaceBlend::VertDecay(_)) { continue; }
        let group = root(&mut parent, i);
        for vertex in &surface.vertices {
            maxima[group] = maxima[group].max(vertex.position[2]);
        }
    }
    for (i, surface) in surfaces.iter_mut().enumerate() {
        if matches!(surface.blend, SurfaceBlend::VertDecay(_)) {
            surface.decay_max_z = maxima[root(&mut parent, i)];
        }
    }
}

pub(super) fn upload_lightmap_rgba(rgba: &[u8]) -> Option<u32> {
    if rgba.len() != lightmap::RGBA_BYTES {
        return None;
    }
    let mut id = 0u32;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 {
            return None;
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as c_int,
            LIGHTMAP_SIDE as c_int,
            LIGHTMAP_SIDE as c_int,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            rgba.as_ptr().cast(),
        );
    }
    Some(id)
}

pub(super) fn upload_dlight_spot_texture() -> u32 {
    const SIZE: usize = 64;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        let dy = (y as f32 + 0.5) / (SIZE as f32 * 0.5) - 1.0;
        for x in 0..SIZE {
            let dx = (x as f32 + 0.5) / (SIZE as f32 * 0.5) - 1.0;
            let r2 = dx * dx + dy * dy;
            let v = (1.0 - r2).clamp(0.0, 1.0);
            let intensity = (v * v * 255.0).round() as u8;
            rgba.extend_from_slice(&[intensity, intensity, intensity, 255]);
        }
    }
    let mut id = 0u32;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 {
            return 0;
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as c_int,
            SIZE as c_int,
            SIZE as c_int,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            rgba.as_ptr().cast(),
        );
    }
    id
}

pub fn load_slv_map<F>(
    map_name: &str,
    maps_dir: &Path,
    data_dir: Option<&Path>,
    mut upload_texture: F,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    load_slv_map_with_sky_uploader(map_name, maps_dir, data_dir, &mut upload_texture, None::<fn(&[u8]) -> Option<u32>>, 1)
}

pub fn load_slv_map_with_sky_uploader<F, S>(
    map_name: &str,
    maps_dir: &Path,
    data_dir: Option<&Path>,
    upload_texture: F,
    upload_sky_texture: Option<S>,
    world_detail: u8,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
    S: FnMut(&[u8]) -> Option<u32>,
{
    load_slv_map_with_sky_uploader_and_shift(
        map_name,
        maps_dir,
        data_dir,
        upload_texture,
        upload_sky_texture,
        world_detail,
        0,
    )
}

pub fn load_slv_map_with_sky_uploader_and_shift<F, S>(
    map_name: &str,
    maps_dir: &Path,
    data_dir: Option<&Path>,
    mut upload_texture: F,
    mut upload_sky_texture: Option<S>,
    world_detail: u8,
    lightmap_shift: u32,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
    S: FnMut(&[u8]) -> Option<u32>,
{
    let path = find_map_file_ci(maps_dir, map_name)
        .ok_or_else(|| format!("map '{map_name}' not found in {}", maps_dir.display()))?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let metadata = SlvMetadata::parse(&bytes).map_err(|e| format!("SLV metadata error: {e:?}"))?;
    let collision = CollisionData::parse(&bytes).map_err(|e| format!("SLV collision error: {e:?}"))?;
    let visibility = crate::renderer::formats::slv::BspVisibility::parse_from_slv(&bytes)
        .ok()
        .flatten();
    let mut light_grid = crate::renderer::formats::slv::BspLightGrid::parse_from_slv(&bytes)
        .ok()
        .flatten();
    if let Some(grid) = light_grid.as_mut() {
        grid.apply_overbright_shift(lightmap_shift);
    }
    let first_node = metadata.submodels.first().map_or(0, |m| m.source_words[0]);
    let lit = LitGeometry::parse(&bytes, lightmap_shift, false)
        .map_err(|e| format!("SLV geometry error: {e:?}"))?;
    let mut parsed_lifts = parse_lifts(&metadata.objects, &metadata.submodels);
    let mut parsed_rotators = parse_rotating_brushes(&metadata.objects, &metadata.submodels);
    let rotator_triggers = parse_rotator_triggers(&metadata.objects, &metadata.submodels, &parsed_rotators);
    let object_text = String::from_utf8_lossy(&metadata.objects);
    let entities = parse_entities(&object_text);
    let effect_triggers = parse_effect_triggers(&entities, &metadata.submodels, &parsed_lifts);
    let trigger_relays = parse_trigger_relays(&entities);
    let light_styles = parse_light_styles(&entities);
    let breakables = parse_breakables(&entities, &metadata.submodels);
    let portal_cameras = parse_portal_cameras(&entities, &metadata.submodels);
    let mut target_speakers = parse_target_speakers(&entities);
    let teleporter_sprays: Vec<TeleporterSpray> = parse_teleporter_effects(&entities)
        .into_iter()
        .enumerate()
        .map(|(i, origin)| TeleporterSpray::new(origin, 0x9e37_79b9u32.wrapping_add(i as u32 + 1)))
        .collect();

    let scripts = data_dir.and_then(|d| EffectorScriptIndex::scan_directory(d).ok());
    let mut particle_sprays = parse_client_effect_sprays(&entities, scripts.as_ref());
    let fog_volumes = parse_bsp_fog_volumes(&bytes, &collision, scripts.as_ref());
    let mut owned_textures = Vec::new();
    let mut no_mipmaps_textures = Vec::new();
    let mut texture_cache: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut materials: Vec<Option<(u32, SurfaceBlend)>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut corona_colors = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut animations = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut wave_deforms = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut base_tc_mods = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tc_mods_list: Vec<Vec<TexCoordMod>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tex_gen_list: Vec<TexGenMode> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut rgb_wave_list: Vec<Option<ShaderWave>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut alpha_wave_list: Vec<Option<ShaderWave>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut rgb_mode_list: Vec<ShaderColorMode> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut alpha_mode_list: Vec<ShaderColorMode> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut additive_env_layers_list = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut extra_wall_layers_list: Vec<Vec<WallExtraLayer>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut decal_textures = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut detail_textures = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut overlays = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut use_lightmaps = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tints = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut lava_animations = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut cull_modes = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tesla_materials = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut purple_fire = None;
    let mut purple_attempted = false;
    let mut blue_fire = None;
    let mut blue_attempted = false;
    let mut red_fire = None;
    let mut red_attempted = false;
    let mut spark_procedures: Vec<(u32, crate::renderer::fire::GenericSparkFire)> = Vec::new();
    let mut spark_proc_cache: HashMap<(Vec<u8>, &'static str), u32> = HashMap::new();
    let mut water_procedures: Vec<(u32, crate::renderer::water::WaterProcedure)> = Vec::new();
    let mut water_proc_cache: HashMap<(Vec<u8>, &'static str), u32> = HashMap::new();
    let mut lava_procedure = None;
    let mut lava_attempted = false;
    let mut sky = None;
    let mut sky_materials = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut surface_materials = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut surface_flags = Vec::with_capacity(lit.geometry.texture_info.len());

    for info in &lit.geometry.texture_info {
        let surf_mat = if info.flags & SURF_NODRAW != 0 {
            None
        } else {
            Some(
                scripts
                    .as_ref()
                    .and_then(|index| std::str::from_utf8(&info.name).ok().map(|n| effector_surface_material(n, index)))
                    .unwrap_or_default(),
            )
        };
        surface_materials.push(surf_mat);
        surface_flags.push(info.flags);
        let mut load_cached_tex = |name: &[u8]| -> u32 {
            let key = name.to_ascii_lowercase();
            if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }
        };
        let tesla_spec = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            tesla_script_spec(index.get(name)?)
        }).filter(|_| info.flags & SURF_NODRAW == 0);
        let tesla = tesla_spec.and_then(|spec| {
            let base_id = spec.base_opaque.map(|b| load_cached_tex(b.as_bytes())).unwrap_or(0);
            let electric = [
                load_cached_tex(spec.electric[0].as_bytes()),
                load_cached_tex(spec.electric[1].as_bytes()),
            ];
            let grid_id = spec.grid.map(|g| load_cached_tex(g.as_bytes())).unwrap_or(0);
            (base_id != 0 || electric.iter().any(|&id| id != 0) || grid_id != 0).then_some(
                TeslaSurfaceLayers {
                    base_opaque: (base_id != 0).then_some(base_id),
                    use_lightmap_env: spec.use_lightmap_env,
                    electric,
                    grid: (grid_id != 0).then_some(grid_id),
                },
            )
        });
        tesla_materials.push(tesla);
        let sky_definition = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            sky_script(index.get(name)?)
        });
        sky_materials.push(sky_definition.is_some());
        if sky.is_none() {
            if let Some((base, cloud, gradient, speed, depth, size)) = sky_definition {
                let mut faces = [0; 6];
                for (id, suffix) in faces.iter_mut().zip(["_ft", "_bk", "_lf", "_rt", "_dn", "_up"]) {
                    let mut name = base.clone();
                    name.extend_from_slice(suffix.as_bytes());
                    *id = match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&name).unwrap_or(0),
                        None => upload_texture(&name).unwrap_or(0),
                    };
                    if *id != 0 { owned_textures.push(*id); }
                }
                let cloud = if cloud.is_empty() { 0 } else {
                    match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&cloud).unwrap_or(0),
                        None => upload_texture(&cloud).unwrap_or(0),
                    }
                };
                if cloud != 0 { owned_textures.push(cloud); }
                let lightning = scripts.as_ref().and_then(|index| {
                    let name = std::str::from_utf8(&info.name).ok()?;
                    let spec = sky_lightning_script(index.get(name)?)?;
                    let (bolt_tex_name, bolt_depth, bolt_size) =
                        sky_lightning_bolt_layer(index.get(&spec.effector_name)?)?;
                    let bolt_tex = match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&bolt_tex_name).unwrap_or(0),
                        None => upload_texture(&bolt_tex_name).unwrap_or(0),
                    };
                    if bolt_tex == 0 {
                        return None;
                    }
                    owned_textures.push(bolt_tex);
                    Some(std::cell::RefCell::new(SkyLightningRuntime::new(
                        bolt_tex,
                        bolt_depth,
                        bolt_size,
                        spec,
                    )))
                });
                sky = Some(SkyPreview { faces, cloud, gradient, speed, depth, size, lightning });
            }
        }
        let cull_mode = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            tokens.windows(3).find_map(|w| {
                if w[0].eq_ignore_ascii_case("cull") && w[1] == "=" {
                    match w[2].to_ascii_lowercase().as_str() {
                        "front" => Some(0u8),
                        "back" => Some(1u8),
                        "twosided" | "disable" | "none" => Some(2u8),
                        _ => None,
                    }
                } else {
                    None
                }
            })
        }).unwrap_or(0u8);
        cull_modes.push(cull_mode);
        let is_purple = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(purple_floor_script(index.get(name)?))
        }).unwrap_or(false);
        let is_blue = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(blue_ctf_script(index.get(name)?))
        }).unwrap_or(false);
        let is_red = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(red_ctf_script(index.get(name)?))
        }).unwrap_or(false);
        let lava: Option<(Vec<u8>, [f32; 4])> = None;
        let spark_proc = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            generic_spark_proc_spec(index.get(name)?)
        });
        let water_proc = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            water_proc_spec(index.get(name)?)
        });
        let n11 = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            lighting_n11_script(index.get(name)?)
        });
        let n10 = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            lighting_n10_layers(index.get(name)?)
        });
        let base_tc_mod = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let (_, scale, rotate) = single_layer_additive_tcmod(index.get(name)?)?;
            Some((scale, rotate))
        });
        let wall_eff = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            wall_effect_spec(index.get(name)?)
        });
        wave_deforms.push(
            n11.as_ref()
                .map(|(_, _, wave, _)| *wave)
                .or_else(|| wall_eff.as_ref().and_then(|w| w.wave_deform)),
        );
        base_tc_mods.push(base_tc_mod);
        tc_mods_list.push(wall_eff.as_ref().map(|w| w.tc_mods.clone()).unwrap_or_default());
        tex_gen_list.push(wall_eff.as_ref().map(|w| w.tex_gen).unwrap_or_default());
        rgb_wave_list.push(wall_eff.as_ref().and_then(|w| w.rgb_wave));
        alpha_wave_list.push(wall_eff.as_ref().and_then(|w| w.alpha_wave));
        rgb_mode_list.push(wall_eff.as_ref().map(|w| w.rgb_mode).unwrap_or(ShaderColorMode::Identity));
        alpha_mode_list.push(wall_eff.as_ref().map(|w| w.alpha_mode).unwrap_or(ShaderColorMode::Identity));
        lava_animations.push(lava.is_some());
        tints.push(
            n11.as_ref().map(|(_, tint, _, _)| *tint)
                .or_else(|| lava.as_ref().map(|(_, tint)| *tint))
                .or_else(|| wall_eff.as_ref().map(|w| w.tint))
                .unwrap_or([1.0; 4]),
        );
        use_lightmaps.push(!is_purple && !is_blue && !is_red && spark_proc.is_none() && scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            recognized_wall_uses_lightmap(index.get(name)?)
        }).unwrap_or(true));
        let corona = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            parse_surface_flare(index.get(name)?, index)
        });
        corona_colors.push(corona);
        let classified = if tesla.is_some() { Some((Vec::new(), SurfaceBlend::Additive)) }
            else if *sky_materials.last().unwrap() { None }
            else { classify_material(&info.name, info.flags, scripts.as_ref()) };
        let resolved = classified.map(|(tex_name, blend)| {
            if let Some(layers) = tesla { return (layers.base_opaque.unwrap_or(layers.electric[0]), blend); }
            if lava.is_some() {
                if !lava_attempted {
                    lava_attempted = true;
                    lava_procedure = data_dir.and_then(upload_lava);
                    if let Some((id, _)) = &lava_procedure { owned_textures.push(*id); }
                }
                if let Some((id, _)) = &lava_procedure { return (*id, blend); }
            }
            if is_purple {
                if !purple_attempted {
                    purple_attempted = true;
                    purple_fire = data_dir.and_then(upload_purple_floor);
                    if let Some((id, _)) = &purple_fire { owned_textures.push(*id); }
                }
                if let Some((id, _)) = &purple_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_blue {
                if !blue_attempted {
                    blue_attempted = true;
                    blue_fire = data_dir.and_then(|d| upload_ctf_fire(d, b"test/bluegradient1"));
                    if let Some((id, _, _)) = &blue_fire { owned_textures.push(*id); }
                }
                if let Some((id, _, _)) = &blue_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_red {
                if !red_attempted {
                    red_attempted = true;
                    red_fire = data_dir.and_then(|d| upload_ctf_fire(d, b"test/redgradient1"));
                    if let Some((id, _, _)) = &red_fire { owned_textures.push(*id); }
                }
                if let Some((id, _, _)) = &red_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if let Some((spark_tex, proc_name)) = spark_proc {
                let cache_key = (spark_tex.clone(), proc_name);
                if let Some(&cached_id) = spark_proc_cache.get(&cache_key) {
                    if cached_id != 0 { return (cached_id, SurfaceBlend::Opaque); }
                } else {
                    let uploaded = data_dir.and_then(|d| upload_spark_procedure(d, &spark_tex, proc_name));
                    let id = if let Some((id, fire)) = uploaded {
                        owned_textures.push(id);
                        spark_procedures.push((id, fire));
                        id
                    } else { 0 };
                    spark_proc_cache.insert(cache_key, id);
                    if id != 0 { return (id, SurfaceBlend::Opaque); }
                }
            }
            if let Some((water_tex, proc_name)) = water_proc {
                let proc_key = (water_tex.to_ascii_lowercase(), proc_name);
                if let Some(&cached_id) = water_proc_cache.get(&proc_key) {
                    if cached_id != 0 { return (cached_id, blend); }
                } else {
                    let uploaded = data_dir.and_then(|d| upload_water_procedure(d, &water_tex, proc_name));
                    let id = if let Some((id, water)) = uploaded {
                        owned_textures.push(id);
                        water_procedures.push((id, water));
                        id
                    } else { 0 };
                    water_proc_cache.insert(proc_key, id);
                    if id != 0 { return (id, blend); }
                }
            }
            if n11.is_some() {
                let proc_key = (tex_name.to_ascii_lowercase(), "water::pattern01");
                if let Some(&cached_id) = water_proc_cache.get(&proc_key) {
                    if cached_id != 0 { return (cached_id, blend); }
                } else {
                    let uploaded = data_dir.and_then(|d| upload_water_procedure(d, &tex_name, "water::pattern01"));
                    let id = if let Some((id, water)) = uploaded {
                        owned_textures.push(id);
                        water_procedures.push((id, water));
                        id
                    } else { 0 };
                    water_proc_cache.insert(proc_key, id);
                    if id != 0 { return (id, blend); }
                }
            }
            let key = tex_name.to_ascii_lowercase();
            let tex_id = if let Some(&cached) = texture_cache.get(&key) {
                cached
            } else {
                let id = upload_texture(&tex_name).unwrap_or(0);
                if id != 0 {
                    owned_textures.push(id);
                }
                texture_cache.insert(key, id);
                id
            };
            if tex_id != 0 {
                let has_nomipmaps = scripts.as_ref().is_some_and(|index| {
                    std::str::from_utf8(&info.name).ok().and_then(|n| index.get(n))
                        .is_some_and(|tokens| tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps")))
                });
                if has_nomipmaps && !no_mipmaps_textures.contains(&tex_id) {
                    no_mipmaps_textures.push(tex_id);
                }
            }
            (tex_id, blend)
        });
        materials.push(resolved);
        let animation = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            additive_wall_sequence(tokens)
                .or_else(|| wall_texture_sequence(tokens))
                .or_else(|| wall_effect_spec(tokens).and_then(|w| w.sequence))
        }).and_then(|(frames, frame_seconds)| {
            let ids: Vec<_> = frames.iter().map(|name| {
                let key = name.to_ascii_lowercase();
                if let Some(&id) = texture_cache.get(&key) { return id; }
                let id = upload_texture(name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }).collect();
            ids.iter().any(|&id| id != 0)
                .then(|| std::sync::Arc::new(WallAnimation { frames: ids, frame_seconds }))
        });
        animations.push(animation);
        let overlay = n11.as_ref().and_then(|(_, _, _, layer)| {
            let key = layer.name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&layer.name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id,
                alpha: layer.alpha,
                scale: layer.scale,
                additive: true,
                turbulence: layer.turbulence,
                rotate_deg_per_sec: layer.rotate_deg_per_sec,
                scroll: [0.0, 0.0],
            })
        }).or_else(|| scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            environment_wall_script(tokens)
                .or_else(|| first_frame_environment_wall_sequence(tokens))
        }).and_then(|(_, overlay)| {
            let key = overlay.name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&overlay.name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id, alpha: overlay.alpha, scale: overlay.scale,
                additive: overlay.additive, turbulence: overlay.lighting_n04_turbulence,
                rotate_deg_per_sec: 0.0,
                scroll: [0.0, 0.0],
            })
        }));
        overlays.push(overlay);
        let mut env_layers: Vec<SurfaceOverlay> = n10.unwrap_or_default().into_iter().filter_map(|layer| {
            let key = layer.name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&layer.name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id,
                alpha: layer.alpha,
                scale: layer.scale,
                additive: true,
                turbulence: layer.turbulence,
                rotate_deg_per_sec: layer.rotate_deg_per_sec,
                scroll: [0.0, 0.0],
            })
        }).collect();
        let wreck = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            layered_wreck_wall_script(index.get(name)?)
        });
        if let Some(ref w) = wreck {
            let key = w.env_name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&w.env_name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            if texture_id != 0 {
                env_layers.push(SurfaceOverlay {
                    texture_id,
                    alpha: 1.0,
                    scale: [1.0, 1.0],
                    additive: true,
                    turbulence: false,
                    rotate_deg_per_sec: 0.0,
                    scroll: [0.0, w.env_v_scroll],
                });
            }
        }
        let decal_id = wreck.as_ref().map(|w| {
            let key = w.decal_name.to_ascii_lowercase();
            if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&w.decal_name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }
        }).unwrap_or(0);
        decal_textures.push(decal_id);
        additive_env_layers_list.push(env_layers);
        let mut extra_layers = Vec::new();
        if let Some(ref w) = wall_eff {
            for layer in &w.extra_layers {
                let mut load_tex = |name: &[u8]| -> u32 {
                    let key = name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                };
                let texture_id = load_tex(&layer.base_name);
                let animation = layer.sequence.as_ref().and_then(|(frames, sec)| {
                    let ids: Vec<u32> = frames.iter().map(|f| load_tex(f)).collect();
                    ids.iter().any(|&id| id != 0).then_some((ids, *sec))
                });
                if texture_id != 0 || animation.is_some() {
                    extra_layers.push(WallExtraLayer {
                        texture_id,
                        animation,
                        blend: layer.blend,
                        tint: layer.tint,
                        tc_mods: layer.tc_mods.clone(),
                        tex_gen: layer.tex_gen,
                        rgb_mode: layer.rgb_mode,
                        alpha_mode: layer.alpha_mode,
                    });
                }
            }
        }
        extra_wall_layers_list.push(extra_layers);
        let detail_id = if matches!(materials.last().and_then(|m| *m), Some((_, SurfaceBlend::Opaque | SurfaceBlend::Cutout))) {
            let tokens = scripts.as_ref().and_then(|index| {
                std::str::from_utf8(&info.name).ok().and_then(|s| index.get(s))
            });
            surface_detail_texture(tokens).map(|dname| {
                let key = dname.to_ascii_lowercase();
                if let Some(&id) = texture_cache.get(&key) { id } else {
                    let id = upload_texture(&dname).unwrap_or(0);
                    if id != 0 { owned_textures.push(id); }
                    texture_cache.insert(key, id);
                    id
                }
            }).unwrap_or(0)
        } else { 0 };
        detail_textures.push(detail_id);
    }

    let corona_textures: Vec<u32> = corona_colors.iter().map(|spec| {
        let Some(spec) = spec else { return 0; };
        let key = spec.texture.to_ascii_lowercase();
        if let Some(&id) = texture_cache.get(&key) {
            return id;
        }
        let id = upload_texture(&spec.texture).unwrap_or(0);
        if id != 0 { owned_textures.push(id); }
        texture_cache.insert(key, id);
        id
    }).collect();
    let teleporter_effect_texture = if !teleporter_sprays.is_empty() {
        let id = upload_texture(b"lens/a03").unwrap_or(0);
        if id != 0 { owned_textures.push(id); }
        id
    } else { 0 };
    for spray in &mut particle_sprays {
        if matches!(
            spray.config.mode,
            ParticleSprayMode::PolySegs | ParticleSprayMode::Polygons | ParticleSprayMode::Beam
        ) {
            if let Some(name) = spray.config.texture_name.as_deref() {
                if let Some(&cached) = texture_cache.get(name) {
                    spray.texture_id = cached;
                } else {
                    let id = upload_texture(name).unwrap_or(0);
                    if id != 0 {
                        owned_textures.push(id);
                        texture_cache.insert(name.to_vec(), id);
                    }
                    spray.texture_id = id;
                }
            }
        }
    }
    let mut poly_blends = Vec::new();
    let mut sky_planets = Vec::new();
    let mut sun_dir = [0.441835f32, 0.56807, 0.694313];
    let mut sun_flare = Vec::new();
    if let Some(scripts) = scripts.as_ref() {
        let sun_flare_specs = scripts
            .get("SunFlares")
            .map(parse_sun_flares)
            .unwrap_or_default();
        let orient_table: Vec<OrientBasis> = scripts
            .get("Orients")
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        for ent in &entities {
            let Some(classname) = ent.get("classname") else { continue };
            let is_planet = classname.eq_ignore_ascii_case("planet");
            // `SpawnMapEffectEntity` (0x1011e100) marks `map_effect` entities `nRemoved_or_invalid = 1`
            // on spawn; only `client_effect` (`SpawnMiscEffectorEntity` 0x1011e360) spawns live.
            let is_effect = classname.eq_ignore_ascii_case("client_effect");
            if !is_planet && !is_effect {
                continue;
            }
            let Some(clefname) = ent.get("clefname") else { continue };
            if clefname.eq_ignore_ascii_case("teleporter") {
                continue;
            }
            let origin = ent.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
            let end_origin = ent.get("endorigin").and_then(parse_vec3);
            let Some(tokens) = scripts.get(clefname) else { continue };
            let Some(spec) = parse_poly_blend_spec(tokens, &orient_table) else { continue };
            if sun_flare.is_empty()
                && let Some(ref flare_name) = spec.cur_flare
                && let Some(flare_spec) = sun_flare_specs.iter().find(|s| s.name.eq_ignore_ascii_case(flare_name))
            {
                for entry in &flare_spec.entries {
                    let key = entry.texture.to_ascii_lowercase();
                    let tex_id = if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(&entry.texture).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    };
                    if tex_id != 0 {
                        sun_flare.push(SunFlareRenderEntry {
                            texture: tex_id,
                            location: entry.location,
                            scale: entry.scale,
                            color: entry.color,
                        });
                    }
                }
            }
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|name| {
                    let key = name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .collect();
            if frames.iter().all(|&id| id == 0) {
                continue;
            }
            let spawnflags = ent
                .get("spawnflags")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(0);
            let sky_sun_dir = is_planet && (spawnflags & 1) != 0;
            if sky_sun_dir {
                let len = (origin[0] * origin[0] + origin[1] * origin[1] + 2000.0 * 2000.0).sqrt();
                if len > 1e-6 {
                    sun_dir = [origin[0] / len, origin[1] / len, 2000.0 / len];
                }
            }
            let target_lc = ent.get("target").map(|s| s.to_ascii_lowercase());
            let attached_lift = target_lc.as_deref().and_then(|t| {
                parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(t))
            });
            let attached_rotator = target_lc.as_deref().and_then(|t| {
                parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(t))
            });
            let initial_fade = if !is_planet && spec.no_depth_test { 0.0 } else { 1.0 };
            let inst = PolyBlendInstance {
                origin,
                end_origin,
                spec,
                frames,
                start_time: 0.0,
                is_sky: is_planet,
                sky_sun_dir,
                attached_lift,
                attached_rotator,
                targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
                enabled: ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) & 1 == 0,
                fade_alpha: std::cell::Cell::new(initial_fade),
            };
            if is_planet {
                sky_planets.push(inst);
            } else {
                poly_blends.push(inst);
            }
        }
    }

    let mut trees = Vec::new();
    if let Some(scripts) = scripts.as_ref() {
        for (ent_idx, ent) in entities.iter().enumerate() {
            let Some(classname) = ent.get("classname") else { continue; };
            if !classname.eq_ignore_ascii_case("client_effect")
                && !classname.eq_ignore_ascii_case("map_effect")
            {
                continue;
            }
            let Some(clefname) = ent.get("clefname") else { continue; };
            let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue; };
            let Some(tokens) = scripts.get(clefname) else { continue; };
            let Some(spec) = parse_tree_spec(tokens, scripts) else { continue; };
            let mut load_tex = |name: Option<&[u8]>| -> u32 {
                let Some(n) = name else { return 0; };
                let key = n.to_ascii_lowercase();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(n).unwrap_or(0);
                    if id != 0 { owned_textures.push(id); }
                    texture_cache.insert(key, id);
                    id
                }
            };
            let bark_tex = load_tex(spec.bark_texture.as_deref());
            let leaf_tex = load_tex(spec.leaf_texture.as_deref());
            let mut tree = build_procedural_tree(
                origin,
                &spec,
                bark_tex,
                leaf_tex,
                0x71e3_0001u32.wrapping_add(ent_idx as u32),
            );
            if let Some(target_lc) = ent.get("target").map(|s| s.to_ascii_lowercase()) {
                tree.attached_lift = parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(target_lc.as_str()));
                tree.attached_rotator = parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(target_lc.as_str()));
            }
            trees.push(tree);
        }
    }
    for spray in &mut particle_sprays {
        if let Some(ent) = entities.iter().find(|e| {
            e.get("classname").is_some_and(|c| c.eq_ignore_ascii_case("client_effect") || c.eq_ignore_ascii_case("map_effect"))
                && e.get("origin").and_then(parse_vec3) == Some(spray.base_origin)
        }) {
            spray.targetname = ent.get("targetname").map(|s| s.to_ascii_lowercase());
            spray.enabled = ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) & 1 == 0;
            if let Some(target_lc) = ent.get("target").map(|s| s.to_ascii_lowercase()) {
                spray.attached_lift = parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(target_lc.as_str()));
                spray.attached_rotator = parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(target_lc.as_str()));
            }
        }
    }

    let mut map_effect_flares = parse_map_effect_flares(
        &entities,
        scripts.as_ref(),
        &mut texture_cache,
        &mut owned_textures,
        &mut upload_texture,
    );
    for flare in &mut map_effect_flares {
        if let Some(ent) = entities.iter().find(|e| {
            e.get("classname").is_some_and(|c| c.eq_ignore_ascii_case("map_effect"))
                && e.get("origin").and_then(parse_vec3) == Some(flare.center)
        }) && let Some(target_lc) = ent.get("target").map(|s| s.to_ascii_lowercase())
        {
            flare.attached_lift = parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(target_lc.as_str()));
            flare.attached_rotator = parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(target_lc.as_str()));
        }
    }

    // partBreak0 (weapon_actions.ses, media id 0x10): sparks emitted when a lamp is shot out.
    let break_spray = scripts.as_ref()
        .and_then(|s| s.get("partBreak0"))
        .and_then(parse_particle_spray_config)
        .map(|cfg| {
            let tex = cfg.texture_name.as_deref().map_or(0, |name| {
                if let Some(&cached) = texture_cache.get(name) { return cached; }
                let id = upload_texture(name).unwrap_or(0);
                if id != 0 {
                    owned_textures.push(id);
                    texture_cache.insert(name.to_vec(), id);
                }
                id
            });
            (cfg, tex)
        });

    let base_lightmaps = lit.static_lightmaps.clone().unwrap_or_default();
    let style_atlases = lit.style_atlases;
    let total_style_placements = style_atlases.as_ref().map_or(0, |a| a.placements.len());
    let mut lightmap_style_refs = vec![Vec::new(); base_lightmaps.len()];
    let mut lightmap_ids = Vec::with_capacity(base_lightmaps.len());

    let hidden_trigger_ranges: Vec<(usize, usize)> = entities
        .iter()
        .filter_map(|ent| {
            let classname = ent.get("classname")?;
            let lower = classname.to_ascii_lowercase();
            if (!lower.starts_with("trigger_") || lower == "trigger_jumppad")
                && !matches!(lower.as_str(), "teleport" | "teleporter" | "misc_teleporter")
            {
                return None;
            }
            let model = ent.get("model")?.trim().strip_prefix('*')?.parse::<usize>().ok()?;
            if model == 0 {
                return None;
            }
            let words = metadata.submodels.get(model)?.source_words;
            let start = usize::try_from(words[1]).ok()?;
            let count = usize::try_from(words[2]).ok()?;
            let end = start.checked_add(count)?;
            Some((start, end))
        })
        .collect();

    if let Some(ref atlases) = style_atlases {
        for (idx, surf) in lit.geometry.surfaces.iter().enumerate() {
            if hidden_trigger_ranges.iter().any(|&(start, end)| idx >= start && idx < end) {
                continue;
            }
            let Ok(ti) = usize::try_from(surf.texture_info) else { continue };
            if !use_lightmaps.get(ti).copied().unwrap_or(true) {
                continue;
            }
            let Some(lm_idx) = lightmap::surface_lightmap(surf.lightmap, base_lightmaps.len()) else {
                continue;
            };
            let range = surf.style_range(total_style_placements);
            let refs = &mut lightmap_style_refs[lm_idx];
            for p_idx in range {
                if !refs.contains(&p_idx) {
                    refs.push(p_idx);
                }
            }
        }
        let mut composited = vec![0u8; lightmap::RGBA_BYTES];
        for (lm_idx, base) in base_lightmaps.iter().enumerate() {
            let id = if lightmap_style_refs[lm_idx].is_empty() {
                upload_lightmap_rgba(base).unwrap_or(0)
            } else {
                lightmap::composite_lightmap_styles(
                    base,
                    &mut composited,
                    &atlases.placements,
                    &lightmap_style_refs[lm_idx],
                    &atlases.images,
                    |style_idx| light_style_rgb(&light_styles, &HashMap::new(), style_idx, true),
                );
                upload_lightmap_rgba(&composited).unwrap_or(0)
            };
            if id != 0 {
                owned_textures.push(id);
            }
            lightmap_ids.push(id);
        }
    } else {
        for base in &base_lightmaps {
            let id = upload_lightmap_rgba(base).unwrap_or(0);
            if id != 0 {
                owned_textures.push(id);
            }
            lightmap_ids.push(id);
        }
    }

    let mut surfaces = Vec::new();
    let mut decay_materials: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut triangle_count = 0usize;
    let mut min_pt = [f32::INFINITY; 3];
    let mut max_pt = [f32::NEG_INFINITY; 3];

    for idx in 0..lit.geometry.surfaces.len() {
        if hidden_trigger_ranges.iter().any(|&(start, end)| idx >= start && idx < end) {
            continue;
        }
        let surf_rec = &lit.geometry.surfaces[idx];
        let (mesh, patch_source) = if surf_rec.kind == 2 {
            let threshold = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_subdivisions(world_detail);
            let Ok(patch_mesh) = lit.geometry.tessellate_patch_adaptive(idx, threshold) else {
                continue;
            };
            let Ok(ti) = usize::try_from(surf_rec.texture_info) else {
                continue;
            };
            if ti >= lit.geometry.texture_info.len() {
                continue;
            }
            let pw = u32::from_le_bytes(surf_rec.disk_record[128..132].try_into().unwrap()) as usize;
            let ph = u32::from_le_bytes(surf_rec.disk_record[132..136].try_into().unwrap()) as usize;
            let mut p_min = [f32::INFINITY; 3];
            let mut p_max = [f32::NEG_INFINITY; 3];
            for v in &patch_mesh.vertices {
                for axis in 0..3 {
                    p_min[axis] = p_min[axis].min(v.position[axis]);
                    p_max[axis] = p_max[axis].max(v.position[axis]);
                }
            }
            let center = [
                (p_min[0] + p_max[0]) * 0.5,
                (p_min[1] + p_max[1]) * 0.5,
                (p_min[2] + p_max[2]) * 0.5,
            ];
            let radius = ((p_max[0] - center[0]).powi(2)
                + (p_max[1] - center[1]).powi(2)
                + (p_max[2] - center[2]).powi(2))
            .sqrt();
            let patch_src = lit.geometry.vertices.get(surf_rec.vertex_range.clone()).map(|control| {
                PatchSource {
                    width: pw,
                    height: ph,
                    control: control.to_vec(),
                    grid_width: patch_mesh.grid_width,
                    grid_height: patch_mesh.grid_height,
                    row_lod_errors: patch_mesh.row_lod_errors,
                    col_lod_errors: patch_mesh.col_lod_errors,
                    radius,
                }
            });
            (
                crate::renderer::formats::slv_geometry::SurfaceMesh {
                    texture_info: ti,
                    kind: surf_rec.kind,
                    lightmap: surf_rec.lightmap,
                    vertices: patch_mesh.vertices,
                    indices: patch_mesh.indices,
                },
                patch_src,
            )
        } else {
            let Ok(Some(mesh)) = lit.geometry.surface_mesh(idx, 4) else {
                continue;
            };
            (mesh, None)
        };
        if mesh.indices.is_empty() || mesh.vertices.is_empty() {
            continue;
        }
        let material = if sky_materials.get(mesh.texture_info).copied().unwrap_or(false) {
            Some((0, SurfaceBlend::Sky))
        } else { materials.get(mesh.texture_info).copied().flatten() };
        let Some((texture_id, blend)) = material else {
            continue;
        };
        for v in &mesh.vertices {
            for axis in 0..3 {
                min_pt[axis] = min_pt[axis].min(v.position[axis]);
                max_pt[axis] = max_pt[axis].max(v.position[axis]);
            }
        }
        let uses_lightmap = use_lightmaps.get(mesh.texture_info).copied().unwrap_or(true);
        let lightmap_id = if uses_lightmap {
            lightmap::surface_lightmap(mesh.lightmap, lightmap_ids.len())
                .map(|lm_idx| lightmap_ids[lm_idx]).unwrap_or(0)
        } else { 0 };
        triangle_count += mesh.indices.len() / 3;
        let flare = corona_colors.get(mesh.texture_info).and_then(|s| s.as_ref())
            .and_then(|spec| {
                let texture_id = corona_textures.get(mesh.texture_info).copied().unwrap_or(0);
                if texture_id == 0 { return None; }
                let flare_surf_idx = i32::from_le_bytes(
                    lit.geometry.surfaces[idx].disk_record[128..132].try_into().unwrap()
                );
                let breakable_light_style = usize::try_from(flare_surf_idx)
                    .ok()
                    .filter(|&i| i > 0)
                    .and_then(|i| lit.geometry.surfaces.get(i))
                    .map(|fs| i32::from_le_bytes(fs.disk_record[132..136].try_into().unwrap()))
                    .filter(|&style| style >= 128);
                corona_geometry(&mesh.vertices)
                    .map(|(center, normal, _)| SurfaceFlare {
                        texture_id,
                        center,
                        normal,
                        offset: spec.offset,
                        emit_point: spec.emit_point,
                        scale: spec.scale,
                        color: spec.color,
                        light_style: spec.light_style,
                        breakable_light_style,
                        no_break: spec.no_break,
                        fade_start_time: 0.0,
                        fade_end_time: 0.0,
                        fade_alpha: std::cell::Cell::new(0.0),
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                    })
            });
        let next_material = decay_materials.len();
        let decay_material = *decay_materials.entry(
            lit.geometry.texture_info[mesh.texture_info].name.to_ascii_lowercase()
        ).or_insert(next_material);
        let mut s_min = [f32::INFINITY; 3];
        let mut s_max = [f32::NEG_INFINITY; 3];
        for v in &mesh.vertices {
            for axis in 0..3 {
                s_min[axis] = s_min[axis].min(v.position[axis]);
                s_max[axis] = s_max[axis].max(v.position[axis]);
            }
        }
        let center = std::array::from_fn(|axis| {
            let sum: f64 = mesh.vertices.iter().map(|v| f64::from(v.position[axis])).sum();
            (sum / mesh.vertices.len() as f64) as f32
        });
        let is_mirror = lit
            .geometry
            .texture_info[mesh.texture_info]
            .name
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case(b"mirror"));
        surfaces.push(LoadedSurface {
            texture_id,
            decal_texture_id: decal_textures.get(mesh.texture_info).copied().unwrap_or(0),
            animation: animations.get(mesh.texture_info).cloned().flatten(),
            lightmap_id,
            detail_texture_id: detail_textures.get(mesh.texture_info).copied().unwrap_or(0),
            blend,
            flare,
            decay_material,
            decay_max_z: -99999.0,
            center,
            bounds_min: s_min,
            bounds_max: s_max,
            overlay: overlays.get(mesh.texture_info).copied().flatten(),
            additive_env_layers: additive_env_layers_list.get(mesh.texture_info).cloned().unwrap_or_default(),
            extra_wall_layers: extra_wall_layers_list.get(mesh.texture_info).cloned().unwrap_or_default(),
            wave_deform: wave_deforms.get(mesh.texture_info).copied().flatten(),
            base_tc_mod: base_tc_mods.get(mesh.texture_info).copied().flatten(),
            tc_mods: tc_mods_list.get(mesh.texture_info).cloned().unwrap_or_default(),
            tex_gen: tex_gen_list.get(mesh.texture_info).copied().unwrap_or_default(),
            rgb_wave: rgb_wave_list.get(mesh.texture_info).copied().flatten(),
            alpha_wave: alpha_wave_list.get(mesh.texture_info).copied().flatten(),
            rgb_mode: rgb_mode_list.get(mesh.texture_info).copied().unwrap_or(ShaderColorMode::Identity),
            alpha_mode: alpha_mode_list.get(mesh.texture_info).copied().unwrap_or(ShaderColorMode::Identity),
            tesla_layers: tesla_materials.get(mesh.texture_info).copied().flatten(),
            fog: usize::try_from(lit.geometry.surfaces[idx].fog).ok()
                .and_then(|i| fog_volumes.get(i).copied().flatten()),
            patch_source,
            cull_mode: cull_modes.get(mesh.texture_info).copied().unwrap_or(0),
            texture_info: mesh.texture_info,
            tint: tints.get(mesh.texture_info).copied().unwrap_or([1.0; 4]),
            lava_animation: lava_animations.get(mesh.texture_info).copied().unwrap_or(false),
            vertices: mesh.vertices,
            indices: mesh.indices,
            mover: parsed_lifts.iter().position(|(model, _)| {
                let words = metadata.submodels[*model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return false };
                let Ok(count) = usize::try_from(words[2]) else { return false };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end)
            }),
            rotator: parsed_rotators.iter().position(|(model, _)| {
                let words = metadata.submodels[*model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return false };
                let Ok(count) = usize::try_from(words[2]) else { return false };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end)
            }),
            breakable: breakables.iter().position(|brk| {
                let words = metadata.submodels[brk.model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return false };
                let Ok(count) = usize::try_from(words[2]) else { return false };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end)
            }),
            is_mirror,
            portal_camera: portal_cameras.iter().find_map(|(model, cam)| {
                let words = metadata.submodels[*model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return None };
                let Ok(count) = usize::try_from(words[2]) else { return None };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end).then(|| cam.clone())
            }),
        });
    }
    assign_decay_group_maxima(&mut surfaces);

    let fallback_pos = if min_pt[0].is_finite() {
        [
            (min_pt[0] + max_pt[0]) * 0.5,
            (min_pt[1] + max_pt[1]) * 0.5,
            (min_pt[2] + max_pt[2]) * 0.5,
        ]
    } else {
        [0.0, 64.0, 0.0]
    };
    let (raw_spawn, spawn_yaw) = parse_spawn_point(&metadata.objects)
        .unwrap_or((fallback_pos, 0.0));
    let bot_spawns = entities.iter().filter_map(|ent| {
        let classname = ent.get("classname")?;
        if !classname.eq_ignore_ascii_case("info_player_deathmatch")
            && !classname.eq_ignore_ascii_case("info_player_start") { return None; }
        let position = ent.get("origin").and_then(parse_vec3)?;
        let angle = ent.get("angle").and_then(|a| a.parse::<f32>().ok())
            .filter(|a| a.is_finite()).unwrap_or(0.0);
        Some((position, angle))
    }).collect();
    let team_spawns: [Vec<([f32; 3], f32)>; 2] = std::array::from_fn(|team| {
        let wanted = format!("info_player_team{}", team + 1);
        entities.iter().filter_map(|ent| {
            if !ent.get("classname")?.eq_ignore_ascii_case(&wanted) { return None; }
            let position = ent.get("origin").and_then(parse_vec3)?;
            let yaw = ent.get("angle").and_then(|a| a.parse::<f32>().ok())
                .filter(|a| a.is_finite()).unwrap_or(0.0);
            Some((position, yaw))
        }).collect()
    });
    let flag_ent = |name: &str| entities.iter().find_map(|ent| {
        if !ent.get("classname")?.eq_ignore_ascii_case(name) { return None; }
        let origin = ent.get("origin").and_then(parse_vec3)?;
        let spawnflags = ent.get("spawnflags").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        Some((origin, spawnflags))
    });
    let blue_flag_ent = flag_ent("team_CTF_blueflag");
    let red_flag_ent = flag_ent("team_CTF_redflag");
    let ctf_bases = blue_flag_ent.zip(red_flag_ent).map(|((b, _), (r, _))| [b, r]);
    let ctf_base_spawnflags = blue_flag_ent.zip(red_flag_ent).map(|((_, bs), (_, rs))| [bs, rs]);
    let dom_points: Vec<DominationPoint> = entities.iter().filter_map(|ent| {
        if !ent.get("classname")?.eq_ignore_ascii_case("team_cpoint") { return None; }
        let origin = ent.get("origin").and_then(parse_vec3)?;
        Some(DominationPoint { origin, owner_team: 0, score_timer: 0.0 })
    }).take(16).collect();
    let (jumppads, teleports, hurts) = parse_map_triggers(&metadata.objects, &metadata.submodels);
    let gravity_triggers = parse_gravity_triggers(&metadata.objects, &metadata.submodels);
    let gravity_controls = parse_gravity_controls(&metadata.objects, &metadata.submodels, &gravity_triggers);

    let mut pickup_models: Vec<LoadedPickupModel> = Vec::new();
    let mut pickup_model_cache: HashMap<&'static str, usize> = HashMap::new();
    let mut pickup_simple_icons: HashMap<&'static str, u32> = HashMap::new();
    let mut pickups: Vec<PickupItem> = Vec::new();
    if let Some(d) = data_dir {
        let obj_text = String::from_utf8_lossy(&metadata.objects);
        for ent in parse_entities(&obj_text) {
            let Some(classname) = ent.get("classname") else {
                continue;
            };
            let Some((smd_rel, kind)) = pickup_spec_for_classname(classname) else {
                continue;
            };
            let Some(origin) = ent.get("origin").and_then(parse_vec3) else {
                continue;
            };
            let yaw = ent
                .get("angle")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            let model_index = if let Some(&idx) = pickup_model_cache.get(smd_rel) {
                idx
            } else {
                let parts: Vec<&str> = std::iter::once("models")
                    .chain(smd_rel.split('/'))
                    .collect();
                let Some(smd_path) = find_relative_file_ci(d, &parts) else {
                    continue;
                };
                let Ok(smd_bytes) = std::fs::read(&smd_path) else {
                    continue;
                };
                let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes) else {
                    continue;
                };
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .map(|tex_name| {
                        let key = tex_name.to_ascii_lowercase();
                        if let Some(&cached) = texture_cache.get(&key) {
                            cached
                        } else {
                            let id = upload_texture(&tex_name).unwrap_or(0);
                            if id != 0 {
                                owned_textures.push(id);
                            }
                            texture_cache.insert(key, id);
                            id
                        }
                    })
                    .unwrap_or(0);
                let idx = pickup_models.len();
                // Level SMD vertices are bone-local: health25 and shotgun use
                // different Joint1 bases. Pose once before the world-Z spin.
                mesh.prepare_rigid_player_preview();
                let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts.as_ref());
                pickup_models.push(LoadedPickupModel {
                    mesh,
                    texture_id: tex_id,
                    lighting_diffuse,
                });
                pickup_model_cache.insert(smd_rel, idx);
                idx
            };
            pickups.push(PickupItem {
                origin,
                yaw,
                kind,
                model_index,
                respawn_timer: 0.0,
                despawn_timer: None,
                drop_to_floor: ent.get("spawnflags").and_then(|v| v.parse::<u32>().ok())
                    .is_none_or(|flags| flags & 0x1000 == 0),
                mins: [-16.0; 3],
                maxs: [16.0; 3],
            });
            let icon_name = kind.simple_icon_name();
            pickup_simple_icons.entry(icon_name).or_insert_with(|| {
                let path = format!("iweapon/{icon_name}");
                let key = path.to_ascii_lowercase().into_bytes();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(path.as_bytes()).unwrap_or(0);
                    if id != 0 {
                        owned_textures.push(id);
                    }
                    texture_cache.insert(key, id);
                    id
                }
            });
        }
    }

    let mut torch_model: Option<LoadedPickupModel> = None;
    let mut torches: Vec<([f32; 3], f32, f32)> = Vec::new();
    if let Some(d) = data_dir {
        let obj_text = String::from_utf8_lossy(&metadata.objects);
        let orient_table: Vec<OrientBasis> = scripts
            .as_ref()
            .and_then(|s| s.get("Orients"))
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        let burn_spec = scripts
            .as_ref()
            .and_then(|s| s.get("BurnSpriteN01"))
            .and_then(|t| parse_poly_blend_spec(t, &orient_table));
        let mut burn_frames: Option<Vec<u32>> = None;

        for ent in parse_entities(&obj_text) {
            let Some(classname) = ent.get("classname") else { continue; };
            if !classname.eq_ignore_ascii_case("light_torch") { continue; }
            let Some(mut origin) = ent.get("origin").and_then(parse_vec3) else { continue; };
            let mut pitch = 0.0f32;
            let mut yaw = ent
                .get("angle")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            let spawnflags = ent
                .get("spawnflags")
                .and_then(|v| v.trim().parse::<u32>().ok())
                .unwrap_or(0);
            if (spawnflags & 0x1000) == 0 {
                // OrientDecorTorchToWall (ShineEng 0x10110ff0): trace 8 horizontal/vertical dirs for nearest wall.
                let dirs = [
                    [64.0f32, 0.0, 0.0],
                    [-64.0, 0.0, 0.0],
                    [0.0, 64.0, 0.0],
                    [0.0, -64.0, 0.0],
                    [45.0, 45.0, 0.0],
                    [-45.0, 45.0, 0.0],
                    [45.0, -45.0, 0.0],
                    [-45.0, -45.0, 0.0],
                ];
                let mut best_dist = 1000.0f32;
                let mut best_hit: Option<([f32; 3], [f32; 3])> = None;
                for dir in dirs {
                    let end = [origin[0] + dir[0], origin[1] + dir[1], origin[2] + dir[2]];
                    if let Ok(tr) = collision.trace_world_brushes(origin, end, [0.0; 3], [0.0; 3], first_node, CONTENTS_SOLID_MASK)
                        && tr.fraction < 1.0
                    {
                        let d = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt() * tr.fraction;
                        if d < best_dist {
                            best_dist = d;
                            let hit_pos = [
                                origin[0] + dir[0] * tr.fraction,
                                origin[1] + dir[1] * tr.fraction,
                                origin[2] + dir[2] * tr.fraction,
                            ];
                            best_hit = Some((hit_pos, tr.normal));
                        }
                    }
                }
                if let Some((hit_pos, normal)) = best_hit {
                    origin = hit_pos;
                    yaw = (normal[1].atan2(normal[0]).to_degrees() + 180.0).rem_euclid(360.0);
                    if (spawnflags & 0x2000) != 0 {
                        let horiz = (normal[0] * normal[0] + normal[1] * normal[1]).sqrt();
                        pitch = (-normal[2]).atan2(horiz).to_degrees();
                    }
                }
            }
            if torch_model.is_none()
                && let Some(smd_path) = find_relative_file_ci(d, &["models", "decor", "torch.smd"])
                && let Ok(smd_bytes) = std::fs::read(&smd_path)
                && let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes)
            {
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .map(|tex_name| {
                        let key = tex_name.to_ascii_lowercase();
                        if let Some(&cached) = texture_cache.get(&key) {
                            cached
                        } else {
                            let id = upload_texture(&tex_name).unwrap_or(0);
                            if id != 0 { owned_textures.push(id); }
                            texture_cache.insert(key, id);
                            id
                        }
                    })
                    .unwrap_or(0);
                mesh.prepare_rigid_player_preview();
                torch_model = Some(LoadedPickupModel { mesh, texture_id: tex_id, lighting_diffuse: true });
            }
            torches.push((origin, pitch, yaw));
            target_speakers.push(TargetSpeaker {
                origin,
                noises: vec!["ambient/torch.wav".to_string()],
                volume: 0.5,
                attenuation: 1.0,
                tradius: 0.0,
                randomwait: 0.0,
                spawnflags: 1,
                next_play_time: 0.0,
                last_index: None,
                rng: 1,
                pvs_gated: true,
            });
            if let Some(ref spec) = burn_spec {
                let frames = burn_frames.get_or_insert_with(|| {
                    spec.frames
                        .iter()
                        .map(|name| {
                            let key = name.to_ascii_lowercase();
                            if let Some(&cached) = texture_cache.get(&key) {
                                cached
                            } else {
                                let id = upload_texture(name).unwrap_or(0);
                                if id != 0 { owned_textures.push(id); }
                                texture_cache.insert(key, id);
                                id
                            }
                        })
                        .collect()
                });
                if frames.iter().any(|&id| id != 0) {
                    poly_blends.push(PolyBlendInstance {
                        origin,
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: 0.0,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                        fade_alpha: std::cell::Cell::new(if spec.no_depth_test { 0.0 } else { 1.0 }),
                    });
                }
            }
        }
    }

    let mut impact_anims = ImpactAnimSet::default();
    if let Some(scripts) = scripts.as_ref() {
        let orient_table: Vec<OrientBasis> = scripts
            .get("Orients")
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        let mut load_anim = |name: &str| -> Option<(PolyBlendSpec, Vec<u32>)> {
            let tokens = scripts.get(name)?;
            let spec = parse_poly_blend_spec(tokens, &orient_table)?;
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|f| {
                    let key = f.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(f).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .collect();
            frames.iter().any(|&id| id != 0).then_some((spec, frames))
        };
        for name in ["Explode0", "Explode1", "Explode2", "Explode3", "Explode4", "Explode5", "Explode6"] {
            if let Some(v) = load_anim(name) { impact_anims.explode.push(v); }
        }
        for name in ["PlasmaExp0", "PlasmaExp1", "PlasmaExp2", "PlasmaExp3"] {
            if let Some(v) = load_anim(name) { impact_anims.plasma.push(v); }
        }
        for name in ["smokeGrey0", "smokeGrey1", "smokeGrey2"] {
            if let Some(v) = load_anim(name) { impact_anims.smoke.push(v); }
        }
        impact_anims.beam_blaster = load_anim("polyBeamBlaster0");
        impact_anims.beam_mgun = load_anim("polyBeamMgun0");
        impact_anims.beam_sonic = load_anim("polyBeamSonic0");
        impact_anims.proj_sonic = load_anim("SonicProjectile");
        for name in ["HBExp1", "HBExp2"] {
            if let Some(v) = load_anim(name) { impact_anims.hb_exp.push(v); }
        }
        for name in ["ExpN01", "partExplRocket0", "partExplRocketSpark0"] {
            if let Some(v) = load_anim(name) { impact_anims.rocket_exp.push(v); }
        }
        for name in ["partExplGrenFire0", "partExplGrenSmoke0", "partExplGrenSpark0"] {
            if let Some(v) = load_anim(name) { impact_anims.grenade_exp.push(v); }
        }
        impact_anims.sonic_preshot = load_anim("SonicPreShot");
        impact_anims.tele_out = load_anim("tele_out");
        impact_anims.player_spawn = load_anim("player_spawn");
        impact_anims.pulser_ribbon = load_anim("PulserRibbon");
        drop(load_anim);
        let mut load_sprite_anim = |name: &str, default_size: f32| -> Option<(PolyBlendSpec, Vec<u32>)> {
            let tokens = scripts.get(name)?;
            let mut spec = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table)?;
            spec.width = default_size;
            spec.height = default_size;
            spec.loop_anim = false;
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|f| {
                    let key = f.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(f).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .collect();
            frames.iter().any(|&id| id != 0).then_some((spec, frames))
        };
        for name in ["polyBloodExplode1", "polyBloodExplode2", "polyBloodExplode3", "polyBloodExplode4", "polyBloodExplode5"] {
            if let Some(v) = load_sprite_anim(name, 20.0) { impact_anims.blood.push(v); }
        }
        for name in ["polyOilExplode1", "polyOilExplode2", "polyOilExplode3", "polyOilExplode4", "polyOilExplode5"] {
            if let Some(v) = load_sprite_anim(name, 20.0) { impact_anims.oil.push(v); }
        }
        impact_anims.screen_blood = load_sprite_anim("ScreenBlood0", 20.0);
        for name in ["BloodTrail0", "BloodTrail1"] {
            if let Some(v) = load_sprite_anim(name, 20.0) { impact_anims.blood_trail.push(v); }
        }
        // These effectors have no `ClientEffect` block, only `Layer '0'`.
        impact_anims.proj_blaster = load_sprite_anim("HBFly", 6.0);
        impact_anims.hb_fly_trail = load_sprite_anim("HBfly_trail", 10.0);
        impact_anims.water_bubble = load_sprite_anim("waterBubble0", 3.0);
        impact_anims.hb_wave = load_sprite_anim("HBExpWave", 8.0);
        // ClientEmitEntitySpriteEffect (0x1000f440): ClientCreateSpriteEffect(..., 0x4a, 0x1000, 0.1, 0.0, 10.0, [252/255, 252/255, 252/255, 1.0]).
        impact_anims.friend_sprite = load_sprite_anim("PlSprFriend", 10.0).map(|(mut spec, frames)| {
            spec.tint = [0.988_235, 0.988_235, 0.988_235, 1.0];
            (spec, frames)
        });
        // SonicCloud uses ParticleSpray and ShockWave has no ClientEffect block;
        // parse their Layer '0' textures directly (Lens/flare5_blue and gfx/sonic_splash).
        impact_anims.sonic_cloud = load_sprite_anim("SonicCloud", 10.0).map(|(mut spec, frames)| {
            spec.tint = [0.3, 0.7, 1.0, 1.0];
            (spec, frames)
        });
        impact_anims.shock_wave = load_sprite_anim("ShockWave", 24.0).map(|(mut spec, frames)| {
            spec.tint = [0.6, 0.85, 1.0, 0.75];
            (spec, frames)
        });
        drop(load_sprite_anim);
        if impact_anims.pulser_ribbon.is_none() {
            // `PulserRibbon` in `weapon_actions.ses` has no `ClientEffect` block, only `Layer '0'`.
            let tex_id = upload_texture(b"gfx/pulser_ribbon").unwrap_or(0);
            if tex_id != 0 {
                owned_textures.push(tex_id);
                texture_cache.insert(b"gfx/pulser_ribbon".to_vec(), tex_id);
                let spec = PolyBlendSpec {
                    is_anim: false,
                    width: 1.5,
                    height: 1.5,
                    is_beam: false,
                    orients: vec![OrientBasis::default()],
                    frames: vec![b"gfx/pulser_ribbon".to_vec()],
                    frame_seconds: 0.1,
                    loop_anim: false,
                    blend_src: 1,
                    blend_dst: 1,
                    tint: [1.0; 4],
                    no_depth_test: false,
                    rgb_decay: None,
                    alpha_decay: None,
                    cur_flare: None,
                };
                impact_anims.pulser_ribbon = Some((spec, vec![tex_id]));
            }
        }
        let mut load_spray = |name: &str| -> Option<(ParticleSprayConfig, u32)> {
            let tokens = scripts.get(name)?;
            let cfg = parse_particle_spray_config(tokens)?;
            let tex_id = if let Some(tex_name) = &cfg.texture_name {
                let key = tex_name.to_ascii_lowercase();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(tex_name).unwrap_or(0);
                    if id != 0 { owned_textures.push(id); }
                    texture_cache.insert(key, id);
                    id
                }
            } else {
                0
            };
            Some((cfg, tex_id))
        };
        for name in ["partExplRocket0", "partExplRocketSpark0"] {
            if let Some(s) = load_spray(name) { impact_anims.rocket_sprays.push(s); }
        }
        for name in ["partExplGrenFire0", "partExplGrenSmoke0", "partExplGrenSpark0"] {
            if let Some(s) = load_spray(name) { impact_anims.grenade_sprays.push(s); }
        }
        for name in ["partGrey0", "partGrey1", "partGrey2"] {
            if let Some(s) = load_spray(name) { impact_anims.bullet_sparks.push(s); }
        }
        drop(load_spray);
        let mut load_mark = |name: &str| -> u32 {
            let Some(tokens) = scripts.get(name) else { return 0; };
            let Some(spec) = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table) else { return 0; };
            let Some(first) = spec.frames.first() else { return 0; };
            let key = first.to_ascii_lowercase();
            if let Some(&cached) = texture_cache.get(&key) {
                cached
            } else {
                let id = upload_texture(first).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }
        };
        impact_anims.mark_bullet = load_mark("S/bullet_mrk");
        impact_anims.mark_burn = load_mark("S/burn_med_mrk");
        for name in ["BloodMark0", "BloodMark1", "BloodMark2", "BloodMark3"] {
            let id = load_mark(name);
            if id != 0 { impact_anims.mark_blood.push(id); }
        }
        for name in ["OilMark0", "OilMark1", "OilMark2", "OilMark3"] {
            let id = load_mark(name);
            if id != 0 { impact_anims.mark_oil.push(id); }
        }
        impact_anims.mark_blood_flow = load_mark("markBloodFlow0");
        impact_anims.mark_oil_flow = load_mark("markOilFlow0");
        impact_anims.mark_hb = load_mark("HB_Mark");
        impact_anims.mark_shadow = load_mark("ShadowMark");
        impact_anims.mark_wake = load_mark("WakeMark");
    }

    let mut hand_models = std::array::from_fn(|_| None);
    if let Some(d) = data_dir {
        for (idx, wdef) in WEAPONS.iter().enumerate() {
            let parts: Vec<&str> = std::iter::once("models")
                .chain(wdef.hand_smd.split('/'))
                .collect();
            let Some(smd_path) = find_relative_file_ci(d, &parts) else {
                continue;
            };
            let Ok(smd_bytes) = std::fs::read(&smd_path) else {
                continue;
            };
            let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes) else {
                continue;
            };
            let Some((triangles, flash_triangles)) = held_weapon_triangles(&mesh, wdef.hand_smd) else {
                continue;
            };
            let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                .map(|tex_name| {
                    let key = tex_name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(&tex_name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .unwrap_or(0);
            // The hands/ meshes are player attachments. The camera has a
            // separate, articulated model under models/<weapon>/<weapon>.smd.
            let basename = wdef.hand_smd.rsplit('/').next().unwrap_or("").trim_end_matches(".smd");
            let filename = format!("{basename}.smd");
            let mut view_model = None;
            if let Some(mut view) = find_relative_file_ci(d, &["models", basename, &filename])
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())
                .filter(|model| model.skeleton.is_some())
            {
                if view.prepare_rigid_player_preview() {
                    let skeleton = view.skeleton.as_ref().unwrap();
                    let mut groups = Vec::new();
                    for (bone, &range) in skeleton.vertex_ranges.iter().enumerate() {
                        if range.1 == 0 { continue; }
                        let material = skeleton.bone_materials.get(bone).and_then(Option::as_deref)
                            .unwrap_or(&view.default_effector);
                        let texture = resolve_smd_texture_name(material, scripts.as_ref()).map(|name| {
                            let key = name.to_ascii_lowercase();
                            if let Some(&id) = texture_cache.get(&key) { return id; }
                            let id = upload_texture(&name).unwrap_or(0);
                            if id != 0 { owned_textures.push(id); }
                            texture_cache.insert(key, id);
                            id
                        }).unwrap_or(0);
                        let chrome_texture = std::str::from_utf8(material).ok()
                            .and_then(|name| scripts.as_ref()?.get(name))
                            .filter(|tokens| view_weapon_chrome_layer(tokens))
                            .map(|_| {
                                let key = b"env/chrome".to_vec();
                                if let Some(&id) = texture_cache.get(&key) { return id; }
                                let id = upload_texture(&key).unwrap_or(0);
                                if id != 0 { owned_textures.push(id); }
                                texture_cache.insert(key, id);
                                id
                            }).unwrap_or(0);
                        let mut vertices = Vec::new();
                        for &(face, uvs) in &view.faces {
                            if !crate::renderer::formats::smd::face_in_vertex_range(face, range) { continue; }
                            for (&index, &uv) in face.iter().zip(&uvs) {
                                if view.vertices.get(index as usize).is_some() && view.texcoords.get(uv as usize).is_some() {
                                    vertices.push((index, uv));
                                }
                            }
                        }
                        if !vertices.is_empty() { groups.push(ViewWeaponGroup { texture, chrome_texture, corners: vertices }); }
                    }
                    let animation_file = format!("{basename}.sma");
                    let script_file = format!("{basename}.sms");
                    let action = find_relative_file_ci(d, &["models", basename, &animation_file])
                        .and_then(|path| std::fs::read(path).ok())
                        .and_then(|bytes| crate::renderer::formats::sma::parse_actions(&bytes).ok())
                        .or_else(|| find_relative_file_ci(d, &["models", basename, &script_file])
                            .and_then(|path| std::fs::read_to_string(path).ok())
                            .and_then(|text| crate::renderer::formats::sms_animation::parse_player_actions(&text).ok()))
                        .and_then(|actions| actions.into_iter().next());
                    if !groups.is_empty() { view_model = Some(ViewWeaponModel { mesh: view, action, groups }); }
                }
            }
            let flash_bone_name: &[u8] = if wdef.hand_smd.to_ascii_lowercase().ends_with("machinegun.smd") {
                b"Joint3"
            } else {
                b"Joint2"
            };
            let flash_material = mesh.skeleton.as_ref().and_then(|skel| {
                let bidx = skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(flash_bone_name))?;
                skel.bone_materials.get(bidx).and_then(Option::as_deref)
            }).unwrap_or(&mesh.default_effector);
            let flash_texture_id = resolve_smd_texture_name(flash_material, scripts.as_ref())
                .map(|tex_name| {
                    let key = tex_name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(&tex_name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .unwrap_or(0);
            let flash_blend = std::str::from_utf8(flash_material)
                .ok()
                .and_then(|name| scripts.as_ref()?.get(name))
                .and_then(|tokens| parse_ui_effector_body(tokens).ok())
                .filter(|eff| eff.blend_enabled)
                .map(|eff| (eff.blend_src, eff.blend_dst))
                .unwrap_or((GL_SRC_ALPHA, GL_ONE));
            hand_models[idx] = Some(HeldWeaponModel {
                triangles,
                flash_triangles,
                flash_texture_id,
                flash_blend,
                view: view_model,
                attachment: if mesh.prepare_rigid_player_preview() { Some(mesh) } else { None },
                texture_id: tex_id,
            });
        }
    }

    let display_name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| map_name.to_string());

    let patch_collision = world_patch_collision(&lit.geometry, &collision, first_node, &metadata.submodels);
    let mut load_simple_smd = |rel: &[&str]| -> Option<LoadedPickupModel> {
        let d = data_dir?;
        let smd_path = find_relative_file_ci(d, rel)?;
        let smd_bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let texture_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
            .map(|tex_name| {
                let key = tex_name.to_ascii_lowercase();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(&tex_name).unwrap_or(0);
                    if id != 0 {
                        owned_textures.push(id);
                    }
                    texture_cache.insert(key, id);
                    id
                }
            })
            .unwrap_or(0);
        Some(LoadedPickupModel { mesh, texture_id, lighting_diffuse: true })
    };
    let debris_model = load_simple_smd(&["models", "grenadeDebris.smd"]);
    // g_aClient_gib_media_ids (0x1016da98):
    // Row 0 (human): gib1, gib2, gib9, gib4, gib9, gib4, gib3, gib5
    // Row 1 (lr300): head, body, hand, leg, hand, leg, elbow, shoulder
    let gib_models = [
        "gib1.smd", "gib2.smd", "gib9.smd", "gib4.smd",
        "gib9.smd", "gib4.smd", "gib3.smd", "gib5.smd",
    ]
    .iter()
    .filter_map(|name| load_simple_smd(&["models", "gibs", name]))
    .collect::<Vec<_>>();
    let robot_gib_models = [
        "head.smd", "body.smd", "hand.smd", "leg.smd",
        "hand.smd", "leg.smd", "elbow.smd", "shoulder.smd",
    ]
    .iter()
    .filter_map(|name| load_simple_smd(&["models", "gibs", name]))
    .collect::<Vec<_>>();
    let cartridge_model = load_simple_smd(&["models", "cartridge.smd"]);
    let grenade_model = load_simple_smd(&["models", "level", "grenade.smd"]);
    let rocket_model = load_simple_smd(&["models", "level", "rocket.smd"]);

    let mut load_ctf_flag = |filename: &str, default_color: [f32; 4]| -> Option<LoadedFlagModel> {
        let d = data_dir?;
        let smd_path = find_relative_file_ci(d, &["models", "level", filename])?;
        let smd_bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let color = std::str::from_utf8(&mesh.default_effector).ok()
            .and_then(|eff| scripts.as_ref()?.get(eff))
            .and_then(|tokens| {
                // `EQU.ses` CTF_blueflag / CTF_redflag: `RGBGen 'Fixed' ( r g b )`
                let pos = tokens.windows(2).position(|w| w[0].eq_ignore_ascii_case("rgbgen") && w[1].eq_ignore_ascii_case("fixed"))?;
                if tokens.get(pos + 2)?.as_str() != "(" { return None; }
                let r: f32 = tokens.get(pos + 3)?.parse().ok()?;
                let g: f32 = tokens.get(pos + 4)?.parse().ok()?;
                let b: f32 = tokens.get(pos + 5)?.parse().ok()?;
                Some([r, g, b, 1.0])
            })
            .unwrap_or(default_color);
        let chrome_key = b"env/chrome".to_vec();
        let chrome_texture_id = if let Some(&cached) = texture_cache.get(&chrome_key) {
            cached
        } else {
            let id = upload_texture(b"env/chrome").unwrap_or(0);
            if id != 0 {
                owned_textures.push(id);
            }
            texture_cache.insert(chrome_key, id);
            id
        };
        Some(LoadedFlagModel {
            mesh,
            color,
            chrome_texture_id,
            chrome_alpha: 0.2,
        })
    };
    let ctf_flag_models = [
        load_ctf_flag("blueflag.smd", [0.0, 0.0, 1.0, 1.0]),
        load_ctf_flag("redflag.smd", [1.0, 0.0, 0.0, 1.0]),
    ];
    let dom_mark_models = [
        load_ctf_flag("whitemark.smd", [1.0, 1.0, 1.0, 1.0]),
        load_ctf_flag("bluemark.smd", [16.0 / 255.0, 16.0 / 255.0, 1.0, 1.0]),
        load_ctf_flag("redmark.smd", [1.0, 16.0 / 255.0, 16.0 / 255.0, 1.0]),
    ];

    let smoke_trail_texture = resolve_smd_texture_name(b"smtrail1_sp", scripts.as_ref())
        .map(|tex_name| {
            let key = tex_name.to_ascii_lowercase();
            if let Some(&cached) = texture_cache.get(&key) {
                cached
            } else {
                let id = upload_texture(&tex_name).unwrap_or(0);
                if id != 0 {
                    owned_textures.push(id);
                }
                texture_cache.insert(key, id);
                id
            }
        })
        .unwrap_or(0);

    let dlight_spot_texture = upload_dlight_spot_texture();
    if dlight_spot_texture != 0 {
        owned_textures.push(dlight_spot_texture);
    }

    let mut area_portals = AreaPortalGraph::from_leaves(&collision.leaves);
    for (_, lift) in &mut parsed_lifts {
        if lift.waypoints.is_empty() {
            let bmin = [lift.bounds_min[0] - 1.0, lift.bounds_min[1] - 1.0, lift.bounds_min[2] - 1.0];
            let bmax = [lift.bounds_max[0] + 1.0, lift.bounds_max[1] + 1.0, lift.bounds_max[2] + 1.0];
            lift.portal_areas = collect_box_areas(&collision, first_node, bmin, bmax);
            if lift.portal_open && let Some((a1, a2)) = lift.portal_areas {
                area_portals.set_portal(a1, a2, true);
            }
        }
    }
    for (_, rot) in &mut parsed_rotators {
        if rot.door_target_angle.is_some() {
            let bmin = [rot.bounds_min[0] - 1.0, rot.bounds_min[1] - 1.0, rot.bounds_min[2] - 1.0];
            let bmax = [rot.bounds_max[0] + 1.0, rot.bounds_max[1] + 1.0, rot.bounds_max[2] + 1.0];
            rot.portal_areas = collect_box_areas(&collision, first_node, bmin, bmax);
            if rot.portal_open && let Some((a1, a2)) = rot.portal_areas {
                area_portals.set_portal(a1, a2, true);
            }
        }
    }

    let mut map = LoadedMap {
        name: display_name,
        gravity: worldspawn_gravity(&entities),
        movement: MovementSettings::from_worldspawn(&entities),
        surface_count: surfaces.len(),
        surfaces,
        sky,
        owned_textures,
        purple_fire: purple_fire.map(std::cell::RefCell::new),
        blue_fire: blue_fire.map(std::cell::RefCell::new),
        red_fire: red_fire.map(std::cell::RefCell::new),
        spark_procedures: std::cell::RefCell::new(spark_procedures),
        water_procedures: std::cell::RefCell::new(water_procedures),
        lava: lava_procedure.map(std::cell::RefCell::new),
        collision,
        patch_collision,
        first_node,
        spawn_pos: raw_spawn,
        spawn_yaw,
        bot_spawns,
        team_spawns,
        spawn_cursors: std::array::from_fn(|_| std::cell::Cell::new(0)),
        ctf_bases,
        dom_points,
        dom_scores: [0, 0],
        dom_score_timers: [0.0, 0.0],
        bot_patrol_graph: Vec::new(),
        triangle_count,
        jumppads,
        teleports: Vec::new(),
        teleporter_sprays: std::cell::RefCell::new(teleporter_sprays),
        teleporter_effect_texture,
        particle_sprays: std::cell::RefCell::new(particle_sprays),
        poly_blends,
        sky_planets,
        sun_dir,
        sun_flare,
        sky_texture_infos: lit
            .geometry
            .texture_info
            .iter()
            .enumerate()
            .map(|(i, info)| (info.flags & 4) != 0 || sky_materials.get(i).copied().unwrap_or(false))
            .collect(),
        world_detail,
        impact_anims,
        map_effect_flares,
        break_spray,
        break_flashes: std::cell::RefCell::new(Vec::new()),
        break_seed: std::cell::Cell::new(0x9e37_79b9),
        last_break_sound: None,
        target_speakers,
        surface_materials,
        surface_flags,
        powerup_respawned: false,
        hurts,
        gravity_triggers,
        gravity_controls,
        lifts: parsed_lifts.into_iter().map(|(_, lift)| lift).collect(),
        rotators: parsed_rotators.into_iter().map(|(_, rotator)| rotator).collect(),
        rotator_time: 0.0,
        rotator_triggers,
        effect_triggers,
        trigger_relays,
        pending_triggers: Vec::new(),
        rotator_damage_cooldown: 0.0,
        rotator_one_shots: Vec::new(),
        area_portals,
        locked_pvs_pos: std::cell::Cell::new(None),
        sonic_preshot_start: std::cell::Cell::new(None),
        light_styles,
        base_lightmaps,
        lightmap_ids,
        no_mipmaps_textures,
        style_atlases,
        lightmap_style_refs,
        lightmaps_dirty: std::cell::Cell::new(false),
        last_light_styles_opt: std::cell::Cell::new(true),
        breakables,
        debris_model,
        gib_models,
        robot_gib_models,
        cartridge_model,
        grenade_model,
        rocket_model,
        debris_fragments: std::cell::RefCell::new(Vec::new()),
        pending_brass_sounds: std::cell::RefCell::new(Vec::new()),
        world_effects: std::cell::RefCell::new(Vec::new()),
        curved_effects: std::cell::RefCell::new(Vec::new()),
        screen_blood_until: std::cell::Cell::new(0.0),
        screen_blood_amount: std::cell::Cell::new(5.0),
        screen_blood_offset: std::cell::Cell::new([0.0, 0.0]),
        smoke_trail_texture,
        dlight_spot_texture,
        smoke_puffs: std::cell::RefCell::new(Vec::new()),
        last_flare_time: std::cell::Cell::new(0.0),
        pickup_models,
        pickup_simple_icons,
        pickups,
        torch_model,
        torches,
        trees,
        ctf_flag_models,
        dom_mark_models,
        hand_models,
        local_player_model: None,
        player_corpses: Vec::new(),
        player_corpse_cursor: 0,
        bot_models: Vec::new(),
        bots: Vec::new(),
        visibility,
        light_grid,
        surface_marks: std::cell::RefCell::new(Vec::new()),
        hb_waves: std::cell::RefCell::new(Vec::new()),
        last_time: std::cell::Cell::new(0.0),
        demo_smd_models: HashMap::new(),
        demo_entities: Vec::new(),
    };
    for i in 0..map.pickups.len() {
        let (origin, kind, model_index, drop_to_floor) = {
            let pickup = &map.pickups[i];
            (pickup.origin, pickup.kind, pickup.model_index, pickup.drop_to_floor)
        };
        let mesh = &map.pickup_models[model_index].mesh;
        let (mut min, mut max) = mesh.render_bounds();
        let padding = match kind {
            PickupKind::Health { .. } | PickupKind::Ammo { .. } => [10.0, 10.0, 0.0],
            _ => [16.0; 3],
        };
        for axis in 0..3 {
            min[axis] -= padding[axis];
            max[axis] += padding[axis];
        }
        if matches!(kind, PickupKind::Ammo { .. }) { max[2] = 16.0; }
        map.pickups[i].mins = min;
        map.pickups[i].maxs = max;
        if drop_to_floor {
            let dropped = map.drop_pickup_to_world_and_objects(origin, min, max);
            map.pickups[i].origin = dropped;
        }
    }
    if let (Some(mut bases), Some(flags)) = (map.ctf_bases, ctf_base_spawnflags) {
        for i in 0..2 {
            // `CEntity::ItemDropToWorld` (0x100646a0) drops `CSFlagObject` bounds [-16..16]^3
            // 2000 units down via `ServerTraceBoxWorldAndObjects` unless spawnflag 0x1000 is set.
            if (flags[i] & 0x1000) == 0 {
                if let Ok(hit) = map.trace_world_box(
                    bases[i],
                    [bases[i][0], bases[i][1], bases[i][2] - 2000.0],
                    [-16.0; 3],
                    [16.0; 3],
                ) {
                    if !hit.start_solid && hit.fraction < 1.0 {
                        bases[i][2] -= 2000.0 * hit.fraction;
                    }
                }
            }
        }
        map.ctf_bases = Some(bases);
    }
    map.spawn_pos = map.resolve_spawn_feet(raw_spawn);
    map.bot_spawns = map.bot_spawns.iter().map(|&(p, yaw)| (map.resolve_spawn_feet(p), yaw)).collect();
    map.team_spawns = std::array::from_fn(|team| map.team_spawns[team].iter()
        .map(|&(p, yaw)| (map.resolve_spawn_feet(p), yaw)).collect());
    map.teleports = teleports
        .into_iter()
        .map(|mut tp| {
            tp.dest_origin = map.resolve_spawn_feet(tp.dest_origin);
            tp
        })
        .collect();
    Ok(map)
}

impl LoadedMap {
    /// Returns whether a demo `.smd` model path has already been attempted/cached.
    pub fn has_demo_smd_model(&self, model_name: &str) -> bool {
        self.demo_smd_models.contains_key(&model_name.to_ascii_lowercase())
    }

    /// Loads and caches a single recorded demo `.smd` model under `data_dir/models/`.
    /// Any uploaded GL texture is registered in `owned_textures` for automatic cleanup.
    pub fn load_demo_smd_model<F: FnMut(&[u8]) -> Option<u32>>(
        &mut self,
        data_dir: &Path,
        model_name: &str,
        mut upload_texture: F,
    ) -> bool {
        let key = model_name.to_ascii_lowercase();
        if let Some(existing) = self.demo_smd_models.get(&key) {
            return existing.is_some();
        }
        let mut parts: Vec<&str> = vec!["models"];
        for seg in model_name.split(['/', '\\']) {
            if seg.is_empty() || seg == "." || seg == ".." {
                continue;
            }
            parts.push(seg);
        }
        if parts.len() <= 1 || !key.ends_with(".smd") {
            self.demo_smd_models.insert(key, None);
            return false;
        }
        let scripts = EffectorScriptIndex::scan_directory(data_dir).ok();
        let loaded = find_relative_file_ci(data_dir, &parts)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())
            .map(|mut mesh| {
                mesh.prepare_rigid_player_preview();
                let texture_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .and_then(|tex_name| upload_texture(&tex_name))
                    .unwrap_or(0);
                if texture_id != 0 {
                    self.owned_textures.push(texture_id);
                }
                LoadedPickupModel { mesh, texture_id, lighting_diffuse: true }
            });
        let ok = loaded.is_some();
        self.demo_smd_models.insert(key, loaded);
        ok
    }
}

