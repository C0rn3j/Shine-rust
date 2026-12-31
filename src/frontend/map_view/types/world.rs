//! Physics constants, triggers, area portals, lifts, rotators, pickups, domination, and projectiles.

use crate::renderer::formats::slv::CollisionData;
use super::super::loader_entities::*;
use super::*;


pub const PLAYER_RADIUS: f32 = 16.0;
// Default standing bounds in ShineEng 0x101221a0: [-16,-16,0]..[16,16,64].
pub const PLAYER_HEIGHT: f32 = 64.0;
// SetPlayerMovementBounds (player_move.cpp:614): maxs[2] = g_playerHullMaxs[2] * 0.5f.
pub const PLAYER_CROUCH_HEIGHT: f32 = PLAYER_HEIGHT * 0.5;
// ShineEng RespawnClientEntity (0x10117a80) and player_move.cpp:394,600,618:
// viewHeight = 55 standing, 35 crouching (player_move.cpp:615).
pub const PLAYER_EYE_HEIGHT: f32 = 55.0;
pub const PLAYER_CROUCH_EYE_HEIGHT: f32 = 35.0;
// ShineEng 0x10116dc1 sets the death deadline to server time + 2 seconds;
// ServerProcessClientMoveCommand tests current time strictly after it.
pub(in crate::frontend::map_view) const BOT_RESPAWN_DELAY: f32 = 2.0;
// ServerProcessClientMoveCommand passes this mask to player movement.
pub(in crate::frontend::map_view) const CONTENTS_SOLID_MASK: u32 = crate::renderer::formats::slv::PLAYER_MOVE_MASK;
pub(in crate::frontend::map_view) const CONTENTS_LAVA: u32 = 0x8;
pub(in crate::frontend::map_view) const CONTENTS_SLIME: u32 = 0x10;
pub(in crate::frontend::map_view) const CONTENTS_WATER: u32 = 0x20;
pub(in crate::frontend::map_view) const CONTENTS_LIQUID_MASK: u32 = CONTENTS_LAVA | CONTENTS_SLIME | CONTENTS_WATER;
pub(in crate::frontend::map_view) const CONTENTS_LADDER: u32 = 0x2000_0000;
/// Skip ground friction when standing on this surface (OG PlayerApplyMovementFriction 0x1011f9f0).
pub(in crate::frontend::map_view) const SURF_SLICK: u32 = 0x02;
pub(in crate::frontend::map_view) const SURF_NODRAW: u32 = 0x80;

// ServerObjectGetCollisionModel builds a six-plane hull for non-BSP
// objects. Keep the native player's existing one-unit vertical inset for the
// moving box; the target uses its full standing bounds.
pub(in crate::frontend::map_view) fn trace_actor_box(start: [f32; 3], end: [f32; 3], feet: [f32; 3])
    -> Option<crate::renderer::formats::slv::BrushTrace>
{
    trace_box_against_actor(start, end, feet,
        [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0],
        [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0])
}

pub(in crate::frontend::map_view) fn trace_box_against_actor(start: [f32; 3], end: [f32; 3], feet: [f32; 3],
    moving_min: [f32; 3], moving_max: [f32; 3])
    -> Option<crate::renderer::formats::slv::BrushTrace>
{
    trace_box_against_actor_hull(start, end, feet, PLAYER_RADIUS, 0.0, moving_min, moving_max)
}

pub(in crate::frontend::map_view) fn trace_box_against_actor_hull(
    start: [f32; 3],
    end: [f32; 3],
    feet: [f32; 3],
    other_radius: f32,
    other_min_z: f32,
    moving_min: [f32; 3],
    moving_max: [f32; 3],
) -> Option<crate::renderer::formats::slv::BrushTrace> {
    use crate::renderer::formats::slv::{Plane, trace_convex_brush};
    let min = [feet[0] - other_radius, feet[1] - other_radius, feet[2] + other_min_z];
    let max = [feet[0] + other_radius, feet[1] + other_radius, feet[2] + PLAYER_HEIGHT];
    let planes: [Plane; 6] = std::array::from_fn(|i| {
        let axis = i / 2;
        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut normal = [0.0; 3];
        normal[axis] = sign;
        Plane { normal, distance: if sign > 0.0 { max[axis] } else { -min[axis] },
            source_type: axis as i32, sign_bits: 0 }
    });
    trace_convex_brush(&planes, start, end, moving_min, moving_max)
}

pub(in crate::frontend::map_view) fn nearest_projectile_actor(start: [f32; 3], end: [f32; 3], wall_fraction: f32,
    actors: impl Iterator<Item = (usize, [f32; 3])>) -> Option<(usize, f32)>
{
    actors.filter_map(|(index, feet)| {
        let hit = trace_box_against_actor(start, end, feet, [-4.0; 3], [4.0; 3])?;
        let fraction = if hit.start_solid { 0.0 } else { hit.fraction };
        (fraction < wall_fraction).then_some((index, fraction))
    }).min_by(|a, b| a.1.total_cmp(&b.1))
}

#[derive(Clone, Debug)]
pub struct JumpPadTrigger {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub velocity: [f32; 3],
    pub continuous_push: bool,
}

#[derive(Clone, Debug)]
pub struct TeleportTrigger {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub dest_origin: [f32; 3],
    pub dest_yaw: f32,
    pub max_speed: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct HurtTrigger {
    pub bypass_armor: bool,
    pub next_touch: std::cell::Cell<f32>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub damage: i32,
    pub interval: f32,
    pub active: bool,
    pub targetname: Option<String>,
    pub toggleable: bool,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct GravityTrigger {
    pub(in crate::frontend::map_view) bounds_min: [f32; 3],
    pub(in crate::frontend::map_view) bounds_max: [f32; 3],
    pub(in crate::frontend::map_view) gravity: f32,
    pub(in crate::frontend::map_view) active: bool,
    pub(in crate::frontend::map_view) targetname: Option<String>,
}

/// Preview of moving func_door brushes.
/// Timing and obstruction handling are approximations, not an engine port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::frontend::map_view) struct MoverSoundSet {
    pub(in crate::frontend::map_view) sound_start: Option<String>,
    pub(in crate::frontend::map_view) sound_run: Option<String>,
    pub(in crate::frontend::map_view) sound_stop: Option<String>,
    pub(in crate::frontend::map_view) sound_idle: Option<String>,
}

/// Lowercase OG default mover/door sound cvar names backed by [`DoorSoundDefaults`].
pub const DOOR_SOUND_CVAR_NAMES: &[&str] = &[
    "g_defaultdoorblocksound",
    "g_defaultdoorrunsound",
    "g_defaultdoorstaisound",
    "g_defaultdoorstartsound",
    "g_defaultdoorstopsound",
    "g_usedefaultmgmsounds",
];

/// Default door/mover sounds matching OG `ShineEng.dll` `g_DefaultDoor*` & `g_usedefaultMGMsounds`.
#[derive(Clone, Debug)]
pub struct DoorSoundDefaults {
    pub use_default_mgm_sounds: bool,
    pub start: String,
    pub run: String,
    pub stop: String,
    pub block: String,
    pub stay: String,
}

impl Default for DoorSoundDefaults {
    fn default() -> Self {
        Self {
            use_default_mgm_sounds: true,
            start: "elevator/fast_platf_start.wav".to_string(),
            run: "elevator/fast_platf_go.wav".to_string(),
            stop: "elevator/fast_platf_end.wav".to_string(),
            block: String::new(),
            stay: String::new(),
        }
    }
}

impl DoorSoundDefaults {
    pub fn query_cvar(&self, name: &str) -> Option<(&'static str, String, &'static str)> {
        let lower = name.to_ascii_lowercase();
        let (canonical, val, default) = match lower.as_str() {
            "g_usedefaultmgmsounds" => ("g_usedefaultMGMsounds", i32::from(self.use_default_mgm_sounds).to_string(), "1"),
            "g_defaultdoorstartsound" => ("g_DefaultDoorStartSound", self.start.clone(), "elevator/fast_platf_start.wav"),
            "g_defaultdoorrunsound" => ("g_DefaultDoorRunSound", self.run.clone(), "elevator/fast_platf_go.wav"),
            "g_defaultdoorstopsound" => ("g_DefaultDoorStopSound", self.stop.clone(), "elevator/fast_platf_end.wav"),
            "g_defaultdoorblocksound" => ("g_DefaultDoorBlockSound", self.block.clone(), ""),
            "g_defaultdoorstaisound" => ("g_DefaultDoorStaiSound", self.stay.clone(), ""),
            _ => return None,
        };
        Some((canonical, val, default))
    }

    pub fn set_cvar(&mut self, name: &str, raw: &str) -> Option<Result<(&'static str, String), &'static str>> {
        let lower = name.to_ascii_lowercase();
        let trimmed = raw.trim().trim_matches('"');
        match lower.as_str() {
            "g_usedefaultmgmsounds" => Some(match trimmed.parse::<i32>() {
                Ok(v) => {
                    self.use_default_mgm_sounds = v != 0;
                    Ok(("g_usedefaultMGMsounds", i32::from(self.use_default_mgm_sounds).to_string()))
                }
                Err(_) => Err("Usage: g_usedefaultMGMsounds <0|1>"),
            }),
            "g_defaultdoorstartsound" => {
                self.start = trimmed.to_string();
                Some(Ok(("g_DefaultDoorStartSound", self.start.clone())))
            }
            "g_defaultdoorrunsound" => {
                self.run = trimmed.to_string();
                Some(Ok(("g_DefaultDoorRunSound", self.run.clone())))
            }
            "g_defaultdoorstopsound" => {
                self.stop = trimmed.to_string();
                Some(Ok(("g_DefaultDoorStopSound", self.stop.clone())))
            }
            "g_defaultdoorblocksound" => {
                self.block = trimmed.to_string();
                Some(Ok(("g_DefaultDoorBlockSound", self.block.clone())))
            }
            "g_defaultdoorstaisound" => {
                self.stay = trimmed.to_string();
                Some(Ok(("g_DefaultDoorStaiSound", self.stay.clone())))
            }
            _ => None,
        }
    }
}

pub(in crate::frontend::map_view) fn parse_mover_sounds(ent: &ParsedEntity<'_>, use_door_defaults: bool) -> MoverSoundSet {
    // InitializeDoorEntityOnSpawn (0x1006f970) treats "none" (case-insensitive) as an explicit
    // silence override that suppresses the g_usedefaultMGMsounds fallback.
    let pick = |keys: &[&str], default: Option<&str>| -> Option<String> {
        if let Some(raw) = keys.iter().find_map(|k| ent.get(k)) {
            let trimmed = raw.trim();
            if trimmed.eq_ignore_ascii_case("none") {
                return None;
            }
            if let Some(sound) = normalize_speaker_sound(trimmed) {
                return Some(sound);
            }
        }
        use_door_defaults.then(|| default.map(str::to_string)).flatten()
    };
    let sound_start = pick(&["startsound", "sound_start"], Some("elevator/fast_platf_start.wav"));
    let sound_run = pick(&["runsound", "sound", "sound_run"], Some("elevator/fast_platf_go.wav"));
    let sound_stop = pick(&["stopsound", "sound_stop", "sound_end"], Some("elevator/fast_platf_end.wav"));
    let sound_idle = pick(&["staysound", "staisound", "sound_idle"], None);
    MoverSoundSet { sound_start, sound_run, sound_stop, sound_idle }
}

#[derive(Clone, Debug, Default)]
pub(in crate::frontend::map_view) struct AreaPortalGraph {
    pub(in crate::frontend::map_view) num_areas: usize,
    pub(in crate::frontend::map_view) connections: Vec<i32>,
    pub(in crate::frontend::map_view) area_flood: Vec<usize>,
}

impl AreaPortalGraph {
    pub(in crate::frontend::map_view) fn from_leaves(leaves: &[crate::renderer::formats::slv::Leaf]) -> Self {
        let num_areas = leaves.iter().map(|l| l.area).filter(|&a| a >= 0).max().map_or(0, |m| m as usize + 1);
        let mut graph = Self {
            num_areas,
            connections: vec![0; num_areas * num_areas],
            area_flood: vec![0; num_areas],
        };
        graph.rebuild_flood();
        graph
    }

    pub(in crate::frontend::map_view) fn rebuild_flood(&mut self) {
        self.area_flood.fill(0);
        let mut flood_id = 0usize;
        let mut stack = Vec::new();
        for start in 0..self.num_areas {
            if self.area_flood[start] != 0 {
                continue;
            }
            flood_id += 1;
            self.area_flood[start] = flood_id;
            stack.push(start);
            while let Some(a) = stack.pop() {
                for b in 0..self.num_areas {
                    if self.area_flood[b] == 0 && self.connections[a * self.num_areas + b] > 0 {
                        self.area_flood[b] = flood_id;
                        stack.push(b);
                    }
                }
            }
        }
    }

    pub(in crate::frontend::map_view) fn set_portal(&mut self, a: usize, b: usize, open: bool) {
        if a >= self.num_areas || b >= self.num_areas || a == b {
            return;
        }
        let delta = if open { 1 } else { -1 };
        let idx1 = a * self.num_areas + b;
        let idx2 = b * self.num_areas + a;
        self.connections[idx1] = (self.connections[idx1] + delta).max(0);
        self.connections[idx2] = (self.connections[idx2] + delta).max(0);
        self.rebuild_flood();
    }

    pub(in crate::frontend::map_view) fn areas_connected(&self, a: i32, b: i32) -> bool {
        if self.num_areas <= 1 {
            return true;
        }
        if a < 0 || b < 0 {
            return false;
        }
        let (a, b) = (a as usize, b as usize);
        if a >= self.num_areas || b >= self.num_areas {
            return true;
        }
        self.area_flood[a] == self.area_flood[b]
    }
}

pub(in crate::frontend::map_view) fn collect_box_areas(
    collision: &CollisionData,
    node_idx: i32,
    box_min: [f32; 3],
    box_max: [f32; 3],
) -> Option<(usize, usize)> {
    let mut stack = vec![node_idx];
    let mut areas = [None, None];
    while let Some(idx) = stack.pop() {
        if idx < 0 {
            let leaf_idx = (!idx) as usize;
            if let Some(leaf) = collision.leaves.get(leaf_idx) && leaf.area >= 0 {
                let area = leaf.area as usize;
                if areas[0].is_none() {
                    areas[0] = Some(area);
                } else if areas[0] != Some(area) && areas[1].is_none() {
                    areas[1] = Some(area);
                    return Some((areas[0].unwrap(), area));
                }
            }
            continue;
        }
        let Some(node) = collision.nodes.get(idx as usize) else { continue; };
        let Some(plane) = collision.planes.get(node.plane) else { continue; };
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        for axis in 0..3 {
            if plane.normal[axis] >= 0.0 {
                lo += plane.normal[axis] * box_min[axis];
                hi += plane.normal[axis] * box_max[axis];
            } else {
                lo += plane.normal[axis] * box_max[axis];
                hi += plane.normal[axis] * box_min[axis];
            }
        }
        if hi >= plane.distance {
            stack.push(node.children[0]);
        }
        if lo <= plane.distance {
            stack.push(node.children[1]);
        }
    }
    None
}

#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::map_view) struct TrainWaypoint {
    pub(in crate::frontend::map_view) pos: [f32; 3],
    pub(in crate::frontend::map_view) wait: f32,
    pub(in crate::frontend::map_view) teleport: bool,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct Lift {
    pub(in crate::frontend::map_view) submodel: usize,
    pub(in crate::frontend::map_view) demo_translation: Option<[f32; 3]>,
    pub(in crate::frontend::map_view) targetname: Option<String>,
    pub(in crate::frontend::map_view) target: Option<String>,
    pub(in crate::frontend::map_view) spawnflags: u32,
    pub(in crate::frontend::map_view) first_node: i32,
    pub(in crate::frontend::map_view) initial_bounds_min: [f32; 3],
    pub(in crate::frontend::map_view) bounds_min: [f32; 3],
    pub(in crate::frontend::map_view) bounds_max: [f32; 3],
    pub(in crate::frontend::map_view) trigger_min: [f32; 3],
    pub(in crate::frontend::map_view) trigger_max: [f32; 3],
    pub(in crate::frontend::map_view) extra_triggers: Vec<([f32; 3], [f32; 3])>,
    pub(in crate::frontend::map_view) wait: f32,
    pub(in crate::frontend::map_view) distance: f32,
    pub(in crate::frontend::map_view) direction: [f32; 3],
    pub(in crate::frontend::map_view) automatic: bool,
    pub(in crate::frontend::map_view) speed: f32,
    pub(in crate::frontend::map_view) offset: f32,
    pub(in crate::frontend::map_view) phase: LiftPhase,
    pub(in crate::frontend::map_view) sounds: MoverSoundSet,
    pub(in crate::frontend::map_view) waypoints: Vec<TrainWaypoint>,
    pub(in crate::frontend::map_view) waypoint_idx: usize,
    pub(in crate::frontend::map_view) waypoint_wait: f32,
    /// Single-precision server time, leg deadline and integrated brush origin.
    pub(in crate::frontend::map_view) train_time: f32,
    pub(in crate::frontend::map_view) train_leg: Option<(f32, [f32; 3])>,
    pub(in crate::frontend::map_view) correction: Option<(f32, f32)>,
    /// Single-precision door/plat mover timing (`StepMoverTowardTarget` `0x10073870`).
    pub(in crate::frontend::map_view) door_time: f32,
    pub(in crate::frontend::map_view) door_leg: Option<(f32, f32)>,
    pub(in crate::frontend::map_view) door_correction: Option<(f32, f32)>,
    /// Next time this lift's trigger may fire (`0x1007006a` / `0x1011a410`).
    pub(in crate::frontend::map_view) trigger_cooldown_until: f32,
    pub(in crate::frontend::map_view) trigger_cooldown_sec: f32,
    /// Block/crush damage from `dmg` keyvalue (OG `func_train` defaults to 100.0 unless spawnflags & 4).
    pub(in crate::frontend::map_view) damage: f32,
    /// Cooldown until next blocked damage tick (OG `HandleTrainBlockedDamage`: 0.5s).
    pub(in crate::frontend::map_view) damage_cooldown: f32,
    pub(in crate::frontend::map_view) portal_areas: Option<(usize, usize)>,
    pub(in crate::frontend::map_view) portal_open: bool,
}

impl Lift {
    pub(in crate::frontend::map_view) fn displacement(&self) -> [f32; 3] {
        self.demo_translation.unwrap_or_else(|| self.direction.map(|d| d * self.offset))
    }

    pub(in crate::frontend::map_view) fn translation(&self) -> [f32; 3] {
        if let Some(t) = self.demo_translation { return t; }
        [
            (self.bounds_min[0] - self.initial_bounds_min[0]) + self.direction[0] * self.offset,
            (self.bounds_min[1] - self.initial_bounds_min[1]) + self.direction[1] * self.offset,
            (self.bounds_min[2] - self.initial_bounds_min[2]) + self.direction[2] * self.offset,
        ]
    }
}

// Preview: timing, pushing and damage are approximate.
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct RotatingBrush {
    pub(in crate::frontend::map_view) submodel: usize,
    pub(in crate::frontend::map_view) targetname: Option<String>,
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) axis: [f32; 3],
    pub(in crate::frontend::map_view) speed: f32,
    pub(in crate::frontend::map_view) starts_on: bool,
    pub(in crate::frontend::map_view) active: bool,
    pub(in crate::frontend::map_view) base_angle: f32,
    pub(in crate::frontend::map_view) changed_at: f32,
    pub(in crate::frontend::map_view) simulation_time: Option<f32>,
    pub(in crate::frontend::map_view) damage: i32,
    pub(in crate::frontend::map_view) first_node: i32,
    pub(in crate::frontend::map_view) bounds_min: [f32; 3],
    pub(in crate::frontend::map_view) bounds_max: [f32; 3],
    pub(in crate::frontend::map_view) sounds: MoverSoundSet,
    pub(in crate::frontend::map_view) door_target_angle: Option<f32>,
    pub(in crate::frontend::map_view) door_wait: f32,
    pub(in crate::frontend::map_view) door_phase: LiftPhase,
    pub(in crate::frontend::map_view) door_angle: f32,
    pub(in crate::frontend::map_view) door_automatic: bool,
    pub(in crate::frontend::map_view) trigger_min: [f32; 3],
    pub(in crate::frontend::map_view) trigger_max: [f32; 3],
    pub(in crate::frontend::map_view) portal_areas: Option<(usize, usize)>,
    pub(in crate::frontend::map_view) portal_open: bool,
}

impl RotatingBrush {
    pub(in crate::frontend::map_view) fn angle(&self, time: f32) -> f32 {
        self.angle_at(self.simulation_time.unwrap_or(time))
    }

    pub(in crate::frontend::map_view) fn angle_at(&self, time: f32) -> f32 {
        if self.door_target_angle.is_some() {
            return self.door_angle;
        }
        let elapsed = if self.active && time.is_finite() { (time - self.changed_at).max(0.0) } else { 0.0 };
        ((self.base_angle as f64 + elapsed as f64 * self.speed as f64) % 360.0) as f32
    }

    pub(in crate::frontend::map_view) fn toggle(&mut self, time: f32) {
        if self.door_target_angle.is_some() {
            self.door_phase = match self.door_phase {
                LiftPhase::Bottom | LiftPhase::Down => LiftPhase::Up,
                LiftPhase::Waiting(_) | LiftPhase::Up => LiftPhase::Down,
            };
            self.active = !matches!(self.door_phase, LiftPhase::Bottom);
            return;
        }
        self.base_angle = self.angle(time);
        self.changed_at = self.simulation_time.unwrap_or(time);
        self.active = !self.active;
    }

    pub(in crate::frontend::map_view) fn transform_point(&self, p: [f32; 3], time: f32) -> [f32; 3] {
        let p = self.rotate_vector(p, time, false);
        std::array::from_fn(|i| self.origin[i] + p[i])
    }

    pub(in crate::frontend::map_view) fn rotate_vector(&self, p: [f32; 3], time: f32, inverse: bool) -> [f32; 3] {
        let angle = self.angle(time) * if inverse { -1.0 } else { 1.0 };
        let (s, c) = angle.to_radians().sin_cos();
        let [x, y, z] = self.axis;
        let dot = x*p[0] + y*p[1] + z*p[2];
        let cross = [y*p[2]-z*p[1], z*p[0]-x*p[2], x*p[1]-y*p[0]];
        std::array::from_fn(|i| p[i]*c + cross[i]*s + self.axis[i]*dot*(1.0-c))
    }

    pub(in crate::frontend::map_view) fn local_point(&self, p: [f32; 3], time: f32) -> [f32; 3] {
        self.rotate_vector(std::array::from_fn(|i| p[i] - self.origin[i]), time, true)
    }

    pub(in crate::frontend::map_view) fn rotate_point_by_delta(&self, p: [f32; 3], delta_deg: f32) -> [f32; 3] {
        let rel: [f32; 3] = std::array::from_fn(|i| p[i] - self.origin[i]);
        let (s, c) = delta_deg.to_radians().sin_cos();
        let [x, y, z] = self.axis;
        let dot = x * rel[0] + y * rel[1] + z * rel[2];
        let cross = [y * rel[2] - z * rel[1], z * rel[0] - x * rel[2], x * rel[1] - y * rel[0]];
        std::array::from_fn(|i| self.origin[i] + rel[i] * c + cross[i] * s + self.axis[i] * dot * (1.0 - c))
    }
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct RotatorTrigger {
    pub(in crate::frontend::map_view) bounds_min: [f32; 3],
    pub(in crate::frontend::map_view) bounds_max: [f32; 3],
    pub(in crate::frontend::map_view) targets: Vec<usize>,
    pub(in crate::frontend::map_view) inside: bool,
}

pub(in crate::frontend::map_view) fn rotator_box_contents(collision: &CollisionData, rot: &RotatingBrush,
    min: [f32; 3], max: [f32; 3], time: f32) -> u32
{
    // Conservative enclosure of the inverse-rotated player box.
    let mut local_min = [f32::INFINITY; 3];
    let mut local_max = [f32::NEG_INFINITY; 3];
    for mask in 0..8 {
        let corner = std::array::from_fn(|i| if mask & (1 << i) == 0 { min[i] } else { max[i] });
        let local = rot.local_point(corner, time);
        for i in 0..3 {
            local_min[i] = local_min[i].min(local[i]);
            local_max[i] = local_max[i].max(local[i]);
        }
    }
    if (0..3).all(|i| local_max[i] > rot.bounds_min[i] && local_min[i] < rot.bounds_max[i]) {
        collision.box_contents(local_min, local_max, rot.first_node).unwrap_or(0)
    } else { 0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::map_view) enum LiftPhase { Bottom, Up, Waiting(f32), Down }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoorSounds {
    pub started: bool,
    pub moving: bool,
    pub stopped: bool,
    pub one_shots: Vec<(String, [f32; 3])>,
    pub active_loops: Vec<(String, [f32; 3])>,
    pub crush_damage: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerupKind {
    Fatality,
    Protector,
    Boomer,
    Pack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    Health { amount: i32, overheal: bool },
    Armor { amount: i32, max_armor: i32 },
    Weapon { weapon_idx: usize, ammo_amount: i32 },
    Ammo { weapon_idx: usize, amount: i32 },
    Powerup(PowerupKind),
    Medipack,
}

/// Lowercase OG `i_*` item respawn cvar names backed by [`ItemRespawnSettings`].
pub const ITEM_RESPAWN_CVAR_NAMES: &[&str] = &[
    "i_respawn_ammo",
    "i_respawn_armor",
    "i_respawn_health",
    "i_respawn_holdable",
    "i_respawn_medipack",
    "i_respawn_megalealth",
    "i_respawn_powerup",
    "i_respawn_rlauncher",
    "i_respawn_sonic",
    "i_respawn_weapon",
    "i_team_weapon",
];

/// Item respawn timers matching OG `ShineEng.dll` `i_Respawn_*` / `i_Team_Weapon` cvars.
#[derive(Clone, Copy, Debug)]
pub struct ItemRespawnSettings {
    pub armor: f32,
    pub team_weapon: f32,
    pub health: f32,
    pub ammo: f32,
    pub holdable: f32,
    pub megahealth: f32,
    pub medipack: f32,
    pub powerup: f32,
    pub weapon: f32,
    pub rlauncher: f32,
    pub sonic: f32,
}

impl Default for ItemRespawnSettings {
    fn default() -> Self {
        Self {
            armor: 20.0,
            team_weapon: 30.0,
            health: 30.0,
            ammo: 30.0,
            holdable: 60.0,
            megahealth: 120.0,
            medipack: 30.0,
            powerup: 120.0,
            weapon: 30.0,
            rlauncher: 10.0,
            sonic: 90.0,
        }
    }
}

impl ItemRespawnSettings {
    pub fn query_cvar(&self, name: &str) -> Option<(&'static str, String, &'static str)> {
        let lower = name.to_ascii_lowercase();
        let (canonical, val, default) = match lower.as_str() {
            "i_respawn_armor" => ("i_Respawn_Armor", self.armor, "20"),
            "i_team_weapon" => ("i_Team_Weapon", self.team_weapon, "30"),
            "i_respawn_health" => ("i_Respawn_Health", self.health, "30"),
            "i_respawn_ammo" => ("i_Respawn_Ammo", self.ammo, "30"),
            "i_respawn_holdable" => ("i_Respawn_Holdable", self.holdable, "60"),
            "i_respawn_megalealth" => ("i_Respawn_Megalealth", self.megahealth, "120"),
            "i_respawn_medipack" => ("i_Respawn_MediPack", self.medipack, "30"),
            "i_respawn_powerup" => ("i_Respawn_PowerUp", self.powerup, "120"),
            "i_respawn_weapon" => ("i_Respawn_Weapon", self.weapon, "30"),
            "i_respawn_rlauncher" => ("i_Respawn_RLauncher", self.rlauncher, "10"),
            "i_respawn_sonic" => ("i_Respawn_Sonic", self.sonic, "90"),
            _ => return None,
        };
        Some((canonical, val.to_string(), default))
    }

    pub fn set_cvar(&mut self, name: &str, raw: &str) -> Option<Result<(&'static str, String), &'static str>> {
        let lower = name.to_ascii_lowercase();
        let (canonical, slot, usage): (&'static str, &mut f32, &'static str) = match lower.as_str() {
            "i_respawn_armor" => ("i_Respawn_Armor", &mut self.armor, "Usage: i_Respawn_Armor <float >= 0>"),
            "i_team_weapon" => ("i_Team_Weapon", &mut self.team_weapon, "Usage: i_Team_Weapon <float >= 0>"),
            "i_respawn_health" => ("i_Respawn_Health", &mut self.health, "Usage: i_Respawn_Health <float >= 0>"),
            "i_respawn_ammo" => ("i_Respawn_Ammo", &mut self.ammo, "Usage: i_Respawn_Ammo <float >= 0>"),
            "i_respawn_holdable" => ("i_Respawn_Holdable", &mut self.holdable, "Usage: i_Respawn_Holdable <float >= 0>"),
            "i_respawn_megalealth" => ("i_Respawn_Megalealth", &mut self.megahealth, "Usage: i_Respawn_Megalealth <float >= 0>"),
            "i_respawn_medipack" => ("i_Respawn_MediPack", &mut self.medipack, "Usage: i_Respawn_MediPack <float >= 0>"),
            "i_respawn_powerup" => ("i_Respawn_PowerUp", &mut self.powerup, "Usage: i_Respawn_PowerUp <float >= 0>"),
            "i_respawn_weapon" => ("i_Respawn_Weapon", &mut self.weapon, "Usage: i_Respawn_Weapon <float >= 0>"),
            "i_respawn_rlauncher" => ("i_Respawn_RLauncher", &mut self.rlauncher, "Usage: i_Respawn_RLauncher <float >= 0>"),
            "i_respawn_sonic" => ("i_Respawn_Sonic", &mut self.sonic, "Usage: i_Respawn_Sonic <float >= 0>"),
            _ => return None,
        };
        match raw.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
            Some(v) => {
                *slot = v;
                Some(Ok((canonical, v.to_string())))
            }
            None => Some(Err(usage)),
        }
    }
}

impl PickupKind {
    /// Original `GetItemRespawnDurationById` (`0x10064760`) / `i_Respawn_*` cvar defaults.
    pub fn respawn_delay(&self) -> f32 {
        self.respawn_delay_with(&ItemRespawnSettings::default(), false)
    }

    /// Item respawn delay parameterized by live [`ItemRespawnSettings`] and team mode.
    pub fn respawn_delay_with(&self, cfg: &ItemRespawnSettings, team_game: bool) -> f32 {
        match self {
            PickupKind::Armor { .. } => cfg.armor,
            PickupKind::Health { amount, overheal } => {
                if *overheal || *amount >= 100 { cfg.megahealth } else { cfg.health }
            }
            PickupKind::Ammo { .. } => cfg.ammo,
            PickupKind::Medipack => cfg.medipack,
            PickupKind::Weapon { weapon_idx: 5, .. } => cfg.rlauncher,
            PickupKind::Weapon { weapon_idx: 8, .. } => cfg.sonic,
            PickupKind::Weapon { .. } => if team_game { cfg.team_weapon } else { cfg.weapon },
            PickupKind::Powerup(PowerupKind::Pack) => cfg.holdable,
            PickupKind::Powerup(_) => cfg.powerup,
        }
    }

    /// Original `ShineEng.dll` entity classname corresponding to this pickup kind.
    pub fn og_classname(&self) -> &'static str {
        match self {
            PickupKind::Medipack => "item_medipack",
            PickupKind::Health { amount, overheal } => {
                if *overheal || *amount >= 100 {
                    "item_health_mega"
                } else if *amount >= 25 {
                    "item_health_large"
                } else if *amount >= 10 {
                    "item_health"
                } else {
                    "item_health_small"
                }
            }
            PickupKind::Armor { amount, .. } => {
                if *amount >= 100 {
                    "item_armor_body"
                } else if *amount >= 50 {
                    "item_armor_combat"
                } else {
                    "item_armor_jacket"
                }
            }
            PickupKind::Weapon { weapon_idx, .. } => match weapon_idx {
                1 => "weapon_machinegun",
                2 => "weapon_shotgun",
                3 => "weapon_grenadelauncher",
                4 => "weapon_railgun",
                5 => "weapon_rocketlauncher",
                6 => "weapon_hyperblaster",
                7 => "weapon_elektra",
                8 => "weapon_supersonic",
                _ => "weapon_pistol",
            },
            PickupKind::Ammo { weapon_idx, .. } => match weapon_idx {
                1 | 7 => "ammo_bullets",
                2 => "ammo_shells",
                3 => "ammo_grenades",
                4 => "ammo_slugs",
                5 => "ammo_rockets",
                6 | 8 => "ammo_cells",
                _ => "ammo_other",
            },
            PickupKind::Powerup(PowerupKind::Protector) => "item_protector",
            PickupKind::Powerup(PowerupKind::Boomer) => "item_boomer",
            PickupKind::Powerup(PowerupKind::Fatality) => "item_fatality",
            PickupKind::Powerup(PowerupKind::Pack) => "item_pack",
        }
    }

    /// Original `CItemDef.field_0x40` max ammo capacities per weapon index.
    pub fn max_ammo_for_weapon(weapon_idx: usize) -> i32 {
        match weapon_idx {
            1 | 6 | 7 | 8 => 200,
            2 | 5 => 50,
            3 => 54,
            4 => 30,
            _ => 999,
        }
    }

    /// Original `CItemDef+0x28` simple-item effector / `iweapon/<name>` icon from `ShineEng.dll`
    /// (`0x10189c08` table, `NMG/HTT/Data/Effectors/Renderer/simpleitems.ses`).
    pub fn simple_icon_name(self) -> &'static str {
        match self {
            PickupKind::Weapon { weapon_idx: 0, .. } => "si_pistol",
            PickupKind::Weapon { weapon_idx: 1, .. } => "si_machinegun",
            PickupKind::Weapon { weapon_idx: 2, .. } => "si_shotgun",
            PickupKind::Weapon { weapon_idx: 3, .. } => "si_glauncher",
            PickupKind::Weapon { weapon_idx: 4, .. } => "si_rifle",
            PickupKind::Weapon { weapon_idx: 5, .. } => "si_rlauncher",
            PickupKind::Weapon { weapon_idx: 6, .. } => "si_hyperblaster",
            PickupKind::Weapon { weapon_idx: 7, .. } => "si_elektra",
            PickupKind::Weapon { weapon_idx: 8, .. } => "si_sonic",
            PickupKind::Weapon { .. } => "si_pistol",
            PickupKind::Ammo { weapon_idx: 1, .. } => "si_ammo_mg",
            PickupKind::Ammo { weapon_idx: 2, .. } => "si_ammo_sg",
            PickupKind::Ammo { weapon_idx: 3, .. } => "si_ammo_gl",
            PickupKind::Ammo { weapon_idx: 4, .. } => "si_ammo_sr",
            PickupKind::Ammo { weapon_idx: 5, .. } => "si_ammo_rl",
            PickupKind::Ammo { weapon_idx: 6, .. } => "si_ammo_hb",
            PickupKind::Ammo { weapon_idx: 7, .. } => "si_ammo_el",
            PickupKind::Ammo { .. } => "si_ammo_mg",
            PickupKind::Health { amount, .. } if amount >= 100 => "si_health_h",
            PickupKind::Health { amount, .. } if amount >= 50 => "si_health_l",
            PickupKind::Health { amount, .. } if amount >= 25 => "si_health_s",
            PickupKind::Health { .. } => "si_health_t",
            PickupKind::Medipack => "si_health_p",
            PickupKind::Armor { amount, .. } if amount >= 100 => "si_armor_2",
            PickupKind::Armor { .. } => "si_armor_1",
            PickupKind::Powerup(PowerupKind::Fatality) => "si_fatality",
            PickupKind::Powerup(PowerupKind::Boomer) => "si_boomerang",
            PickupKind::Powerup(PowerupKind::Protector) => "si_protector",
            PickupKind::Powerup(PowerupKind::Pack) => "si_health_p",
        }
    }

    /// World Z origin offset from `ORIENTS.ses` referenced by `simpleitems.ses`.
    pub fn simple_icon_z_offset(self) -> f32 {
        match self {
            PickupKind::Weapon { .. } => 0.0,                        // Orient '0'
            PickupKind::Ammo { weapon_idx: 1 | 2, .. } => 27.0,     // Orient '9'
            PickupKind::Armor { .. } => 38.0,                        // Orient '7'
            PickupKind::Ammo { .. }
            | PickupKind::Health { .. }
            | PickupKind::Medipack
            | PickupKind::Powerup(_) => 20.0,                        // Orient '6'
        }
    }
}

pub const SIMPLE_ITEM_ICON_NAMES: &[&str] = &[
    "si_pistol", "si_machinegun", "si_shotgun", "si_glauncher", "si_rifle",
    "si_rlauncher", "si_hyperblaster", "si_elektra", "si_sonic",
    "si_ammo_mg", "si_ammo_sg", "si_ammo_gl", "si_ammo_rl",
    "si_ammo_hb", "si_ammo_sr", "si_ammo_el",
    "si_health_t", "si_health_s", "si_health_l", "si_health_h", "si_health_p",
    "si_armor_1", "si_armor_2",
    "si_fatality", "si_boomerang", "si_protector",
];

pub(in crate::frontend::map_view) fn spinning_item_yaw(yaw: f32, time_sec: f32) -> f32 {
    let milliseconds = (time_sec * 1000.0) as u64;
    (yaw + (milliseconds & 2047) as f32 * (360.0 / 2048.0)) % 360.0
}

pub(in crate::frontend::map_view) fn pickup_visual_yaw(kind: PickupKind, yaw: f32, time_sec: f32) -> f32 {
    if matches!(
        kind,
        PickupKind::Weapon { .. }
            | PickupKind::Armor { .. }
            | PickupKind::Powerup(PowerupKind::Fatality | PowerupKind::Boomer | PowerupKind::Protector)
    ) {
        // EffectLab shotgun: 2038 ms -> 358.2421875°, 2188 ms -> 24.609375°.
        spinning_item_yaw(yaw, time_sec)
    } else {
        yaw
    }
}

#[derive(Clone, Debug)]
pub struct PickupItem {
    pub(crate) entity_slot: Option<usize>,
    pub origin: [f32; 3],
    pub yaw: f32,
    pub kind: PickupKind,
    pub model_index: usize,
    pub respawn_timer: f32,
    pub despawn_timer: Option<f32>,
    pub(in crate::frontend::map_view) drop_to_floor: bool,
    /// Local collision bounds (`aMins` / `aMaxs`) computed on spawn matching
    /// `InitializeBaseItemEntityOnSpawn` (`0x10064440`) and subclass overrides.
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
}

// Approximate the original 0x100646a0 downward box trace with conservative
// world-brush overlap. Moving objects and curved patches are not traced yet.
#[cfg(test)]
pub(in crate::frontend::map_view) fn drop_pickup_to_world(collision: &CollisionData, first_node: i32, origin: [f32; 3],
                        mins: [f32; 3], maxs: [f32; 3]) -> [f32; 3] {
    let intersects = |distance: f32| {
        let min = [origin[0] + mins[0], origin[1] + mins[1], origin[2] + mins[2] - distance];
        let max = [origin[0] + maxs[0], origin[1] + maxs[1], origin[2] + maxs[2]];
        collision.box_contents(min, max, first_node).ok().map(|c| c & 0x103 != 0)
    };
    if intersects(0.0) != Some(false) || intersects(2000.0) != Some(true) { return origin; }
    let (mut clear, mut blocked) = (0.0, 2000.0);
    for _ in 0..18 {
        let middle = (clear + blocked) * 0.5;
        match intersects(middle) {
            Some(false) => clear = middle,
            Some(true) => blocked = middle,
            None => return origin,
        }
    }
    [origin[0], origin[1], origin[2] - clear]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DominationPoint {
    pub origin: [f32; 3],
    pub owner_team: u8,
}

#[derive(Debug)]
pub(in crate::frontend::map_view) struct DominationClock {
    elapsed: f32,
    next_poll: f32,
    deadlines: [f32; 2],
}

impl Default for DominationClock {
    fn default() -> Self {
        Self { elapsed: 0.0, next_poll: 5.0, deadlines: [0.0; 2] }
    }
}

impl DominationClock {
    /// One scheduled think for the whole list (0x1006bb30, 0x10007910).
    pub(in crate::frontend::map_view) fn step(&mut self, dt: f32, points: &[DominationPoint], scores: &mut [i32; 2]) {
        if !dt.is_finite() || dt <= 0.0 || points.is_empty() { return; }
        self.elapsed += dt;
        if self.elapsed + 0.001 < self.next_poll { return; }
        self.next_poll = self.elapsed + 0.1;
        let mut owned = [0usize; 2];
        for point in points {
            match point.owner_team {
                1 => owned[0] += 1,
                2 => owned[1] += 1,
                _ => {}
            }
        }
        for (i, count) in owned.into_iter().enumerate() {
            // Losing every point leaves even an expired deadline armed.
            if count == 0 || self.deadlines[i] >= self.elapsed { continue; }
            if self.deadlines[i] != 0.0 {
                scores[i] = scores[i].saturating_add(1);
            }
            self.deadlines[i] = self.elapsed + 2.0 * points.len() as f32 / count as f32;
        }
    }

    pub(in crate::frontend::map_view) fn snapshot(&self) -> [f32; 4] {
        [self.elapsed, self.next_poll, self.deadlines[0], self.deadlines[1]]
    }

    pub(in crate::frontend::map_view) fn restore(&mut self, state: [f32; 4]) {
        self.elapsed = state[0];
        self.next_poll = state[1];
        self.deadlines = [state[2], state[3]];
    }
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub id: crate::engine::sim::EntityId,
    pub clock: super::super::projectile::ProjectileClock,
    pub weapon_idx: usize,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub gravity: f32,
    pub bounce: bool,
    pub color: [f32; 3],
    pub ttl: f32,
    pub in_water: bool,
    pub spawn_time: f32,
    pub next_trail_time: f32,
    pub owner_actor: Option<crate::engine::sim::ActorId>,
    pub owner_bot: Option<usize>,
    /// Rounded `[pitch_deg, yaw_deg]` captured from spawn velocity (`InitializeGrenadeProjectile` 0x1005e9e0).
    pub launch_angles: Option<[f32; 2]>,
}

/// Default-view HyperBlaster spawn: six units right and eight below the eye.
/// The original projectile initializer rounds each origin component.
pub fn hyperblaster_spawn_position(eye: [f32; 3], yaw_radians: f32) -> [f32; 3] {
    let right = [yaw_radians.cos(), yaw_radians.sin(), 0.0];
    std::array::from_fn(|i| (eye[i] + right[i] * 6.0 - if i == 2 { 8.0 } else { 0.0 }).round())
}

#[test]
pub(in crate::frontend::map_view) fn blaster_spawn_uses_view_right_and_rounds_world_coordinates() {
    assert_eq!(hyperblaster_spawn_position([10.4, -10.5, 48.5], 0.0), [16.0, -11.0, 41.0]);
    let pos = hyperblaster_spawn_position([10.0, 20.0, 48.0], std::f32::consts::FRAC_PI_2);
    assert_eq!(pos, [10.0, 26.0, 40.0]);
    let pos = hyperblaster_spawn_position([0.0, 0.0, 48.0], std::f32::consts::PI);
    assert_eq!(pos, [-6.0, 0.0, 40.0]);
}

impl Projectile {
    pub fn initial_lifetime(weapon_idx: usize) -> f32 {
        Self::initial_lifetime_with_delay(weapon_idx, 2.2, 60.0)
    }

    pub fn initial_lifetime_with_delay(weapon_idx: usize, grenade_delay: f32, sonic_life_time: f32) -> f32 {
        match weapon_idx {
            // GrenadeFuseThink (0x1005ec70): detonate after g_cvar_w_grenade_delay (2.2s).
            3 => grenade_delay.max(0.01),
            // InitializeBlasterProjectile schedules detonation at server time + 60.
            6 => 60.0,
            8 => sonic_life_time.max(0.01),
            // ExpireProjectileAfter60Seconds (0x1005f470), checked every 0.1 s.
            5 => 60.0,
            _ => 4.0,
        }
    }

    /// Advance the blaster only as far as its expiry, even for a long update.
    pub fn blaster_step_time(&mut self, dt: f32) -> (f32, bool) {
        let step = dt.max(0.0).min(self.ttl.max(0.0));
        self.ttl = (self.ttl - step).max(0.0);
        (step, self.ttl <= 0.0)
    }

    /// Reflects grenade velocity across `normal` with `0.65` restitution and returns whether
    /// it settles, matching `EntityMoveTrajectoryWithCollision` (`0x1004bb30`) for `dwFlags & 0x800000`.
    pub fn bounce_grenade(vel: &mut [f32; 3], normal: [f32; 3]) -> bool {
        let vn = vel[0] * normal[0] + vel[1] * normal[1] + vel[2] * normal[2];
        for i in 0..3 {
            vel[i] = (vel[i] - 2.0 * vn * normal[i]) * 0.65;
        }
        let speed = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
        if normal[2] > 0.2 && speed < 40.0 {
            *vel = [0.0; 3];
            true
        } else {
            false
        }
    }
}

#[test]
pub(in crate::frontend::map_view) fn grenade_bounce_matches_og_restitution_and_speed_settle() {
    // Shallow floor bounce keeps moving when 3D speed >= 40 even though vel.z < 40.
    let mut vel = [400.0, 0.0, -50.0];
    assert!(!Projectile::bounce_grenade(&mut vel, [0.0, 0.0, 1.0]));
    assert!((vel[0] - 260.0).abs() < 1e-4);
    assert!((vel[1] - 0.0).abs() < 1e-4);
    assert!((vel[2] - 32.5).abs() < 1e-4);

    // Slow hit on upward-facing surface (normal.z > 0.2) settles.
    let mut slow_floor = [20.0, 0.0, -30.0];
    assert!(Projectile::bounce_grenade(&mut slow_floor, [0.0, 0.0, 1.0]));
    assert_eq!(slow_floor, [0.0; 3]);

    // Slow hit on wall (normal.z <= 0.2) does not settle.
    let mut slow_wall = [-20.0, 0.0, 0.0];
    assert!(!Projectile::bounce_grenade(&mut slow_wall, [1.0, 0.0, 0.0]));
    assert!((slow_wall[0] - 13.0).abs() < 1e-4);

    // Slow hit on sloped surface (0.2 < normal.z <= 0.7) settles when 3D speed < 40.
    let inv = std::f32::consts::FRAC_1_SQRT_2;
    let mut slow_slope = [0.0, 0.0, -30.0];
    assert!(Projectile::bounce_grenade(&mut slow_slope, [inv, 0.0, inv]));
    assert_eq!(slow_slope, [0.0; 3]);
}

#[test]
pub(in crate::frontend::map_view) fn blaster_lifetime_limits_last_step_and_preserves_other_weapon_defaults() {
    assert_eq!(Projectile::initial_lifetime(6), 60.0);
    assert_eq!(Projectile::initial_lifetime(3), 2.2);
    assert_eq!(Projectile::initial_lifetime(5), 60.0);
    assert_eq!(Projectile::initial_lifetime_with_delay(3, 4.5, 9.0), 4.5);
    assert_eq!(Projectile::initial_lifetime_with_delay(8, 4.5, 9.0), 9.0);
    let mut respawn = ItemRespawnSettings::default();
    assert_eq!(ITEM_RESPAWN_CVAR_NAMES.len(), 11);
    for &name in ITEM_RESPAWN_CVAR_NAMES {
        assert!(respawn.query_cvar(name).is_some(), "missing {name}");
        assert!(respawn.set_cvar(name, "7").unwrap().is_ok(), "failed set {name}");
    }
    assert_eq!((PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 }).respawn_delay_with(&respawn, true), 7.0);
    assert_eq!((PickupKind::Armor { amount: 50, max_armor: 100 }).respawn_delay_with(&respawn, false), 7.0);
    let mut projectile = Projectile { id: Default::default(), clock: Default::default(), weapon_idx: 6, pos: [0.0; 3], vel: [0.0; 3],
        gravity: 0.0, bounce: false, color: [0.0; 3], ttl: 60.0, in_water: false, spawn_time: 0.0, next_trail_time: 0.0, owner_actor: None, owner_bot: None, launch_angles: None };
    assert_eq!(projectile.blaster_step_time(59.5), (59.5, false));
    assert_eq!(projectile.blaster_step_time(1.0), (0.5, true));
    assert_eq!(projectile.blaster_step_time(1.0), (0.0, true));
}

#[derive(Clone, Debug)]
pub struct ImpactEffect {
    pub(crate) smoke_variant: Option<u32>,
    pub(crate) sprite: AirBloodSprite,
    pub pos: [f32; 3],
    pub beam_start: Option<[f32; 3]>,
    pub color: [f32; 3],
    pub ttl: f32,
    pub size: f32,
    pub blood: bool,
    pub oil: bool,
    pub weapon_idx: Option<usize>,
}

/// Original `ClientCreateTimedMediaEffect` (`0x10007bb0`) / `ClientUpdateAndQueueSpriteEffects`
/// (`0x10014010`) state for air blood/oil hit sprites (`flags = 0x612`, `duration = 1.0s`,
/// initial half-extent `flRadius = 20.0`, `delta.z = 50.0`, `color = [0.988235; 3]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::map_view) struct AirBloodSpriteState {
    pub(in crate::frontend::map_view) origin: [f32; 3],
    pub(in crate::frontend::map_view) radius: f32,
    pub(in crate::frontend::map_view) variant_idx: usize,
    pub(in crate::frontend::map_view) angle_deg: f32,
    pub(in crate::frontend::map_view) color: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AirBloodSprite {
    last_frame: std::cell::Cell<Option<(f32, f32)>>,
    pub(crate) angle_deg: Option<f32>,
}

impl AirBloodSprite {
    // ClientUpdateAndQueueSpriteEffects (0x10014010): flags 0x612 add
    // one unit before drawing, independent of the elapsed time.
    pub(crate) fn step(&self, now: f32) -> f32 {
        let previous = match self.last_frame.get() {
            Some((time, radius)) if time == now => return radius,
            Some((_, radius)) => radius,
            None => 20.0,
        };
        let radius = previous + 1.0;
        self.last_frame.set(Some((now, radius)));
        radius
    }

    pub(in crate::frontend::map_view) fn evaluate(
        &self,
        now: f32,
        origin: [f32; 3],
        ttl: f32,
        duration: f32,
        variant_count: usize,
        seed: u32,
    ) -> Option<AirBloodSpriteState> {
        if !ttl.is_finite() || !duration.is_finite() || ttl <= 0.0 || duration <= 0.0 || variant_count == 0 {
            return None;
        }
        let frac = ((duration - ttl) / duration).clamp(0.0, 1.0);
        let variant_idx = ((frac * variant_count as f32).floor() as usize).min(variant_count - 1);
        let angle_deg = self.angle_deg.unwrap_or_else(|| {
            let mut seed = seed;
            let seed_u = (lcg_next(&mut seed) >> 16) & 0x7fff;
            ((seed_u as f32 * 3.051_851e-5) - 0.5) * 2.0 * 360.0
        });
        let alpha = ((1.0 - frac) * 255.0) as u8;
        Some(AirBloodSpriteState {
            origin: [origin[0], origin[1], origin[2] - frac * 50.0],
            radius: self.step(now),
            variant_idx,
            angle_deg,
            color: [1.0, 1.0, 1.0, f32::from(alpha) / 255.0],
        })
    }
}

/// Approximate, deterministic hit particles; these are not original blood decals.
#[cfg(test)]
pub(in crate::frontend::map_view) fn blood_preview_particles(origin: [f32; 3], ttl: f32) -> Vec<[f32; 3]> {
    if !ttl.is_finite() || ttl <= 0.0 || origin.iter().any(|v| !v.is_finite()) {
        return Vec::new();
    }
    let age = (0.5 - ttl).clamp(0.0, 0.5);
    const VELOCITIES: [[f32; 3]; 5] = [
        [-18.0, -8.0, 32.0], [15.0, -12.0, 44.0], [8.0, 16.0, 37.0],
        [-12.0, 14.0, 25.0], [1.0, 2.0, 50.0],
    ];
    VELOCITIES.iter().map(|v| [
        origin[0] + v[0] * age,
        origin[1] + v[1] * age,
        origin[2] + v[2] * age - 80.0 * age * age,
    ]).collect()
}

