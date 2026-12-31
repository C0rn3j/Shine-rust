//! Waypoint fasttrace, recursive, ledge-drop, jump-arc, and reverse-Dijkstra pathfinding.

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
#[cfg(test)]
pub(crate) fn compute_og_fasttrace_path_steps(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    fast_rand_idx: &mut u8,
) -> Vec<RecursivePathStep> {
    compute_og_fasttrace_path_steps_with_start(
        graph,
        start,
        None,
        target_point,
        fast_rand_idx,
        &|cand, frame_idx, _| {
            let is_func_door = cand
                .ground_class
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(b"func_door"));
            !(is_func_door
                && frame_idx >= 0
                && cand
                    .moving_ground_frames
                    .get(frame_idx as usize)
                    .is_some_and(|f| f.state != 1))
        },
    )
}

/// OG `SearchIdealWaypointGraph` (`0x101053b0`, `waypoint_graph_extra.cpp:90-221`) +
/// `CheckPointNearWaypointNode` (`waypoint_helpers.cpp:114-191`) +
/// `ComputeWeightedDistanceToWaypoint` (`waypoint_helpers.cpp:430-460`) start-node lookup.
/// Prevents blind Euclidean snapping through solid walls/floors (e.g. `tmm_dom` LR300
/// at `(-266, 1008, -112)` snapping 62u up through a wall onto `#344 (-264.3, 972.8, -50.0)`).
pub(crate) fn select_og_start_waypoint_index(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    feet: [f32; 3],
    has_los: &dyn Fn([f32; 3]) -> bool,
) -> Option<usize> {
    if graph.is_empty() {
        return None;
    }
    let pos = [feet[0], feet[1], feet[2] + 30.0];
    let weighted_dist = |pt: &crate::engine::bot_logic::PatrolPoint| -> Option<f32> {
        let mut dz = pos[2] - pt.origin[2];
        if !pt.has_water && dz < -192.0 {
            return None;
        }
        if pt.has_water {
            if let Some(wl) = pt.water_level {
                dz = if pos[2] < wl { 0.0 } else { pos[2] - wl };
            } else {
                dz = dz.max(0.0);
            }
        }
        let mut dx = pos[0] - pt.origin[0];
        let mut dy = pos[1] - pt.origin[1];
        if pt.poi_type == 7 {
            if let Some(ld) = pt.ladder_dir {
                if ld[0] != 0.0 {
                    dx *= 4.0;
                    if dx * ld[0] > 0.0 {
                        dx *= 4.0;
                    }
                } else {
                    dy *= 4.0;
                    if dy * ld[1] > 0.0 {
                        dy *= 4.0;
                    }
                }
            }
        } else if dz < 0.0 {
            dz *= 1.5;
        }
        Some((dx * dx + dy * dy + dz * dz).sqrt())
    };

    // Pass 1: exact containment or near-node match with clear LOS (`CheckPointNearWaypointNode`).
    let mut near_cands: Vec<(f32, usize, bool)> = Vec::new();
    for (i, pt) in graph.iter().enumerate() {
        let mut dz = pos[2] - pt.origin[2];
        if !pt.has_water && dz < -192.0 {
            continue;
        }
        let d_xy = (pos[0] - pt.origin[0]).hypot(pos[1] - pt.origin[1]);
        if d_xy > pt.radius + 48.0 {
            continue;
        }
        if pt.has_water {
            if let Some(wl) = pt.water_level {
                dz = if pos[2] < wl { 0.0 } else { pos[2] - wl };
            } else {
                dz = dz.max(0.0);
            }
        }
        let exact = dz.abs() < 18.0 && d_xy <= 36.0;
        let near = dz > -18.0 && dz < 100.0 && d_xy <= pt.radius + 32.0;
        if exact || near {
            near_cands.push((d_xy * d_xy + dz * dz, i, exact));
        }
    }
    near_cands.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, i, exact) in &near_cands {
        if has_los(graph[i].origin) || exact {
            // Even for exact containment, verify LOS unless very close vertically and horizontally
            // so a node right behind a thin wall above the bot's feet is rejected.
            if has_los(graph[i].origin) {
                return Some(i);
            }
        }
    }

    // Pass 2: weighted distance preferring LOS-visible nodes within 256u.
    let mut weighted: Vec<(f32, usize)> = graph
        .iter()
        .enumerate()
        .filter_map(|(i, pt)| weighted_dist(pt).map(|d| (d, i)))
        .collect();
    weighted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(d, i) in weighted.iter().take(16) {
        if d > 256.0 {
            break;
        }
        if has_los(graph[i].origin) {
            return Some(i);
        }
    }
    for &(_, i) in weighted.iter().take(16) {
        if has_los(graph[i].origin) {
            return Some(i);
        }
    }
    if let Some(&(_, i)) = weighted.first() {
        return Some(i);
    }

    // Pass 3: unconstrained Euclidean fallback.
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    graph
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| dist_sq(a.origin, pos).total_cmp(&dist_sq(b.origin, pos)))
        .map(|(i, _)| i)
}

/// Same as `compute_og_fasttrace_path_steps` but accepts a pre-resolved `start_idx_override`
/// and a live mover predicate `mover_allows_link(cand, frame_idx, arrival_delta_sec)` matching OG
/// `SearchReachableWaypointGraph` (`0x1010d5e0`) + `IsWaypointLinkAvailableAtTime` (`0x1010c6e0`).
pub(crate) fn compute_og_fasttrace_path_steps_with_start(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    start_idx_override: Option<usize>,
    target_point: [f32; 3],
    fast_rand_idx: &mut u8,
    mover_allows_link: &dyn Fn(&crate::engine::bot_logic::PatrolPoint, i32, f32) -> bool,
) -> Vec<RecursivePathStep> {
    if graph.is_empty() {
        return vec![RecursivePathStep::Destination(target_point)];
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_idx = start_idx_override
        .filter(|&i| i < graph.len())
        .unwrap_or_else(|| {
            graph
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| dist_sq(a.origin, start).total_cmp(&dist_sq(b.origin, start)))
                .map(|(i, _)| i)
                .unwrap()
        });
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
                // On `func_door` (`0x4d`) targets, enforce live mover state and
                // `IsWaypointLinkAvailableAtTime` (`arrival = now + 3.0 + depth`).
                let arrival_delta = 3.0 + depth as f32;
                for &(v, frame_idx) in &u_pt.resolved_mgm_links {
                    if v >= n {
                        continue;
                    }
                    let cand = &graph[v];
                    if !mover_allows_link(cand, frame_idx, arrival_delta) {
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
        for &v in graph[u].static_neighbors() {
            if v < graph.len() && bfs_hops[v] == u8::MAX {
                bfs_hops[v] = h + 1;
                queue.push_back(v);
            }
        }
        for &(v, frame_idx) in &graph[u].resolved_mgm_links {
            if v >= graph.len() || bfs_hops[v] != u8::MAX {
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
            bfs_hops[v] = h + 1;
            queue.push_back(v);
        }
        for &v in &graph[u].resolved_mgm_frame_exits {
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


#[cfg(test)]
pub(crate) fn compute_og_recursive_path_steps(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    target_point: [f32; 3],
    rng_seed: &mut u32,
) -> Vec<RecursivePathStep> {
    compute_og_recursive_path_steps_with_start(
        graph,
        start,
        None,
        target_point,
        rng_seed,
        &|cand, frame_idx, _| {
            let is_func_door = cand
                .ground_class
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(b"func_door"));
            !(is_func_door
                && frame_idx >= 0
                && cand
                    .moving_ground_frames
                    .get(frame_idx as usize)
                    .is_some_and(|f| f.state != 1))
        },
    )
}

pub(crate) fn compute_og_recursive_path_steps_with_start(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    start: [f32; 3],
    start_idx_override: Option<usize>,
    target_point: [f32; 3],
    rng_seed: &mut u32,
    mover_allows_link: &dyn Fn(&crate::engine::bot_logic::PatrolPoint, i32, f32) -> bool,
) -> Vec<RecursivePathStep> {
    if graph.is_empty() {
        return vec![RecursivePathStep::Destination(target_point)];
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_idx = start_idx_override
        .filter(|&i| i < graph.len())
        .unwrap_or_else(|| {
            graph
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| dist_sq(a.origin, start).total_cmp(&dist_sq(b.origin, start)))
                .map(|(i, _)| i)
                .unwrap()
        });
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
            mover_allows_link: &'a dyn Fn(&crate::engine::bot_logic::PatrolPoint, i32, f32) -> bool,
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
            // Exact OG 3-phase edge expansion (`ideal_path_search.cpp:89-163`):
            // Phase 1: static `referenceneis` (randomized forward/reverse order).
            let neis = ctx.graph[curr].static_neighbors();
            let u_hurt = ctx.graph[curr].has_trigger_hurt;
            let u_tp = ctx.graph[curr].has_teleport;
            if !neis.is_empty() {
                let reverse = ctx
                    .reverse_override
                    .unwrap_or_else(|| super::super::types::lcg_unit_f32(ctx.rng_seed) > 0.5);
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
                        && next_node.static_neighbors().contains(&curr)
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
            // Phase 2 (`ideal_path_search.cpp:128-145`): `mgmlink` entries with live mover gating.
            let arrival_delta = 3.0 + depth as f32;
            for idx in 0..ctx.graph[curr].resolved_mgm_links.len() {
                let (next, frame_idx) = ctx.graph[curr].resolved_mgm_links[idx];
                if next >= ctx.graph.len() {
                    continue;
                }
                if !(ctx.mover_allows_link)(&ctx.graph[next], frame_idx, arrival_delta) {
                    continue;
                }
                let next_h = ctx.hops[curr].saturating_add(1);
                if !ctx.seen[next] || next_h < ctx.hops[next] {
                    ctx.seen[next] = true;
                    ctx.hops[next] = next_h;
                    ctx.depth_of[next] = (depth + 1) as u8;
                    ctx.pred[next] = Some(curr);
                    search(ctx, next, depth + 1, false);
                }
            }
            // Phase 3 (`ideal_path_search.cpp:146-162`): `mgmframe` exits (`state != 1` only).
            for idx in 0..ctx.graph[curr].resolved_mgm_frame_exits.len() {
                let next = ctx.graph[curr].resolved_mgm_frame_exits[idx];
                if next >= ctx.graph.len() {
                    continue;
                }
                let next_h = ctx.hops[curr].saturating_add(1);
                if !ctx.seen[next] || next_h < ctx.hops[next] {
                    ctx.seen[next] = true;
                    ctx.hops[next] = next_h;
                    ctx.depth_of[next] = (depth + 1) as u8;
                    ctx.pred[next] = Some(curr);
                    search(ctx, next, depth + 1, false);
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
            mover_allows_link,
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

#[cfg(test)]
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
#[cfg(test)]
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
    los_clear: impl FnMut([f32; 3], [f32; 3]) -> bool,
) -> Vec<[f32; 3]> {
    let mut fr = 0u8;
    find_og_ledge_drop_path_with_mode(
        graph,
        visible_hops,
        start_feet,
        None,
        target_point,
        bot_health,
        gravity,
        max_speed,
        max_air_speed,
        air_accel,
        rng_seed,
        NavPathMode::OgRecursive,
        &mut fr,
        &|cand, frame_idx, _| {
            let is_func_door = cand
                .ground_class
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(b"func_door"));
            !(is_func_door
                && frame_idx >= 0
                && cand
                    .moving_ground_frames
                    .get(frame_idx as usize)
                    .is_some_and(|f| f.state != 1))
        },
        los_clear,
    )
    .0
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn find_og_ledge_drop_path_with_mode(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    visible_hops: &std::collections::HashMap<usize, u8>,
    start_feet: [f32; 3],
    start_idx_override: Option<usize>,
    target_point: [f32; 3],
    bot_health: i32,
    gravity: f32,
    max_speed: f32,
    max_air_speed: f32,
    air_accel: f32,
    rng_seed: &mut u32,
    mode: NavPathMode,
    fast_rand_idx: &mut u8,
    mover_allows_link: &dyn Fn(&crate::engine::bot_logic::PatrolPoint, i32, f32) -> bool,
    mut los_clear: impl FnMut([f32; 3], [f32; 3]) -> bool,
) -> (Vec<[f32; 3]>, Option<[f32; 3]>) {
    use std::collections::{HashSet, VecDeque};

    if graph.is_empty() {
        return (Vec::new(), None);
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_eye = [start_feet[0], start_feet[1], start_feet[2] + 30.0];
    let start_idx = start_idx_override
        .filter(|&i| i < graph.len())
        .unwrap_or_else(|| {
            graph
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| dist_sq(a.origin, start_eye).total_cmp(&dist_sq(b.origin, start_eye)))
                .map(|(i, _)| i)
                .unwrap()
        });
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
        return (Vec::new(), None);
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
            let steps = if matches!(mode, NavPathMode::OgFastTrace) {
                compute_og_fasttrace_path_steps_with_start(
                    graph,
                    start_feet,
                    Some(start_idx),
                    ledge.origin,
                    fast_rand_idx,
                    mover_allows_link,
                )
            } else {
                compute_og_recursive_path_steps_with_start(
                    graph,
                    start_feet,
                    Some(start_idx),
                    ledge.origin,
                    rng_seed,
                    mover_allows_link,
                )
            };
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
        return (Vec::new(), None);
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
                let sub_steps = if matches!(mode, NavPathMode::OgFastTrace) {
                    compute_og_fasttrace_path_steps_with_start(
                        graph,
                        land_orig,
                        Some(land_idx),
                        target_point,
                        fast_rand_idx,
                        mover_allows_link,
                    )
                } else {
                    compute_og_recursive_path_steps_with_start(
                        graph,
                        land_orig,
                        Some(land_idx),
                        target_point,
                        rng_seed,
                        mover_allows_link,
                    )
                };
                let mut v: Vec<[f32; 3]> = sub_steps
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
                return (out, Some(drop_pt));
            }
        }
    }

    (Vec::new(), None)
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
#[cfg(test)]
pub(crate) fn find_og_jump_path_to_target(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    visible_hops: &std::collections::HashMap<usize, u8>,
    start_feet: [f32; 3],
    target_point: [f32; 3],
    jump_speed: f32,
    max_speed: f32,
    gravity: f32,
    rng_seed: &mut u32,
    trace_box: impl FnMut([f32; 3], [f32; 3]) -> (bool, f32),
) -> (Vec<[f32; 3]>, Option<[f32; 3]>) {
    let mut fr = 0u8;
    find_og_jump_path_to_target_with_mode(
        graph,
        visible_hops,
        start_feet,
        None,
        target_point,
        jump_speed,
        max_speed,
        gravity,
        rng_seed,
        NavPathMode::OgRecursive,
        &mut fr,
        &|cand, frame_idx, _| {
            let is_func_door = cand
                .ground_class
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(b"func_door"));
            !(is_func_door
                && frame_idx >= 0
                && cand
                    .moving_ground_frames
                    .get(frame_idx as usize)
                    .is_some_and(|f| f.state != 1))
        },
        trace_box,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn find_og_jump_path_to_target_with_mode(
    graph: &[crate::engine::bot_logic::PatrolPoint],
    visible_hops: &std::collections::HashMap<usize, u8>,
    start_feet: [f32; 3],
    start_idx_override: Option<usize>,
    target_point: [f32; 3],
    jump_speed: f32,
    max_speed: f32,
    gravity: f32,
    rng_seed: &mut u32,
    mode: NavPathMode,
    fast_rand_idx: &mut u8,
    mover_allows_link: &dyn Fn(&crate::engine::bot_logic::PatrolPoint, i32, f32) -> bool,
    mut trace_box: impl FnMut([f32; 3], [f32; 3]) -> (bool, f32),
) -> (Vec<[f32; 3]>, Option<[f32; 3]>) {
    if graph.is_empty() {
        return (Vec::new(), None);
    }
    let dist_sq = |a: [f32; 3], b: [f32; 3]| {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    };
    let start_eye = [start_feet[0], start_feet[1], start_feet[2] + 30.0];
    let start_idx = start_idx_override
        .filter(|&i| i < graph.len())
        .unwrap_or_else(|| {
            graph
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| dist_sq(a.origin, start_eye).total_cmp(&dist_sq(b.origin, start_eye)))
                .map(|(i, _)| i)
                .unwrap()
        });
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
            let sub_steps = if matches!(mode, NavPathMode::OgFastTrace) {
                compute_og_fasttrace_path_steps_with_start(
                    graph,
                    start_feet,
                    Some(start_idx),
                    graph[launch_idx].origin,
                    fast_rand_idx,
                    mover_allows_link,
                )
            } else {
                compute_og_recursive_path_steps_with_start(
                    graph,
                    start_feet,
                    Some(start_idx),
                    graph[launch_idx].origin,
                    rng_seed,
                    mover_allows_link,
                )
            };
            sub_steps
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
