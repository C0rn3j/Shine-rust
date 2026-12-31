//! Waypoint cost, path polishing, visible-waypoint cache, swimming/landing, and 8-way steering.

use super::*;

/// Exact OG `AICallback_Swimming_Think` (`0x100bf2c0`).
/// Exact OG `CWaypointNode::ComputeWaypointNodeCost` (`0x1010efa0`) used by
/// `SearchReachableWaypointGraph` (`0x1010d5e0`) when `ai_besttrace` (`0x10186128`,
/// default `"1"`) is nonzero.
pub fn compute_og_waypoint_node_cost(pt: &PatrolPoint) -> f32 {
    let mut cost = 0.0f32;
    if pt.has_water {
        let depth = pt.water_level.unwrap_or(pt.origin[2]) - pt.origin[2];
        cost = if depth <= 32.0 {
            ((depth + 30.0) * 0.0625 + 1.0).max(1.0)
        } else {
            5.0
        };
    }
    if pt.has_trigger_hurt {
        cost += 2.5;
    }
    match pt.poi_type {
        6 => {
            cost = cost + pt.radius * (1.0 / 384.0) + 0.5;
            if pt.has_teleport {
                cost * 0.1
            } else if pt.has_jumppad {
                cost * 0.2
            } else {
                cost
            }
        }
        7 => cost + 4.5,
        8 => cost + 0.2,
        _ => cost + 1.0,
    }
}

/// Requests jump/ascend while deeply submerged (`water_level >= 3`) with `>= 2.0s` air left.
pub fn swimming_should_ascend(
    water_level: u8,
    air_timer: f32,
    nav_stuck: bool,
    has_target: bool,
    target_dist_xy_or_3d: f32,
    on_ladder_node: bool,
    direct_path: bool,
) -> bool {
    if water_level < 3 || air_timer < 2.0 {
        return false;
    }
    nav_stuck
        || !has_target
        || (target_dist_xy_or_3d > 128.0 && (direct_path || !on_ladder_node))
}

/// Exact OG `AICallback_OriginControl_Check` (`0x100ba8f0`) trigger for `S_Landing`.
pub fn origin_control_should_land(
    airborne: bool,
    vel_z: f32,
    gravity: f32,
    has_main_objective: bool,
    nav_stuck_or_no_target: bool,
) -> bool {
    airborne && has_main_objective && nav_stuck_or_no_target && vel_z.abs() > gravity * 0.3
}

/// Exact OG `BotUpdatePartialGroundFlag` (`0x10067a80`) ledge-edge detector (`FL_PARTIALGROUND`, `0x400`).
///
/// `trace_box(start, end, mins, maxs)` returns `Some((start_solid, fraction, end_z, normal_z))`.
/// Traces a `[-2, -2, -0.5]..[2, 2, 0.5]` box from `feet.z + 1.0` down to `feet.z - 19.0`.
/// If the center trace starts solid or misses (`fraction >= 1.0`), probes the 4 XY AABB corners
/// `(feet.x ± half_extent_xy, feet.y ± half_extent_xy)` down to `feet.z - 43.0`; returns `true`
/// if any corner is non-solid and misses or drops by more than `18.0 + 24.0 * normal_z`.
pub fn og_update_partial_ground_flag<F>(
    feet: [f32; 3],
    on_ground: bool,
    half_extent_xy: f32,
    mut trace_box: F,
) -> bool
where
    F: FnMut([f32; 3], [f32; 3], [f32; 3], [f32; 3]) -> Option<(bool, f32, f32, f32)>,
{
    if !on_ground {
        return false;
    }
    let mins = [-2.0, -2.0, -0.5];
    let maxs = [2.0, 2.0, 0.5];
    let z_start = feet[2] + 1.0;
    let z_center_end = feet[2] - 19.0;
    let center = trace_box(
        [feet[0], feet[1], z_start],
        [feet[0], feet[1], z_center_end],
        mins,
        maxs,
    );
    let center_unsupported = match center {
        Some((start_solid, fraction, _, _)) => start_solid || fraction >= 1.0,
        None => true,
    };
    if !center_unsupported {
        return false;
    }
    let z_corner_end = z_center_end - 24.0;
    for cx in [feet[0] - half_extent_xy, feet[0] + half_extent_xy] {
        for cy in [feet[1] - half_extent_xy, feet[1] + half_extent_xy] {
            if let Some((start_solid, fraction, end_z, normal_z)) =
                trace_box([cx, cy, z_start], [cx, cy, z_corner_end], mins, maxs)
                && !start_solid
                && (fraction >= 1.0 || feet[2] - end_z > 18.0 + 24.0 * normal_z)
            {
                return true;
            }
        }
    }
    false
}


/// Exact OG `AICallback_OriginControl_Think` (`0x100baa90`) 0.3s anti-stuck watchdog.
/// Returns `Some(([kick_vx, kick_vy], should_jump))` when stationary `> 8` ticks (`> 2.4s`)
/// or nav-stuck `> 4` ticks (`> 1.2s`). Suppresses the 20% random jump when `partial_ground`
/// (`FL_PARTIALGROUND`, `0x400`) is set.
pub fn origin_control_anti_stuck_kick(
    stationary_ticks: u32,
    stuck_ticks: u32,
    partial_ground: bool,
    max_speed: f32,
    r_jump: f32,
    r_x: f32,
    r_y: f32,
) -> Option<([f32; 2], bool)> {
    if stationary_ticks <= 8 && stuck_ticks <= 4 {
        return None;
    }
    let vx = (r_x - 0.5) * 2.0 * max_speed;
    let vy = (r_y - 0.5) * 2.0 * max_speed;
    Some(([vx, vy], r_jump > 0.8 && !partial_ground))
}

/// Exact OG `AICallback_Landing_GetTargetsFild` (`0x100bb0f0`) airborne waypoint scorer.
/// Samples ballistic trajectory steps `1..=16` (`dt = 0.1s`) and picks the best reachable
/// landing waypoint near the arc.
pub fn select_landing_waypoint(
    graph: &[PatrolPoint],
    origin: [f32; 3],
    velocity: [f32; 3],
    gravity: f32,
) -> Option<[f32; 3]> {
    if graph.is_empty() {
        return None;
    }
    let mut best: Option<(f32, usize)> = None;
    for i_sample in 1..=16 {
        let t = i_sample as f32 * 0.1;
        let sx = origin[0] + velocity[0] * t;
        let sy = origin[1] + velocity[1] * t;
        let sz = origin[2] + velocity[2] * t - 0.5 * gravity * t * t;
        let sample_vz = velocity[2] - gravity * t;
        for (idx, wp) in graph.iter().enumerate() {
            let dx = sx - wp.origin[0];
            let dy = sy - wp.origin[1];
            let dz = sz - wp.origin[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 > 256.0 * 256.0 {
                continue;
            }
            let dist = d2.sqrt();
            let mut score = sample_vz - (dist / i_sample as f32) * 5.0;
            if wp.poi_type == 7 {
                score -= 200.0;
            }
            if wp.neighbors.is_empty() {
                score -= 2000.0;
            } else {
                score += (wp.neighbors.len() * 80) as f32;
            }
            if wp.env_point_count == 0 {
                score -= 1000.0;
            } else {
                score += (wp.env_point_count * 8) as f32;
            }
            if wp.has_trigger_hurt {
                score -= 900.0;
            }
            if wp.has_water {
                score -= 500.0;
            }
            if best.is_none_or(|(bs, _)| score > bs) {
                best = Some((score, idx));
            }
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Path smoothing/polishing pass mirroring OG `AICallback_Polish1A_Check` (`0x100bf560`),
/// `AICallback_Polish1B_Check` (`0x100bfd50`), and `AICallback_Polish1C_Check` (`0x100c0510`).
/// Inspects up to 4 upcoming non-ladder waypoints ahead of `cursor` and removes redundant
/// intermediate nodes when `los_clear(prev, next)` holds within the same floor band.
pub fn polish_nav_path_nodes(
    _proc: PolishProc,
    quality: f32,
    graph: &[PatrolPoint],
    path: &mut Vec<[f32; 3]>,
    cursor: usize,
    mut los_clear: impl FnMut([f32; 3], [f32; 3]) -> bool,
) -> usize {
    if path.len() < 3 || cursor + 2 >= path.len() {
        return 0;
    }
    let max_checks = quality.clamp(1.0, 8.0) as usize;
    let is_special_node = |pos: [f32; 3]| -> bool {
        graph.iter().any(|n| {
            (n.poi_type == 7
                || n.has_breakaway
                || n.has_jumppad
                || n.has_teleport
                || n.ground_class.is_some())
                && (n.origin[0] - pos[0]).hypot(n.origin[1] - pos[1]) <= 24.0
                && (n.origin[2] - pos[2]).abs() <= 48.0
        })
    };
    let mut removed = 0usize;
    let mut checks = 0usize;
    let mut i = cursor + 1;
    while i + 1 < path.len() && i < cursor + 5 && checks < max_checks {
        checks += 1;
        let prev = path[i - 1];
        let mid = path[i];
        let next = path[i + 1];
        if !is_special_node(mid)
            && (prev[2] - next[2]).abs() <= 48.0
            && (mid[2] - prev[2]).abs() <= 48.0
            && los_clear(prev, next)
        {
            path.remove(i);
            removed += 1;
        } else {
            i += 1;
        }
    }
    removed
}

/// Exact OG `AICallback_SlimPolish_Think` (`0x100c0a20`): when standing on a `trigger_hurt`
/// node with active damage `> 0`, invalidate the active path and request a jump.
pub fn slim_polish_hurt_escape(
    graph: &[PatrolPoint],
    bot_feet: [f32; 3],
    in_active_hurt: bool,
) -> bool {
    if in_active_hurt {
        return true;
    }
    graph.iter().any(|n| {
        n.has_trigger_hurt
            && (n.origin[0] - bot_feet[0]).hypot(n.origin[1] - bot_feet[1]) <= n.radius.max(32.0)
            && (n.origin[2] - bot_feet[2]).abs() <= 64.0
    })
}


/// Per-bot BFS cache mirroring OG `ShineEng.dll` `RefreshBotVisibleWaypoints` (`0x100e2610`)
/// and `CollectWaypointsBfs(origin_node, out, 256, 32)` (`CIdealWorld+0x1c64..+0x2170`).
#[derive(Clone, Debug, Default)]
pub struct VisibleWaypointsCache {
    pub origin_node: Option<usize>,
    pub count: usize,
    pub hops: std::collections::HashMap<usize, u8>,
}

impl VisibleWaypointsCache {
    /// Recomputes the BFS cache when `origin_node` changes, stopping at 256 nodes or 32 hops.
    pub fn refresh(&mut self, graph: &[PatrolPoint], origin_node: usize) {
        if self.origin_node == Some(origin_node) {
            return;
        }
        self.origin_node = Some(origin_node);
        self.hops.clear();
        self.count = 0;
        if origin_node >= graph.len() {
            return;
        }
        let mut queue = std::collections::VecDeque::new();
        self.hops.insert(origin_node, 0);
        queue.push_back((origin_node, 0u8));
        self.count = 1;
        while let Some((node, d)) = queue.pop_front() {
            if self.count >= 256 || d >= 32 {
                continue;
            }
            let next_d = d + 1;
            let pt = &graph[node];
            let mut visit = |nb: usize| -> bool {
                if nb < graph.len() && !self.hops.contains_key(&nb) {
                    self.hops.insert(nb, next_d);
                    self.count += 1;
                    queue.push_back((nb, next_d));
                    if self.count >= 256 {
                        return true;
                    }
                }
                false
            };
            // Exact OG `CollectWaypointsBfs` (`0x1010cc20`) 3-phase traversal:
            // 1. Static `apNeighbors` (`referenceneis`).
            for &nb in pt.static_neighbors() {
                if visit(nb) {
                    return;
                }
            }
            // 2. `pMgm_links`: skip `func_door` (`0x4d`) targets when frame `state != 1`.
            for &(nb, frame_idx) in &pt.resolved_mgm_links {
                if nb < graph.len() {
                    let cand = &graph[nb];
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
                }
                if visit(nb) {
                    return;
                }
            }
            // 3. All `pMgm_frames` targets regardless of `state`.
            for &nb in &pt.resolved_mgm_frame_targets {
                if visit(nb) {
                    return;
                }
            }
        }
    }
}


/// OG `CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580`)
/// per-10Hz-tick yaw/pitch turn clamp for skill digit 4 (`0..=9`):
/// `((s + 2.0)^2 * 0.5 + 8.0)` degrees per `0.10s` think tick.
pub fn og_nav_turn_rate_deg(skill: u8) -> f32 {
    let s = skill.min(9) as f32;
    (s + 2.0) * (s + 2.0) * 0.5 + 8.0
}

/// Effective per-10Hz-tick yaw/pitch step after OG `Turn()` (`delta * 1600.0`) ->
/// `ClientInputConsumeButtonFraction` (`* 0.0005 / frameDelta`) -> `UpdateBotViewAnglesAndMove`
/// (`* frameDelta`, or `* frameDelta * cl_anglespeedkey (1.5)` when `Speed` is held):
/// `0.8 * og_nav_turn_rate_deg(skill)` normally (`8.0 deg/0.1s` at `skill=0`),
/// `1.2 * og_nav_turn_rate_deg(skill)` when `slow_mode` is active.
pub fn og_nav_applied_turn_deg(skill: u8, slow_mode: bool) -> f32 {
    let scale = if slow_mode { 0.8 * 1.5 } else { 0.8 };
    og_nav_turn_rate_deg(skill) * scale
}

/// Exact OG `UpdateBotMovementAndAimControls` (`0x100ce580`) `SpeedButton` (`slow`)
/// wish speed from `BuildBotUserCmd` (`cl_forwardspeed=80`, `cl_sidespeed=100`,
/// `cl_movespeedkey=2.0`) and `PlayerCalculateCommandScale` (`max_speed * max / 127.0`):
/// `201.57 u/s` for pure forward/back, `251.97 u/s` for strafe/diagonal at `max_speed = 320.0`.
pub fn og_slow_mode_wish_speed(yaw_deg: f32, wish_xy: [f32; 2], max_speed: f32) -> f32 {
    let wlen = wish_xy[0].hypot(wish_xy[1]);
    if wlen <= 1e-4 {
        return max_speed;
    }
    let (sy, cy) = yaw_deg.to_radians().sin_cos();
    let fwd_dot = ((wish_xy[0] / wlen) * cy + (wish_xy[1] / wlen) * sy).abs();
    let cmd_max = if fwd_dot >= 0.92 { 80.0f32 } else { 100.0f32 };
    max_speed * (cmd_max / 127.0)
}

/// Exact OG `CIdealWorld::HasBotReachedPathDescriptor` (`0x100d6fd0:26-30, 102-135`)
/// proximity test for standard floor/envpoint navigation waypoints (`CHANGE_BY_ENVPOINT`).
///
/// Waypoints sit at `floor_z + 30.0` (`_DAT_10156410 = 30.0`):
/// - Vertical window on `dz = (wp[2] - 30.0) - feet[2]`:
///   - `z_up = 20.0` (OG uses `18.0` flat / `20.0` sloped when `maxz_off - minz_off > 1.0`).
///   - `z_down = -20.0` when `on_ground`, `-64.0` when airborne.
///   - When `in_water`, clamps negative `dz` to `0.0` (`0x100d6fd0:103-108`).
/// - Horizontal radius `32.0u` (`0x42000000`), or `20.0u` (`0x41a00000`) when
///   `partial_ground` (`FL_PARTIALGROUND`, `0x400`) is set, tested at current `feet`
///   and back-projected `feet - vel * 0.067` / `feet - vel * 0.033` (`r * 0.99`).
pub fn og_has_bot_reached_nav_point(
    feet: [f32; 3],
    vel: [f32; 3],
    wp: [f32; 3],
    on_ground: bool,
    in_water: bool,
    partial_ground: bool,
) -> bool {
    let mut dz = (wp[2] - 30.0) - feet[2];
    if in_water && dz < 0.0 {
        dz = 0.0;
    }
    let z_up = 20.0f32;
    let z_down = if on_ground { -z_up } else { -64.0f32 };
    if dz >= z_up || dz <= z_down {
        return false;
    }
    let r = if partial_ground { 20.0f32 } else { 32.0f32 };
    let r_sq = r * r;
    let dx0 = feet[0] - wp[0];
    let dy0 = feet[1] - wp[1];
    if dx0.abs() <= r && dy0.abs() <= r && dx0 * dx0 + dy0 * dy0 <= r_sq {
        return true;
    }
    let r_back = r * 0.99;
    let r_back_sq = r_back * r_back;
    for back_dt in [0.067f32, 0.033f32] {
        let bx = (feet[0] - vel[0] * back_dt) - wp[0];
        let by = (feet[1] - vel[1] * back_dt) - wp[1];
        if bx.abs() <= r_back && by.abs() <= r_back && bx * bx + by * by <= r_back_sq {
            return true;
        }
    }
    false
}

/// Exact OG `CIdealWorld::TraceAndSlideBotStep` (`0x100e1b20`) downward ledge-support
/// probe segment for a grounded bot (`t_probe = 0.8s` when `FL_PARTIALGROUND` `0x400`
/// is set, else `0.15s`).
///
/// Returns `(probe_start, down_end)` to sweep with hull `[-16, -16, 0]..[16, 16, 64]`.
/// A step is `BOT_STEP_UNSUPPORTED` only when `!start_solid && !all_solid && fraction >= 1.0`.
pub fn og_trace_and_slide_step_segment(
    feet: [f32; 3],
    vel: [f32; 3],
    move_dir_xy: [f32; 2],
    pl_accelerate: f32,
    pl_maxspeed: f32,
    sv_gravity: f32,
    partial_ground: bool,
) -> ([f32; 3], [f32; 3]) {
    let dir_len = move_dir_xy[0].hypot(move_dir_xy[1]);
    let dir = if dir_len > 1e-4 {
        [move_dir_xy[0] / dir_len, move_dir_xy[1] / dir_len]
    } else {
        [0.0, 0.0]
    };
    let vel_mag3 = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
    let probe_speed = pl_maxspeed.max(vel_mag3);
    let accel_step = (128.0 * pl_accelerate * 0.1).min(probe_speed);
    let bx = dir[0] * accel_step * 9.0 + vel[0];
    let by = dir[1] * accel_step * 9.0 + vel[1];
    let bz = vel[2];
    let b_len = (bx * bx + by * by + bz * bz).sqrt();
    let probe_vel = if b_len > 1e-4 {
        [
            bx / b_len * probe_speed,
            by / b_len * probe_speed,
            bz / b_len * probe_speed,
        ]
    } else {
        [0.0; 3]
    };
    let t_probe = if partial_ground { 0.8f32 } else { 0.15f32 };
    let probe_start = [
        feet[0] + probe_vel[0] * t_probe,
        feet[1] + probe_vel[1] * t_probe,
        feet[2] + probe_vel[2] * t_probe + 18.0,
    ];
    let trace_depth = sv_gravity * 0.05 + 36.0;
    let down_end = [probe_start[0], probe_start[1], probe_start[2] - trace_depth];
    (probe_start, down_end)
}

/// Exact OG `CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580:1118-1635`)
/// 8-way yaw-relative steering and corner-braking controller with optional
/// `TraceAndSlideBotStep` (`0x100e1b20`) downward ledge-support probing (`step_supported`).
///
/// Maps a world-space desired horizontal direction into one of the 8 compass directions
/// relative to `yaw_deg` (`fwd_left`, `fwd`, `fwd_right`, `right`, and their negatives).
/// When grounded at speed > `pl_accelerate * 128.0 * 0.1 * 0.5` (`64.0 u/s` at default
/// `pl_accelerate = 10.0`; halved when `slow_mode`) and velocity deviates by more than
/// `acos(0.995) ≈ 5.7°` from `desired_xy`, enters OG's drift-cancellation branch
/// (`vu <= local_ac && vu <= du`), scoring by `vu` when `|local_ac| > 0.25 || slow_mode`
/// and `1.0 - (local_ac - du)` otherwise (`0x1015ab50 = 0.995`, `0x10156490 = 0.25`,
/// `0x10156634 = 16.0`, `0x10156644 = 128.0`).
pub fn og_select_8way_move_wish_with_step_probe<F>(
    yaw_deg: f32,
    desired_xy: [f32; 2],
    vel: [f32; 3],
    airborne: bool,
    slow_mode: bool,
    pl_accelerate: f32,
    mut step_supported: F,
) -> [f32; 2]
where
    F: FnMut([f32; 2]) -> bool,
{
    let d_len = desired_xy[0].hypot(desired_xy[1]);
    if d_len <= 1e-4 {
        return [0.0, 0.0];
    }
    let desired = [desired_xy[0] / d_len, desired_xy[1] / d_len];
    let (sin_y, cos_y) = yaw_deg.to_radians().sin_cos();
    let fwd = [cos_y, sin_y];
    let right = [sin_y, -cos_y];
    let inv_sqrt2 = std::f32::consts::FRAC_1_SQRT_2;
    let axes = [
        [(fwd[0] - right[0]) * inv_sqrt2, (fwd[1] - right[1]) * inv_sqrt2],
        fwd,
        [(fwd[0] + right[0]) * inv_sqrt2, (fwd[1] + right[1]) * inv_sqrt2],
        right,
    ];
    let vel_sq3 = vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2];
    let (vel_dir, vel_mag) = if vel_sq3 >= 16.0 {
        let h_mag = vel[0].hypot(vel[1]);
        if h_mag > 1e-4 {
            ([vel[0] / h_mag, vel[1] / h_mag], h_mag)
        } else {
            (fwd, 0.0)
        }
    } else {
        (fwd, 0.0)
    };
    let dot2 = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
    let local_ac = dot2(desired, vel_dir);
    let base_thresh = pl_accelerate * 128.0 * 0.1 * 0.5;
    let accel_thresh = if slow_mode {
        base_thresh * 0.5
    } else {
        base_thresh
    };
    if local_ac >= 0.995 || airborne || vel_mag <= accel_thresh {
        let mut best_score = -1.0f32;
        let mut best_dir: Option<[f32; 2]> = None;
        let mut fb_score = -1.0f32;
        let mut fb_dir: Option<[f32; 2]> = None;
        let mut unprobed_best = -1.0f32;
        let mut unprobed_dir = desired;
        for u in axes {
            let du = dot2(desired, u);
            let mag = du.abs();
            let primary = if du >= 0.0 { u } else { [-u[0], -u[1]] };
            if mag > unprobed_best {
                unprobed_best = mag;
                unprobed_dir = primary;
            }
            if mag > best_score {
                if airborne || step_supported(primary) {
                    best_score = mag;
                    best_dir = Some(primary);
                } else if best_dir.is_none() && mag > fb_score {
                    let opp = [-primary[0], -primary[1]];
                    if step_supported(opp) {
                        fb_score = mag;
                        fb_dir = Some(opp);
                    }
                }
            }
        }
        return best_dir.or(fb_dir).unwrap_or(unprobed_dir);
    }

    let mut best_score = -1.0f32;
    let mut best_dir: Option<[f32; 2]> = None;
    let mut fb_score = -1.0f32;
    let mut fb_dir: Option<[f32; 2]> = None;
    for u in axes {
        let du = dot2(desired, u);
        let vu = dot2(vel_dir, u);
        for (cand, c_du, c_vu) in [(u, du, vu), ([-u[0], -u[1]], -du, -vu)] {
            if c_vu <= local_ac && c_vu <= c_du {
                let score = if local_ac.abs() > 0.25 || slow_mode {
                    c_vu
                } else {
                    1.0 - (local_ac - c_du)
                };
                if score > best_score && step_supported(cand) {
                    best_score = score;
                    best_dir = Some(cand);
                }
            }
        }
        if best_dir.is_none() && du.abs() > fb_score {
            let primary = if du >= 0.0 { u } else { [-u[0], -u[1]] };
            if step_supported(primary) {
                fb_score = du.abs();
                fb_dir = Some(primary);
            }
        }
    }
    best_dir.or(fb_dir).unwrap_or_else(|| {
        og_select_8way_move_wish(yaw_deg, desired_xy, vel, airborne, slow_mode, pl_accelerate)
    })
}

/// Exact OG `CIdealWorld::UpdateBotMovementAndAimControls` (`0x100ce580:1118-1635`)
/// 8-way yaw-relative steering and corner-braking controller without step probing.
pub fn og_select_8way_move_wish(
    yaw_deg: f32,
    desired_xy: [f32; 2],
    vel: [f32; 3],
    airborne: bool,
    slow_mode: bool,
    pl_accelerate: f32,
) -> [f32; 2] {
    og_select_8way_move_wish_with_step_probe(
        yaw_deg,
        desired_xy,
        vel,
        airborne,
        slow_mode,
        pl_accelerate,
        |_| true,
    )
}


/// Exact OG `AICallback_OriginControl_event_entry` (`0x100bada0`) horizontal separation nudge.
///
/// When airborne (`!on_ground`), adds `dir * 60.0` to `velocity.xy` and damps all velocity
/// components by `0.75`. When standing on `other` (`standing_on_other && unstuck_active`),
/// uses scale `160.0` and damps by `0.75`.
pub fn origin_control_separation_velocity(
    bot_origin: [f32; 3],
    other_center: [f32; 3],
    velocity: [f32; 3],
    on_ground: bool,
    standing_on_other: bool,
    unstuck_active: bool,
) -> Option<[f32; 3]> {
    let scale = if !on_ground {
        60.0
    } else if standing_on_other && unstuck_active {
        160.0
    } else {
        return None;
    };
    let dx = other_center[0] - bot_origin[0];
    let dy = other_center[1] - bot_origin[1];
    let len_sq = dx * dx + dy * dy;
    let (nx, ny) = if len_sq > 1e-6 {
        let inv = len_sq.sqrt().recip();
        (dx * inv, dy * inv)
    } else {
        (0.0, 0.0)
    };
    Some([
        (velocity[0] + nx * scale) * 0.75,
        (velocity[1] + ny * scale) * 0.75,
        velocity[2] * 0.75,
    ])
}

/// Exact OG `AICallback_SlimPolish_Check` (`0x100c0710`) `trigger_hurt` waypoint detour.
///
/// Inspects up to 5 upcoming waypoints starting at `cursor + 1`. When a waypoint maps to a
/// `has_trigger_hurt` refpoint, finds the next distinct waypoint `after_rp` and searches
/// `prev_rp.neighbors` for a non-`trigger_hurt` bridge node that is also linked to `after_rp`.
/// If found, splices out the hurt waypoint(s) and inserts the bridge node's origin.
/// Returns `true` if a detour was applied.
pub fn slim_polish_trigger_hurt_detour(
    graph: &[PatrolPoint],
    path: &mut Vec<[f32; 3]>,
    cursor: usize,
) -> bool {
    if graph.is_empty() || path.len() < 3 || cursor + 1 >= path.len() {
        return false;
    }
    let nearest_rp = |pos: [f32; 3]| -> Option<usize> {
        graph
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = (a.origin[0] - pos[0]).powi(2)
                    + (a.origin[1] - pos[1]).powi(2)
                    + (a.origin[2] - pos[2]).powi(2);
                let db = (b.origin[0] - pos[0]).powi(2)
                    + (b.origin[1] - pos[1]).powi(2)
                    + (b.origin[2] - pos[2]).powi(2);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
    };

    let limit = (cursor + 5).min(path.len());
    for i in (cursor + 1)..limit {
        let Some(curr_rp) = nearest_rp(path[i]) else {
            continue;
        };
        if !graph[curr_rp].has_trigger_hurt {
            continue;
        }
        let Some(prev_rp) = nearest_rp(path[i - 1]) else {
            continue;
        };
        let mut after_idx = i + 1;
        let mut after_rp = None;
        while after_idx < path.len() {
            if let Some(rp) = nearest_rp(path[after_idx])
                && rp != curr_rp
            {
                after_rp = Some(rp);
                break;
            }
            after_idx += 1;
        }
        let Some(after_rp) = after_rp else {
            continue;
        };
        if let Some(&bridge_rp) = graph[prev_rp].neighbors.iter().find(|&&nbr| {
            !graph[nbr].has_trigger_hurt && graph[after_rp].neighbors.contains(&nbr)
        }) {
            path.drain(i..after_idx);
            path.insert(i, graph[bridge_rp].origin);
            return true;
        }
    }
    false
}


/// Evaluates `AICallback_R_Landing` (`0x100c3370`).
///
/// Penalizes enemy objectives subtype 1 (`-100`), subtypes 2..=4 (`-13000`), and non-enemy
/// sentence types 2..=6 (`-16000`).
pub fn r_landing_score_delta(sent_type: i32, sent_subtype: i32) -> f32 {
    match sent_type {
        1 => match sent_subtype {
            1 => -100.0,
            2..=4 => -13000.0,
            _ => 0.0,
        },
        2..=6 => -16000.0,
        _ => 0.0,
    }
}


/// Exact OG `R_BaseOrgCtrl` (`0x100c2e60:111`) extra `-400.0` penalty when `has_breakaway && nav_flags_30 == 0`.
pub fn base_org_ctrl_breakaway_nav_flag_penalty(has_breakaway: bool, nav_flags_30: u8) -> f32 {
    if has_breakaway && nav_flags_30 == 0 { -400.0 } else { 0.0 }
}

/// Exact OG `CIdealWorld::UpdateBotAimAndMovementVectors` (`mfStayIfAheadHole`,
/// `ideal_bot_steering.cpp:144-252`):
/// 1. Clamps grounded, out-of-water velocity to `90.0 u/s` when `partial_ground`
///    (`FL_PARTIALGROUND`, `0x400`) is set.
/// 2. Sweeps `0.12s` ahead at `z + 18` (retrying from `origin` on `start_solid` and
///    clipping velocity with overbounce `1.001` if blocked within `10u` XY), probes
///    `50u` downward, and if `fraction >= 1.0` (hole ahead), probes `32u` right and
///    left (`down -= 50`, hole if `!start_solid && fraction > 0.9`):
///    - Both holes: scales `vel` by `30.0 / speed` when `speed > 30.0`
///      (`speed = current_speed.clamp(20.0, 60.0)`).
///    - Right hole only: optional `-2 * clip` if `clipped && dot(right, normal) > 0`,
///      subtracts `45 * right`, normalizes, and scales to `speed`.
///    - Left hole only: optional `-2 * clip` if `clipped && dot(right, normal) < 0`,
///      adds `45 * right`, normalizes, and scales to `speed`.
///
/// `trace_box(start, end)` returns `Some((start_solid, fraction, end_pos, normal))`
/// using hull `[-15.5, -15.5, 0.5]..[15.5, 15.5, 63.5]`.
pub fn og_stay_if_ahead_hole_velocity<F>(
    origin: [f32; 3],
    target_pos: [f32; 3],
    mut owner_vel: [f32; 3],
    on_ground: bool,
    on_ladder: bool,
    in_water: bool,
    partial_ground: bool,
    mut trace_box: F,
) -> [f32; 3]
where
    F: FnMut([f32; 3], [f32; 3]) -> Option<(bool, f32, [f32; 3], [f32; 3])>,
{
    if !on_ground || in_water {
        return owner_vel;
    }
    let speed3 = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let near_xy = |a: [f32; 3], b: [f32; 3], r: f32| {
        let dx = a[0] - b[0];
        let dy = a[1] - b[1];
        dx.abs() <= r && dy.abs() <= r && dx * dx + dy * dy <= r * r
    };
    let clip_velocity = |v: [f32; 3], n: [f32; 3], overbounce: f32| -> [f32; 3] {
        let backoff = dot3(v, n) * overbounce;
        [
            v[0] - n[0] * backoff,
            v[1] - n[1] * backoff,
            v[2] - n[2] * backoff,
        ]
    };
    if partial_ground {
        let sp = speed3(owner_vel);
        if sp > 90.0 {
            let s = 90.0 / sp;
            owner_vel = [owner_vel[0] * s, owner_vel[1] * s, owner_vel[2] * s];
        }
    }
    if on_ladder {
        return owner_vel;
    }
    let mut velocity = owner_vel;
    let sp = speed3(velocity);
    if sp < 100.0 {
        let dx = target_pos[0] - origin[0];
        let dy = target_pos[1] - origin[1];
        let len = dx.hypot(dy);
        if len > 1e-4 {
            let s = (100.0 - sp) / len;
            velocity[0] += dx * s;
            velocity[1] += dy * s;
        }
    }
    let start = [origin[0], origin[1], origin[2] + 18.0];
    let end = [
        origin[0] + velocity[0] * 0.12,
        origin[1] + velocity[1] * 0.12,
        origin[2] + velocity[2] * 0.12 + 18.0,
    ];
    let Some(mut tr) = trace_box(start, end) else {
        return owner_vel;
    };
    if tr.0 {
        let Some(retry) = trace_box(origin, end) else {
            return owner_vel;
        };
        tr = retry;
    }
    let mut clipped = false;
    let mut clip = [0.0f32; 3];
    let mut normal = [0.0f32; 3];
    let mut trace_end = tr.2;
    if tr.1 < 1.0 && near_xy(trace_end, origin, 10.0) {
        clip = clip_velocity(velocity, tr.3, 1.001);
        normal = tr.3;
        trace_end = [
            trace_end[0] + clip[0] * 0.12,
            trace_end[1] + clip[1] * 0.12,
            trace_end[2] + clip[2] * 0.12,
        ];
        clipped = true;
    }
    if tr.0 {
        return owner_vel;
    }
    if tr.1 != 1.0 && near_xy(trace_end, origin, 8.0) && !partial_ground {
        return owner_vel;
    }
    let probe_end = trace_end;
    let down = [probe_end[0], probe_end[1], probe_end[2] - 50.0];
    let Some(down_tr) = trace_box(probe_end, down) else {
        return owner_vel;
    };
    if down_tr.1 >= 1.0 {
        let h_len = velocity[0].hypot(velocity[1]);
        let right = if h_len > 1e-4 {
            [velocity[1] / h_len, -velocity[0] / h_len, 0.0]
        } else {
            [0.0, -1.0, 0.0]
        };
        let (r_pt, r_bot) = if clipped && dot3(right, normal) < 0.0 {
            (
                [
                    probe_end[0] - clip[0] * 0.2,
                    probe_end[1] - clip[1] * 0.2,
                    probe_end[2] - clip[2] * 0.2,
                ],
                [
                    down[0] - clip[0] * 0.2,
                    down[1] - clip[1] * 0.2,
                    down[2] - clip[2] * 0.2,
                ],
            )
        } else {
            (
                [
                    probe_end[0] + right[0] * 32.0,
                    probe_end[1] + right[1] * 32.0,
                    probe_end[2],
                ],
                [
                    down[0] + right[0] * 32.0,
                    down[1] + right[1] * 32.0,
                    down[2],
                ],
            )
        };
        let right_hole = trace_box(r_pt, r_bot).is_some_and(|(ss, f, _, _)| !ss && f > 0.9);
        let (l_pt, l_bot) = if clipped && dot3(right, normal) > 0.0 {
            (
                [
                    probe_end[0] - clip[0] * 0.2,
                    probe_end[1] - clip[1] * 0.2,
                    probe_end[2] - clip[2] * 0.2,
                ],
                [
                    down[0] - clip[0] * 0.2,
                    down[1] - clip[1] * 0.2,
                    down[2] - clip[2] * 0.2,
                ],
            )
        } else {
            (
                [
                    probe_end[0] - right[0] * 32.0,
                    probe_end[1] - right[1] * 32.0,
                    probe_end[2],
                ],
                [
                    down[0] - right[0] * 32.0,
                    down[1] - right[1] * 32.0,
                    down[2],
                ],
            )
        };
        let left_hole = trace_box(l_pt, l_bot).is_some_and(|(ss, f, _, _)| !ss && f > 0.9);
        let clamped_speed = speed3(velocity).clamp(20.0, 60.0);
        if left_hole && right_hole {
            if clamped_speed > 30.0 {
                let s = 30.0 / clamped_speed;
                owner_vel = [owner_vel[0] * s, owner_vel[1] * s, owner_vel[2] * s];
            }
        } else if right_hole {
            if clipped && dot3(right, normal) > 0.0 {
                owner_vel[0] -= clip[0] * 2.0;
                owner_vel[1] -= clip[1] * 2.0;
                owner_vel[2] -= clip[2] * 2.0;
            }
            owner_vel[0] -= right[0] * 45.0;
            owner_vel[1] -= right[1] * 45.0;
            let len = speed3(owner_vel);
            if len > 1e-4 {
                let s = clamped_speed / len;
                owner_vel = [owner_vel[0] * s, owner_vel[1] * s, owner_vel[2] * s];
            }
        } else if left_hole {
            if clipped && dot3(right, normal) < 0.0 {
                owner_vel[0] -= clip[0] * 2.0;
                owner_vel[1] -= clip[1] * 2.0;
                owner_vel[2] -= clip[2] * 2.0;
            }
            owner_vel[0] += right[0] * 45.0;
            owner_vel[1] += right[1] * 45.0;
            let len = speed3(owner_vel);
            if len > 1e-4 {
                let s = clamped_speed / len;
                owner_vel = [owner_vel[0] * s, owner_vel[1] * s, owner_vel[2] * s];
            }
        }
    }
    owner_vel
}

