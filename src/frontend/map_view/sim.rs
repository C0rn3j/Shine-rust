//! Map simulation facade: hitscan result, AABB helpers, and cohesive `LoadedMap` submodules.

mod combat;
mod corpses;
mod nav_paths;
mod physics_pickups;
mod rotators;
mod spawns;
mod world_movers;

#[cfg(test)]
pub(super) use super::sim_bots::*;
pub(crate) use nav_paths::*;
#[cfg(feature = "frontend")]
pub(super) use spawns::load_player_model_for_team_layered;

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

/// Result of a multi-player closest-hit hitscan trace (either world/bot/corpse/brush or another human player).
#[derive(Clone, Copy, Debug)]
pub enum MultiHitscanHit {
    World(HitscanHit),
    Player {
        target: crate::engine::sim::PlayerId,
        damage: i32,
        kick: i32,
        hit_pos: [f32; 3],
        hit_normal: [f32; 3],
    },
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
