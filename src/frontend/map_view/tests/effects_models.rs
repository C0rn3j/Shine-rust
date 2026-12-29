//! `map_view` test submodule: effects_models.

use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;

use super::super::*;
use super::super::types::*;
use super::super::loader::*;
use super::super::render::*;


#[test]
fn enter_mirror_pvs_culls_occluded_views() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let vis = map.visibility.as_ref().expect("Enter.SLV should have SVisibility PVS");
    let mirror_indices: Vec<usize> = map
        .surfaces
        .iter()
        .enumerate()
        .filter(|(_, s)| s.is_portal_surface())
        .map(|(i, _)| i)
        .collect();
    assert!(!mirror_indices.is_empty(), "Enter.SLV should have mirror surface(s)");
    let m_idx = mirror_indices[0];
    let mirror = &map.surfaces[m_idx];
    let rot_ref = mirror.rotator.and_then(|i| map.rotators.get(i));
    let mut n = mirror.vertices[0].normal;
    if let Some(rot) = rot_ref {
        let o = rot.transform_point([0.0, 0.0, 0.0], 0.0);
        let t = rot.transform_point(n, 0.0);
        n = [t[0] - o[0], t[1] - o[1], t[2] - o[2]];
    }
    let n_len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    n = [n[0] / n_len, n[1] / n_len, n[2] / n_len];
    let p_center = rot_ref.map(|r| r.transform_point(mirror.center, 0.0)).unwrap_or(mirror.center);

    // Front of mirror must always be PVS-visible to itself.
    let front_eye = [p_center[0] + n[0] * 32.0, p_center[1] + n[1] * 32.0, p_center[2] + n[2] * 32.0];
    let front_src = map.pvs_source_leaf(front_eye);
    assert!(map.surface_pvs_visible_from_leaf(front_src, mirror, n, rot_ref, [0.0; 3], 0.0, true));

    // Check how many static surfaces in Enter get culled behind the mirror plane + PVS.
    let d = -(n[0] * p_center[0] + n[1] * p_center[1] + n[2] * p_center[2]);
    let clip_eq = [f64::from(n[0]), f64::from(n[1]), f64::from(n[2]), f64::from(d)];
    let mut total_static = 0usize;
    let mut kept_static = 0usize;
    for (i, surf) in map.surfaces.iter().enumerate() {
        if i == m_idx || surf.is_portal_surface() || surf.mover.is_some() || surf.rotator.is_some() {
            continue;
        }
        total_static += 1;
        if super::super::render::aabb_behind_clip_plane(clip_eq, surf.bounds_min, surf.bounds_max) {
            continue;
        }
        let sn = surf.vertices.first().map(|v| v.normal).unwrap_or([0.0; 3]);
        if !map.surface_pvs_visible_from_leaf(front_src, surf, sn, None, [0.0; 3], 0.0, true) {
            continue;
        }
        kept_static += 1;
    }
    let culled_spawns = map
        .bot_spawns
        .iter()
        .filter(|(pos, _)| {
            let src = map.pvs_source_leaf([pos[0], pos[1], pos[2] + 32.0]);
            !map.surface_pvs_visible_from_leaf(src, mirror, n, rot_ref, [0.0; 3], 0.0, true)
        })
        .count();
    eprintln!(
        "Enter mirror diagnostic: clusters={}, mirrors={}, total_static={}, kept_static={}, culled_spawns={}/{}",
        vis.num_clusters,
        mirror_indices.len(),
        total_static,
        kept_static,
        culled_spawns,
        map.bot_spawns.len()
    );
    assert!(kept_static < total_static, "mirror pass culling should reduce static surfaces drawn");
}

#[test]
fn enter_mirror_rotator_crush_logic_matches_og() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let mirror = &map.rotators[0];
    assert_eq!(mirror.origin, [224.0, -1664.0, 64.0]);
    assert_eq!(mirror.speed, 35.0);
    assert!(mirror.active);
    assert!(mirror.door_target_angle.is_none(), "Enter mirror is a func_rotating, not func_door_rotating");
    assert!(mirror.damage > 0, "Enter mirror must have positive crush damage (default 2), got {}", mirror.damage);
    let dmg = mirror.damage;
    let bmin = mirror.bounds_min;
    let bmax = mirror.bounds_max;
    let origin = mirror.origin;

    // Place player just outside the rotating mirror blade face at angle=0 so rotation hits them.
    let mid_x = origin[0] + (bmin[0] + bmax[0]) * 0.5 + 32.0;
    let mid_z = origin[2] + (bmin[2] + bmax[2]) * 0.5 - PLAYER_HEIGHT * 0.5;
    let mut feet = [mid_x, origin[1] + bmax[1] + PLAYER_RADIUS + 0.5, mid_z];
    let mut blocked_hits = 0usize;
    let mut pushed_moves = 0usize;
    let dt = 1.0 / 60.0;
    let mut t = 0.0f32;
    for _ in 0..60 {
        let before = feet;
        t += dt;
        map.set_rotator_time(t);
        let d = map.step_rotators(&mut feet, dt);
        if d > 0 {
            assert_eq!(d, dmg);
            blocked_hits += 1;
        }
        if (feet[0] - before[0]).abs() > 1e-4 || (feet[1] - before[1]).abs() > 1e-4 {
            pushed_moves += 1;
        }
    }
    assert!(
        pushed_moves > 0 || blocked_hits > 0,
        "expected Enter mirror (origin={origin:?}, bmin={bmin:?}, bmax={bmax:?}, dmg={dmg}) to push or crush player"
    );

    // Pin the mirror in a solid world leaf so pushing cannot clear the player:
    // OG HandleRotatingBrushBlocked (0x10071a20) must roll back angle and deal dmg every frame (no cooldown).
    let mut pinned = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    pinned.rotators[0].base_angle = 0.0;
    pinned.rotators[0].changed_at = 0.0;
    let rot_ref = &pinned.rotators[0];
    let mut p_feet = [mid_x, origin[1] + bmax[1] + PLAYER_RADIUS - 0.5, mid_z];
    let mut found_solid = false;
    'search: for dx in (-20..=20).step_by(4) {
        for dy in (-20..=20).step_by(4) {
            let cand = [mid_x + dx as f32, origin[1] + dy as f32, mid_z];
            let min = [cand[0] - PLAYER_RADIUS, cand[1] - PLAYER_RADIUS, cand[2] + 1.0];
            let max = [cand[0] + PLAYER_RADIUS, cand[1] + PLAYER_RADIUS, cand[2] + PLAYER_HEIGHT - 1.0];
            if rotator_box_contents(&pinned.collision, rot_ref, min, max, dt) & CONTENTS_SOLID_MASK != 0 {
                p_feet = cand;
                found_solid = true;
                break 'search;
            }
        }
    }
    assert!(found_solid, "expected to find a solid sample point overlapping Enter mirror brush");
    // Pin the mirror in a solid world leaf so pushing cannot clear the player:
    // OG HandleRotatingBrushBlocked (0x10071a20) must roll back angle and deal dmg every frame (no cooldown).
    for sample in [
        p_feet,
        [p_feet[0], p_feet[1], p_feet[2] + 10.0],
        pinned.rotators[0].rotate_point_by_delta(p_feet, 35.0 * dt),
    ] {
        if let Ok(leaf) = pinned.collision.find_point_leaf(sample, pinned.first_node) {
            pinned.collision.leaves[leaf].cluster = -1;
            pinned.collision.leaves[leaf].source_2c = 1;
        }
    }
    pinned.set_rotator_time(dt);
    let d1 = pinned.step_rotators(&mut p_feet, dt);
    assert_eq!(d1, dmg, "expected frame 1 crush damage={dmg}, got {d1}");
    assert!(
        (pinned.rotators[0].angle(dt) - 0.0).abs() < 1e-3,
        "expected blocked mirror to roll back angle to 0.0, got {}",
        pinned.rotators[0].angle(dt)
    );
    pinned.set_rotator_time(dt * 2.0);
    let d2 = pinned.step_rotators(&mut p_feet, dt);
    assert_eq!(d2, dmg, "expected frame 2 crush damage={dmg} with no cooldown, got {d2}");
}

#[test]
fn surf_slick_skips_ground_friction() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    let mut vel = [0.0f32, 0.0, -50.0];
    let mut on_ground = false;
    for _ in 0..30 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(on_ground, "expected player to settle on Enter floor");

    // Verify normal floor applies friction.
    let mut vel_normal = [200.0f32, 0.0, 0.0];
    let mut feet_normal = feet;
    let mut g_normal = true;
    map.step_player(&mut feet_normal, &mut vel_normal, &mut g_normal, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    assert!(vel_normal[0] < 195.0, "expected normal floor friction to slow player, got {}", vel_normal[0]);

    // Mark all surface flags on Enter with SURF_SLICK (0x02) and verify friction is skipped.
    for f in &mut map.surface_flags {
        *f |= SURF_SLICK;
    }
    let mut vel_slick = [200.0f32, 0.0, 0.0];
    let mut feet_slick = feet;
    let mut g_slick = true;
    map.step_player(&mut feet_slick, &mut vel_slick, &mut g_slick, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    assert!(
        vel_slick[0] > vel_normal[0],
        "expected SURF_SLICK to preserve horizontal speed (slick={} vs normal={})",
        vel_slick[0],
        vel_normal[0]
    );
}

#[test]
fn cross_candle_surface_mark_has_no_facet_edge_gaps() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Cross", &data, data.parent(), |_| Some(1)).unwrap();
    map.impact_anims.mark_bullet = 1;
    // Project a bullet decal straight onto the front of the middle Cross candle.
    map.project_surface_mark([-568.0, -836.0, 310.0], [0.0, 1.0, 0.0], 8.0, SurfaceMarkKind::Bullet, [1.0; 4]);
    let marks = map.surface_marks.borrow();
    let mark = marks.last().expect("expected projected candle mark");
    // Collect vertices lying on the candle (y > -845.0, excluding the back wall at y = -848.0).
    let candle_polys: Vec<_> = mark.polygons.iter()
        .filter(|poly| poly.verts.iter().all(|(p, _)| p[1] > -845.0))
        .collect();
    assert!(candle_polys.len() >= 4, "expected decal to span multiple candle facets, got {}", candle_polys.len());
    // Every vertex on an octagonal candle facet edge should lie directly on the candle surface
    // (radius 4 around x=-568, y=-840 -> front face at y=-836, never pushed outward by 0.25).
    for poly in &candle_polys {
        for &(p, _) in &poly.verts {
            assert!(
                p[1] <= -835.99,
                "candle decal vertex pushed off surface (would crack facet edges): {p:?}"
            );
        }
    }
    // Check that the front vertical seam vertices (x=-565 / x=-571) appear with identical positions
    // across adjacent polygons (shared watertight edge).
    let front_edge_verts: Vec<[f32; 3]> = candle_polys.iter()
        .flat_map(|poly| poly.verts.iter().map(|&(p, _)| p))
        .filter(|p| (p[0] - (-565.0)).abs() < 0.05 && (p[1] - (-837.0)).abs() < 0.05)
        .collect();
    assert!(front_edge_verts.len() >= 2, "expected shared vertices along candle vertical edge");
    let first = front_edge_verts[0];
    for v in &front_edge_verts[1..] {
        let dist = ((v[0] - first[0]).powi(2) + (v[1] - first[1]).powi(2)).sqrt();
        assert!(dist < 1e-3, "adjacent candle decal facets separated by {dist}: {first:?} vs {v:?}");
    }
    // Verify trace_ray hits the middle candle patch instead of passing through to the back wall.
    let start = [-574.0f32, -755.0, 311.0];
    let target = [-568.0f32, -840.0, 311.0];
    let d = [target[0] - start[0], target[1] - start[1], target[2] - start[2]];
    let len = (d[0]*d[0] + d[1]*d[1] + d[2]*d[2]).sqrt();
    let dir = [d[0]/len, d[1]/len, d[2]/len];
    let hit = map.trace_ray(start, dir, 200.0).expect("expected trace_ray to hit middle candle");
    assert!(hit[1] > -845.0, "expected bullet ray to hit candle front (~-836), not back wall (-848): {hit:?}");
}

#[test]
fn og_bot_weapon_fire_cooldowns_and_burst_pause() {
    let mut burst = 0.0f32;
    let mut pause = 0.0f32;

    // Parallel timers (`max`, NOT `+`) per OG `AICallback_*_Fire_Check*` (`0x100af630`–`0x100b6360`).
    // Pistol (0): max(wdef_interval, (9 - skill) * 0.22).
    let p0 = sim::bot_weapon_fire_cooldown(0, 0, 0.25, 0.8, 0, true, &mut burst, &mut pause);
    let p9 = sim::bot_weapon_fire_cooldown(0, 9, 0.25, 0.8, 0, true, &mut burst, &mut pause);
    assert!((p0 - 1.98).abs() < 1e-4, "p0={p0}");
    assert!((p9 - 0.25).abs() < 1e-4, "p9={p9}");

    // Shotgun (2): max(wdef_interval, 0.35, (9 - skill) * 0.20).
    let sg5 = sim::bot_weapon_fire_cooldown(2, 5, 0.2, 0.8, 1, true, &mut burst, &mut pause);
    let sg9 = sim::bot_weapon_fire_cooldown(2, 9, 0.2, 0.8, 1, true, &mut burst, &mut pause);
    assert!((sg5 - 0.80).abs() < 1e-4, "sg5={sg5}");
    assert!((sg9 - 0.35).abs() < 1e-4, "sg9={sg9}");

    // Rifle (4): max(fire_interval, rifle_delay, (9 - skill) * 0.20).
    let r4 = sim::bot_weapon_fire_cooldown(4, 4, 0.5, 1.0, 0, true, &mut burst, &mut pause);
    assert!((r4 - 1.0).abs() < 1e-4, "r4={r4}");

    // Grenade (3) and Rocket (5): max(wdef_interval, (9 - skill) * 0.35).
    let gl0 = sim::bot_weapon_fire_cooldown(3, 0, 0.7, 0.8, 0, true, &mut burst, &mut pause);
    let rl9 = sim::bot_weapon_fire_cooldown(5, 9, 0.8, 0.8, 3, true, &mut burst, &mut pause);
    assert!((gl0 - 3.15).abs() < 1e-4, "gl0={gl0}");
    assert!((rl9 - 0.8).abs() < 1e-4, "rl9={rl9}");

    // Elektra (7) and Machinegun (1): tier-0 visible bursts for 1.5 + s * 0.2, then pauses
    // for (9 - s) * 0.2; Elektra uses wdef_interval (not hardcoded 0.1).
    burst = 0.0;
    pause = 0.0;
    for _ in 0..45 {
        let cd = sim::bot_weapon_fire_cooldown(7, 0, 0.033, 0.8, 0, true, &mut burst, &mut pause);
        assert!((cd - 0.033).abs() < 1e-4);
    }
    let _ = sim::bot_weapon_fire_cooldown(7, 0, 0.033, 0.8, 0, true, &mut burst, &mut pause);
    assert!((pause - 1.8).abs() < 1e-4, "elektra tier-0 pause={pause}");
    burst = 0.0;
    pause = 0.0;
    for _ in 0..14 {
        let cd = sim::bot_weapon_fire_cooldown(1, 0, 0.1, 0.8, 0, true, &mut burst, &mut pause);
        assert!((cd - 0.1).abs() < 1e-4);
        assert_eq!(pause, 0.0);
    }
    let _ = sim::bot_weapon_fire_cooldown(1, 0, 0.1, 0.8, 0, true, &mut burst, &mut pause);
    assert!((pause - 1.8).abs() < 1e-4, "mg tier-0 pause={pause}");
    // Tier-1 visible branch fires continuously with no burst/pause.
    burst = 0.0;
    pause = 0.0;
    for _ in 0..30 {
        let cd = sim::bot_weapon_fire_cooldown(1, 5, 0.1, 0.8, 1, true, &mut burst, &mut pause);
        assert!((cd - 0.1).abs() < 1e-4);
        assert_eq!(pause, 0.0);
    }

    // Skill-tiered aim-cone dot thresholds match OG AICallback_*_Fire_Check*.
    assert!((sim::bot_weapon_aim_dot_threshold(6, 0) - 0.65).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(0, 0) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(1, 0) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(2, 4) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(2, 5) - 0.85).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(7, 0) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(3, 0) - 0.85).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(5, 3) - 0.85).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(5, 4) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(4, 0) - 0.95).abs() < 1e-5);
    assert!(sim::bot_weapon_aim_dot_threshold(8, 0) > 0.98);

    // Turn-rate clamp wraps cleanly into (-180, 180] and caps per-step rotation.
    assert!((sim::bot_turn_toward_yaw(170.0, -170.0, 32.0) - (-170.0)).abs() < 1e-4);
    assert!((sim::bot_turn_toward_yaw(0.0, 90.0, 32.0) - 32.0).abs() < 1e-4);
    assert!((sim::bot_turn_toward_yaw(0.0, -90.0, 32.0) - (-32.0)).abs() < 1e-4);

    // OG pistol spread + skill wobble causes misses at long range (600u) instead of 100% aimbot.
    let rules = WeaponRulesOverrides::default();
    let eye = [0.0, 0.0, PLAYER_EYE_HEIGHT];
    let target_feet = [600.0, 0.0, 0.0];
    let mut s0_hits = 0usize;
    let mut s9_hits = 0usize;
    for i in 0..200u32 {
        let d0 = sim::bot_apply_og_aim_and_spread([1.0, 0.0, 0.0], 0, 0, &rules, i.wrapping_mul(17));
        if player_ray_distance(eye, d0, target_feet, 650.0).is_some() { s0_hits += 1; }
        let d9 = sim::bot_apply_og_aim_and_spread([1.0, 0.0, 0.0], 0, 9, &rules, i.wrapping_mul(17));
        if player_ray_distance(eye, d9, target_feet, 650.0).is_some() { s9_hits += 1; }
    }
    assert!(s0_hits < 150, "skill 0 pistol should miss regularly at 600u, got {s0_hits}/200");
    assert!(s9_hits > s0_hits, "skill 9 ({s9_hits}/200) should be more accurate than skill 0 ({s0_hits}/200)");
}

#[test]
fn ponr_bots_trigger_wooden_barrier_and_pass() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("PONR", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    // Place the bot inside the gatehouse trigger_multiple (`etrig[0]`, target "t3"),
    // north of the wooden barrier `rot[0]` (origin y=2692), with local player far away.
    map.bots[0].feet = [-2209.0, 2850.0, -513.0];
    let mut far_player = [5000.0f32, 5000.0, 500.0];
    let mut max_barrier_angle = 0.0f32;
    for tick in 0..180 {
        let dt = 1.0 / 30.0;
        map.set_rotator_time(tick as f32 * dt);
        map.step_rotators(&mut far_player, dt);
        map.step_bots(far_player, true, false, dt, Some(&ctf));
        max_barrier_angle = max_barrier_angle.max(map.rotators[0].door_angle);
    }
    assert!(
        max_barrier_angle > 50.0,
        "PONR wooden barrier rot[0] (t3) should open when bots enter trigger_multiple, max_angle={max_barrier_angle:.1}"
    );
}

#[test]
fn ponr_bot_parses_ladder_metadata_and_does_not_freeze_at_ladder_base() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("PONR", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let ladder_wp = map.bot_patrol_graph.iter().find(|n| {
        n.poi_type == 7
            && (n.origin[0] - (-2625.8)).abs() < 2.0
            && (n.origin[1] - 2847.6).abs() < 2.0
    });
    assert!(ladder_wp.is_some(), "expected poitype==7 ladder waypoint wp[2276] in ponr_rmp.map");
    assert_eq!(ladder_wp.unwrap().ladder_dir, Some([0.0, -1.0, 0.0]));

    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    let start = [-2621.0f32, 2851.0, -513.0];
    map.bots[0].feet = start;
    let mut max_z = start[2];
    let mut max_dxy = 0.0f32;
    for _ in 0..180 {
        map.step_bots([5000.0, 5000.0, 500.0], true, false, 1.0 / 30.0, Some(&ctf));
        max_z = max_z.max(map.bots[0].feet[2]);
        max_dxy = max_dxy.max((map.bots[0].feet[0] - start[0]).hypot(map.bots[0].feet[1] - start[1]));
    }
    assert!(
        max_z > start[2] + 40.0 || max_dxy > 48.0,
        "bot should climb or move past PONR ladder wp[2276], start={start:?} end={:?} max_z={max_z:.1} max_dxy={max_dxy:.1}",
        map.bots[0].feet
    );
}

#[test]
fn ctf_bots_do_not_freeze_on_ramps_or_oscillate_early() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=Cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Baster n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=0 m=Cat n=Cat2").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Gregor t=2 s=0 m=LR300 n=LR300_2").unwrap(),
    ];
    let dt = 1.0 / 30.0;
    let ticks = 30 * 30; // 30 seconds headless simulation

    let results: Vec<Result<(), String>> = std::thread::scope(|s| {
        let roster = &roster;
        let handles: Vec<_> = ["tmm_ctf", "af", "mining"]
            .into_iter()
            .map(|map_name| {
                s.spawn(move || -> Result<(), String> {
                    let mut map = load_slv_map(map_name, &data.join("Maps"), Some(data), |_| None)
                        .map_err(|e| format!("failed to load {map_name}: {e}"))?;
                    let [blue_base, red_base] = map
                        .ctf_bases
                        .ok_or_else(|| format!("{map_name} missing ctf_bases"))?;
                    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
                    map.spawn_bot_previews(data, roster, true, |_| None);

                    let n = map.bots.len();
                    let mut anchor_pos: Vec<[f32; 3]> = map.bots.iter().map(|b| b.feet).collect();
                    let mut still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_info: Vec<String> = vec![String::new(); n];
                    let mut last_target: Vec<Option<[f32; 3]>> = vec![None; n];
                    let mut target_flips: Vec<usize> = vec![0; n];

                    let mut dummy_feet = [9999.0f32, 9999.0, 9999.0];
                    let mut dummy_vel = [0.0f32; 3];
                    for tick in 0..ticks {
                        // Place spectator player far outside the map so combat with player doesn't mask nav bugs.
                        map.step_lifts(&mut dummy_feet, &mut dummy_vel, dt);
                        map.step_bots(dummy_feet, true, false, dt, Some(&ctf));
                        map.step_pickups(dummy_feet, 0, 0, dt);
                        for (i, b) in map.bots.iter().enumerate() {
                            if b.health <= 0 {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                                continue;
                            }
                            let d3 = ((b.feet[0] - anchor_pos[i][0]).powi(2)
                                + (b.feet[1] - anchor_pos[i][1]).powi(2)
                                + (b.feet[2] - anchor_pos[i][2]).powi(2))
                            .sqrt();
                            let at_base = b.nav_path_target.is_some_and(|t| {
                                (t[0] - blue_base[0]).hypot(t[1] - blue_base[1]) < 48.0
                                    || (t[0] - red_base[0]).hypot(t[1] - red_base[1]) < 48.0
                            });
                            let on_vertical_lift = map.waypoint_on_lift(b.feet)
                                || b
                                    .active_nav_path
                                    .get(b.nav_path_cursor)
                                    .is_some_and(|&wp| map.waypoint_on_lift(wp));
                            if d3 < 24.0 && b.nav_path_target.is_some() && !at_base && !on_vertical_lift {
                                still_ticks[i] += 1;
                                if still_ticks[i] > max_still_ticks[i] {
                                    max_still_ticks[i] = still_ticks[i];
                                    max_still_info[i] = format!(
                                        "t={:.1}s pos=({:.0},{:.0},{:.0}) tgt={:?} wp={:?} stuck={:.2}",
                                        tick as f32 * dt,
                                        b.feet[0],
                                        b.feet[1],
                                        b.feet[2],
                                        b.nav_path_target,
                                        b.active_nav_path.get(b.nav_path_cursor).copied(),
                                        b.stuck_time,
                                    );
                                }
                            } else {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                            }
                            if b.nav_path_target != last_target[i] {
                                if last_target[i].is_some() && b.nav_path_target.is_some() {
                                    target_flips[i] += 1;
                                }
                                last_target[i] = b.nav_path_target;
                            }
                        }
                    }

                    for i in 0..n {
                        // Allow up to 4.0s for riding a slow elevator shaft (`mining` ~2.5s).
                        if max_still_ticks[i] >= 120 {
                            return Err(format!(
                                "{map_name} bot={i} froze for {:.1}s: {}",
                                max_still_ticks[i] as f32 * dt,
                                max_still_info[i]
                            ));
                        }
                        if target_flips[i] > 20 {
                            return Err(format!(
                                "{map_name} bot={i} oscillated nav target {} times in 30s",
                                target_flips[i]
                            ));
                        }
                    }
                    Ok(())
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for res in results {
        if let Err(msg) = res {
            panic!("{msg}");
        }
    }
}

#[test]
#[ignore]
fn all_maps_bots_do_not_freeze_or_oscillate() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let maps_dir = data.join("Maps");
    let mut map_names: Vec<String> = std::fs::read_dir(&maps_dir)
        .expect("read Maps dir")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("slv")) {
                p.file_stem().and_then(|s| s.to_str()).map(str::to_owned)
            } else {
                None
            }
        })
        .collect();
    map_names.sort();
    if let Ok(filter) = std::env::var("SHINE_SOAK_MAPS") {
        let wanted: Vec<String> = filter
            .split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if !wanted.is_empty() {
            map_names.retain(|m| wanted.iter().any(|w| m.eq_ignore_ascii_case(w)));
            assert!(
                !map_names.is_empty(),
                "SHINE_SOAK_MAPS={filter:?} matched 0 maps in {}",
                maps_dir.display()
            );
        }
    }

    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=Cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Baster n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=0 m=Cat n=Cat2").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Gregor t=2 s=0 m=LR300 n=LR300_2").unwrap(),
    ];
    let dt = 1.0 / 30.0;
    let ticks = 30 * 30;
    let failures = std::sync::Mutex::new(Vec::new());
    let next_idx = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(map_names.len().max(1));

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let idx = next_idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(map_name) = map_names.get(idx) else {
                        break;
                    };
                    let mut map = match load_slv_map(map_name, &maps_dir, Some(data), |_| None) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("[SKIP] {map_name}: load failed: {e}");
                            continue;
                        }
                    };
                    let ctf = map
                        .ctf_bases
                        .map(|[blue_base, red_base]| crate::engine::ctf::CtfMatch::new(blue_base, red_base));
                    let team_game = ctf.is_some() || !map.dom_points.is_empty();
                    let mode = if ctf.is_some() {
                        "CTF"
                    } else if !map.dom_points.is_empty() {
                        "DOM"
                    } else {
                        "TDM"
                    };
                    map.spawn_bot_previews(data, &roster, team_game, |_| None);
                    if map.bots.is_empty() {
                        eprintln!("[SKIP] {map_name} ({mode}): no bot spawns");
                        continue;
                    }

                    let n = map.bots.len();
                    let mut anchor_pos: Vec<[f32; 3]> = map.bots.iter().map(|b| b.feet).collect();
                    let mut still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_info: Vec<String> = vec![String::new(); n];
                    let mut last_target: Vec<Option<[f32; 3]>> = vec![None; n];
                    let mut target_flips: Vec<usize> = vec![0; n];
                    let mut flip_pairs: Vec<std::collections::HashMap<([i32; 3], [i32; 3]), usize>> =
                        vec![std::collections::HashMap::new(); n];
                    let mut dummy_feet = [9999.0f32, 9999.0, 9999.0];
                    let mut dummy_vel = [0.0f32; 3];

                    for tick in 0..ticks {
                        map.step_lifts(&mut dummy_feet, &mut dummy_vel, dt);
                        map.step_bots(dummy_feet, team_game, false, dt, ctf.as_ref());
                        map.step_pickups(dummy_feet, 0, 0, dt);
                        if !map.dom_points.is_empty() {
                            map.step_domination(dummy_feet, false, dt);
                        }
                        for (i, b) in map.bots.iter().enumerate() {
                            if b.health <= 0 {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                                continue;
                            }
                            let at_base = ctf.as_ref().is_some_and(|c| {
                                b.nav_path_target.is_some_and(|t| {
                                    (t[0] - c.bases[0][0]).hypot(t[1] - c.bases[0][1]) < 48.0
                                        || (t[0] - c.bases[1][0]).hypot(t[1] - c.bases[1][1]) < 48.0
                                })
                            });
                            let d3 = ((b.feet[0] - anchor_pos[i][0]).powi(2)
                                + (b.feet[1] - anchor_pos[i][1]).powi(2)
                                + (b.feet[2] - anchor_pos[i][2]).powi(2))
                            .sqrt();
                            let on_vertical_lift = map.waypoint_on_lift(b.feet)
                                || b
                                    .active_nav_path
                                    .get(b.nav_path_cursor)
                                    .is_some_and(|&wp| map.waypoint_on_lift(wp));
                            if d3 < 24.0 && b.nav_path_target.is_some() && !at_base && !on_vertical_lift {
                                still_ticks[i] += 1;
                                if still_ticks[i] > max_still_ticks[i] {
                                    max_still_ticks[i] = still_ticks[i];
                                    max_still_info[i] = format!(
                                        "t={:.1}s pos=({:.0},{:.0},{:.0}) tgt={:?} wp={:?} stuck={:.2}",
                                        tick as f32 * dt,
                                        b.feet[0],
                                        b.feet[1],
                                        b.feet[2],
                                        b.nav_path_target,
                                        b.active_nav_path.get(b.nav_path_cursor).copied(),
                                        b.stuck_time,
                                    );
                                }
                            } else {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                            }
                            if b.nav_path_target != last_target[i] {
                                if let (Some(prev), Some(curr)) = (last_target[i], b.nav_path_target) {
                                    target_flips[i] += 1;
                                    let q = |p: [f32; 3]| [p[0].round() as i32, p[1].round() as i32, p[2].round() as i32];
                                    let (a, c) = (q(prev), q(curr));
                                    let key = if a <= c { (a, c) } else { (c, a) };
                                    *flip_pairs[i].entry(key).or_insert(0) += 1;
                                }
                                last_target[i] = b.nav_path_target;
                            }
                        }
                    }

                    let describe_target = |q: [i32; 3]| -> String {
                        let pt = [q[0] as f32, q[1] as f32, q[2] as f32];
                        if let Some(p) = map.pickups.iter().find(|p| {
                            (p.origin[0] - pt[0]).abs() <= 4.0
                                && (p.origin[1] - pt[1]).abs() <= 4.0
                                && (p.origin[2] - pt[2]).abs() <= 4.0
                        }) {
                            return format!("{:?}@({},{},{})", p.kind, q[0], q[1], q[2]);
                        }
                        if let Some([b, r]) = map.ctf_bases {
                            if (b[0] - pt[0]).hypot(b[1] - pt[1]) <= 16.0 {
                                return format!("blue_flag@({},{},{})", q[0], q[1], q[2]);
                            }
                            if (r[0] - pt[0]).hypot(r[1] - pt[1]) <= 16.0 {
                                return format!("red_flag@({},{},{})", q[0], q[1], q[2]);
                            }
                        }
                        format!("({},{},{})", q[0], q[1], q[2])
                    };

                    let mut local_failures = Vec::new();
                    for i in 0..n {
                        let bot_label = format!(
                            "{}/{}",
                            String::from_utf8_lossy(map.bots[i].roster.option(b"n").unwrap_or(&map.bots[i].roster.logic)),
                            String::from_utf8_lossy(&map.bots[i].roster.logic),
                        );
                        if max_still_ticks[i] >= 120 {
                            local_failures.push(format!(
                                "{map_name} ({mode}) bot={i} ({bot_label}) froze for {:.1}s: {}",
                                max_still_ticks[i] as f32 * dt,
                                max_still_info[i]
                            ));
                        }
                        if target_flips[i] > 20 {
                            let top_pair = flip_pairs[i]
                                .iter()
                                .max_by_key(|(_, cnt)| **cnt)
                                .map(|(&(a, c), &cnt)| format!(" [top: {} <-> {} ({cnt}x)]", describe_target(a), describe_target(c)))
                                .unwrap_or_default();
                            local_failures.push(format!(
                                "{map_name} ({mode}) bot={i} ({bot_label}) oscillated nav target {} times in 30s{top_pair}",
                                target_flips[i]
                            ));
                        }
                    }
                    if !local_failures.is_empty() {
                        failures.lock().unwrap().extend(local_failures);
                    }
                }
            });
        }
    });

    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    assert!(
        failures.is_empty(),
        "all-maps bot soak found {} issue(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn bot_shotgun_emits_reload_sound_only_with_remaining_ammo() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [
        b"Mario t=1 s=9 m=lr300 n=Instructor c=1".as_slice(),
        b"Baster t=2 s=0 m=Fatman n=Fatman c=2".as_slice(),
    ].map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s).unwrap());
    map.spawn_bot_previews(data, &entries, true, |_| None);
    let origin = map.spawn_pos;
    let eye = [origin[0], origin[1], origin[2] + PLAYER_EYE_HEIGHT];
    let target = [[48.0, 0.0], [-48.0, 0.0], [0.0, 48.0], [0.0, -48.0]]
        .into_iter().map(|d| [origin[0] + d[0], origin[1] + d[1], origin[2]])
        .find(|p| {
            let delta = [p[0] - origin[0], p[1] - origin[1], 0.0];
            !map.box_solid(*p, PLAYER_RADIUS, PLAYER_HEIGHT)
                && map.trace_ray(eye, [delta[0] / 48.0, delta[1] / 48.0, 0.0], 48.0).is_none()
        }).expect("open position near player spawn");
    let yaw = (target[1] - origin[1]).atan2(target[0] - origin[0]).to_degrees();
    let far_player = [origin[0] + 10000.0, origin[1] + 10000.0, origin[2]];

    // Case 1: ammo remains after firing -> reload sound fires after 13.0 * ft.
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].owned_weapons = [true, false, true, false, false, false, false, false, false];
    map.bots[0].ammo[2] = 2;
    map.bots[0].active_weapon = 2;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    let first = map.step_bots(far_player, true, false, 0.01, None);
    assert!(first.shots.iter().any(|&(_, w)| w == 2), "bot should fire shotgun");
    assert!(
        !first.surface_sounds.iter().any(|&(p, _)| p == "weapon/shotgun/shotgun_reload.wav"),
        "reload sound must wait until after fire animation ends"
    );
    let ft = map.view_weapon_frame_time(2);
    let steps = (13.0_f32 * ft / 0.02_f32).ceil() as usize + 2;
    let mut heard_reload = false;
    for _ in 0..steps {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/shotgun/shotgun_reload.wav") {
            heard_reload = true;
            break;
        }
    }
    assert!(heard_reload, "bot shotgun must emit reload sound when ammo remains");

    // Case 2: firing the last shell (ammo 1 -> 0) -> no reload sound.
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].ammo[2] = 1;
    map.bots[0].active_weapon = 2;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[0].reload_sound_timer = None;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    let last_shot = map.step_bots(far_player, true, false, 0.01, None);
    assert!(last_shot.shots.iter().any(|&(_, w)| w == 2), "bot should fire last shotgun shell");
    let mut heard_empty_reload = false;
    for _ in 0..steps {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/shotgun/shotgun_reload.wav") {
            heard_empty_reload = true;
            break;
        }
    }
    assert!(!heard_empty_reload, "bot shotgun must not emit reload sound when out of ammo");
}

#[test]
fn bot_gl_hyperblaster_and_weapon_change_sounds_match_og() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [
        b"Mario t=1 s=9 m=lr300 n=Instructor c=1".as_slice(),
        b"Baster t=2 s=0 m=Fatman n=Fatman c=2".as_slice(),
    ].map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s).unwrap());
    map.spawn_bot_previews(data, &entries, true, |_| None);
    let origin = map.spawn_pos;
    let eye = [origin[0], origin[1], origin[2] + PLAYER_EYE_HEIGHT];
    let target = [[48.0, 0.0], [-48.0, 0.0], [0.0, 48.0], [0.0, -48.0]]
        .into_iter().map(|d| [origin[0] + d[0], origin[1] + d[1], origin[2]])
        .find(|p| {
            let delta = [p[0] - origin[0], p[1] - origin[1], 0.0];
            !map.box_solid(*p, PLAYER_RADIUS, PLAYER_HEIGHT)
                && map.trace_ray(eye, [delta[0] / 48.0, delta[1] / 48.0, 0.0], 48.0).is_none()
        }).expect("open position near player spawn");
    let yaw = (target[1] - origin[1]).atan2(target[0] - origin[0]).to_degrees();
    let far_player = [origin[0] + 10000.0, origin[1] + 10000.0, origin[2]];

    // Grenade launcher reload sound + weapon/change.wav on switch from pistol (0 -> 3).
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].owned_weapons = [true, false, false, true, false, false, true, false, false];
    map.bots[0].ammo[3] = 2;
    map.bots[0].ammo[6] = 0;
    map.bots[0].active_weapon = 0;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    // OG `CheckOrRequestBotWeapon` (`0x100af500`): switching tick emits `weapon/change.wav`
    // and requests the weapon without firing; next tick after the switch delay fires GL.
    let gl_switch = map.step_bots(far_player, true, false, 0.01, None);
    assert_eq!(map.bots[0].active_weapon, 3, "bot should switch to grenade launcher");
    assert!(
        gl_switch.surface_sounds.iter().any(|&(p, _)| p == "weapon/change.wav"),
        "switching weapons should emit weapon/change.wav"
    );
    let gl_fire = map.step_bots(far_player, true, false, 0.11, None);
    assert!(gl_fire.shots.iter().any(|&(_, w)| w == 3), "bot should fire grenade launcher");
    let gl_ft = map.view_weapon_frame_time(3);
    let gl_steps = (9.0_f32 * gl_ft / 0.02_f32).ceil() as usize + 2;
    let mut heard_gl_reload = false;
    for _ in 0..gl_steps {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/gl/reload.wav") {
            heard_gl_reload = true;
            break;
        }
    }
    assert!(heard_gl_reload, "bot grenade launcher must emit reload sound when ammo remains");

    // Hyperblaster spin-up (`start_1.wav`) and spin-down (`stop.wav`).
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].ammo[3] = 0;
    map.bots[0].ammo[6] = 10;
    map.bots[0].active_weapon = 6;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[0].reload_sound_timer = None;
    map.bots[0].hyperblaster_stop_timer = None;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    let hb1 = map.step_bots(far_player, true, false, 0.01, None);
    assert!(hb1.shots.iter().any(|&(_, w)| w == 6), "bot should fire hyperblaster");
    assert!(
        hb1.surface_sounds.iter().any(|&(p, _)| p == "weapon/hyperblaster/start_1.wav"),
        "hyperblaster start must emit start_1.wav"
    );
    // Second consecutive shot refreshes the timer without repeating start_1.wav.
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].health = 100;
    let hb2 = map.step_bots(far_player, true, false, 0.01, None);
    assert!(
        !hb2.surface_sounds.iter().any(|&(p, _)| p == "weapon/hyperblaster/start_1.wav"),
        "continuous hyperblaster fire must not repeat start_1.wav"
    );
    // Stopping fire emits stop.wav after ~0.25s.
    let mut heard_stop = false;
    for _ in 0..16 {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/hyperblaster/stop.wav") {
            heard_stop = true;
            break;
        }
    }
    assert!(heard_stop, "hyperblaster stop must emit stop.wav");
}

#[test]
fn ammo_pickup_blocked_at_max_ammo() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let ammo_kind = PickupKind::Ammo { weapon_idx: 2, amount: 10 };
    map.pickups = vec![PickupItem {
        entity_slot: None,
        kind: ammo_kind,
        origin: [0.0, 0.0, 0.0],
        yaw: 0.0,
        model_index: 0,
        respawn_timer: 0.0,
        despawn_timer: None,
        drop_to_floor: false,
        mins: [-10.0, -10.0, 0.0],
        maxs: [10.0, 10.0, 16.0],
    }];
    let cap = PickupKind::max_ammo_for_weapon(2);
    let mut full_ammo = [0; 9];
    full_ammo[2] = cap;
    assert!(
        map.step_pickups_with_ammo([0.0, 0.0, 0.0], 100, 0, &full_ammo, 0.1).is_empty(),
        "must not pick up ammo when already at max ammo"
    );
    assert_eq!(map.pickups[0].respawn_timer, 0.0);

    let mut below_cap = [0; 9];
    below_cap[2] = cap - 5;
    let picked = map.step_pickups_with_ammo([0.0, 0.0, 0.0], 100, 0, &below_cap, 0.1);
    assert_eq!(picked, vec![ammo_kind], "should pick up ammo when below max ammo");
    assert!(map.pickups[0].respawn_timer > 0.0);
}

#[test]
fn bot_aiming_while_running_and_og_locomotion_match_shineeng() {
    let make_action = |name: &[u8]| crate::renderer::formats::sma::Action {
        name: name.to_vec(),
        frame_time: Some(0.1),
        track_count: 1,
        tracks: vec![crate::renderer::formats::sma::BoneTrack {
            bone_name: b"Legs".to_vec(),
            keys: vec![crate::renderer::formats::sma::KeyFrame {
                frame: 5, flags: 0, rotation: [0.0; 3], translation: [0.0; 3],
            }],
        }],
    };
    let actions = vec![
        make_action(b"staying_legs"),
        make_action(b"running_legs"),
        make_action(b"walkback_legs"),
        make_action(b"jumping_legs"),
        make_action(b"swim_3_baked_45grade"),
        make_action(b"staying_shotgun2"),
        make_action(b"running_shotgun2"),
        make_action(b"firing_shotgun2"),
        make_action(b"switching_shotgun2"),
    ];
    let bones = vec![
        b"Waist".to_vec(),
        b"Neck".to_vec(),
        b"LeftHip".to_vec(),
        b"RightHip".to_vec(),
    ];

    // Running while aiming (between shots): must keep `firing_shotgun2` frame 0 and Waist 32.76 + pitch*0.75.
    let aiming_run = BotAnimParams {
        velocity: [220.0, 0.0, 0.0],
        yaw_deg: 0.0,
        aim_pitch_deg: -20.0,
        time_sec: 0.35,
        fire_age: None,
        aiming: true,
        active_weapon: 2,
        switch_remaining: 0.0,
        pain_remaining: 0.0,
        on_ground: true,
        crouching: false,
        water_level: 0,
    };
    let slots = bot_animation_slots_full(&actions, &aiming_run).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"running_legs"));
    assert!(actions[slots[1].action_index].name.eq_ignore_ascii_case(b"firing_shotgun2"));
    assert_eq!(slots[1].frame, 0);
    let rots = bot_bone_rotation_overrides(&bones, &aiming_run);
    assert!(rots.contains(&(0, [32.76, -15.0, 0.0])));
    assert!(rots.contains(&(1, [0.0, 0.0, -15.0])));

    // Running without aiming: drops to `running_shotgun2` and clears Waist fire tilt.
    let mut patrol_run = aiming_run;
    patrol_run.aiming = false;
    patrol_run.aim_pitch_deg = 0.0;
    let slots = bot_animation_slots_full(&actions, &patrol_run).unwrap();
    assert!(actions[slots[1].action_index].name.eq_ignore_ascii_case(b"running_shotgun2"));
    assert!(bot_bone_rotation_overrides(&bones, &patrol_run).is_empty());

    // Backward movement selects `walkback_legs`.
    let mut back = patrol_run;
    back.velocity = [-200.0, 0.0, 0.0];
    let slots = bot_animation_slots_full(&actions, &back).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"walkback_legs"));

    // Strafing left/right applies ±30° hip yaw overrides (OG 0x100112b0 / 0x100111f0).
    let mut strafe_left = patrol_run;
    strafe_left.velocity = [0.0, 200.0, 0.0];
    let rots = bot_bone_rotation_overrides(&bones, &strafe_left);
    assert!(rots.contains(&(2, [0.0, 30.0, 0.0])));
    assert!(rots.contains(&(3, [0.0, 30.0, 0.0])));
    let mut strafe_right = patrol_run;
    strafe_right.velocity = [0.0, -200.0, 0.0];
    let rots = bot_bone_rotation_overrides(&bones, &strafe_right);
    assert!(rots.contains(&(2, [0.0, -30.0, 0.0])));
    assert!(rots.contains(&(3, [0.0, -30.0, 0.0])));

    // Jumping selects `jumping_legs`; deep water selects `swim_3_baked_45grade`.
    let mut jumping = patrol_run;
    jumping.on_ground = false;
    jumping.velocity = [100.0, 0.0, 150.0];
    let slots = bot_animation_slots_full(&actions, &jumping).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"jumping_legs"));

    let mut swimming = patrol_run;
    swimming.water_level = 3;
    let slots = bot_animation_slots_full(&actions, &swimming).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"swim_3_baked_45grade"));

    // Weapon switch plays `switching_shotgun2`.
    let mut switching = aiming_run;
    switching.switch_remaining = 0.2;
    let slots = bot_animation_slots_full(&actions, &switching).unwrap();
    assert!(actions[slots[1].action_index].name.eq_ignore_ascii_case(b"switching_shotgun2"));
}

#[test]
fn mirror_player_lod_keeps_distinct_animation_and_skin_binds() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(map.load_local_player_model(data, b"fatman", false, None, |_| Some(1)));
    let base = map.local_player_model.as_ref().unwrap();
    let (lod, skin) = &base.lods[0];
    let pose = lod.model.mesh.skeleton.as_ref().unwrap();
    let original = base.model.mesh.skeleton.as_ref().unwrap();
    assert_eq!(pose.scale, skin.scale);
    assert_ne!(pose.scale, original.scale);
    assert_eq!(pose.pose_bones.as_ref().unwrap()[1].base_rotation,
        original.pose_bones.as_ref().unwrap()[1].base_rotation);
    assert_ne!(pose.pose_bones.as_ref().unwrap()[1].base_rotation,
        skin.pose_bones.as_ref().unwrap()[1].base_rotation);
    let tracks = crate::renderer::formats::sma::bind_tracks(&lod.actions[0], &pose.bone_names).unwrap();
    assert!(tracks.iter().copied().eq(0..tracks.len()));
}

#[test]
fn shipped_models_walkback_and_strafe_animate_properly() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    for name in ["baster", "cat", "lr300", "ron", "soldier", "fatman", "kc_301f", "paul", "rd_600m", "rock_ray"] {
        let filename = format!("{name}.smd");
        let path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(mesh.prepare_rigid_player_preview(), "{name}");
        let actions = player_animation_actions(data, name.as_bytes());
        let skeleton = mesh.skeleton.as_ref().unwrap();
        let source = mesh.rigid_source_vertices.as_deref().unwrap();

        let make_params = |vel: [f32; 3], time_sec: f32, aiming: bool, on_ground: bool, water_level: u8| BotAnimParams {
            velocity: vel,
            yaw_deg: 0.0,
            aim_pitch_deg: if aiming { -10.0 } else { 0.0 },
            time_sec,
            fire_age: None,
            aiming,
            active_weapon: 2,
            switch_remaining: 0.0,
            pain_remaining: 0.0,
            on_ground,
            crouching: false,
            water_level,
        };

        // Verify walkback_legs loads, binds, and animates across time with aiming=true.
        let p0 = make_params([-200.0, 0.0, 0.0], 0.1, true, true, 0);
        let p1 = make_params([-200.0, 0.0, 0.0], 0.4, true, true, 0);
        let s0 = bot_animation_slots_full(&actions, &p0).unwrap();
        let s1 = bot_animation_slots_full(&actions, &p1).unwrap();
        assert!(actions[s0[0].action_index].name.eq_ignore_ascii_case(b"walkback_legs"), "{name}");
        let r0 = bot_bone_rotation_overrides(&skeleton.bone_names, &p0);
        let r1 = bot_bone_rotation_overrides(&skeleton.bone_names, &p1);
        let v0 = skeleton.layered_rigid_vertices(source, &actions, &s0, true)
            .unwrap_or_else(|e| panic!("{name} walkback s0 failed: {e}"));
        let m0 = skeleton.layered_pose_matrices_with_rotations(&actions, &s0, true, &r0)
            .unwrap_or_else(|e| panic!("{name} walkback m0 failed: {e}"));
        let m1 = skeleton.layered_pose_matrices_with_rotations(&actions, &s1, true, &r1)
            .unwrap_or_else(|e| panic!("{name} walkback m1 failed: {e}"));
        assert_ne!(m0, m1, "{name} walkback_legs must animate over time");
        assert!(!v0.is_empty());

        // Verify strafe hip overrides actually resolve to L_hip / R_hip.
        let strafe = make_params([0.0, 200.0, 0.0], 0.2, false, true, 0);
        let srots = bot_bone_rotation_overrides(&skeleton.bone_names, &strafe);
        assert_eq!(srots.len(), 2, "{name} should resolve both L_hip and R_hip, got {srots:?}");
    }
}

#[test]
fn demo_animation_tracks_each_actor_and_resets_on_respawn() {
    use crate::engine::demo::object_state::ObjectState;
    let mut actor = ObjectState { number: 17, fields: [0; 54] };
    actor.fields[0] = 2;
    actor.fields[44] = 2;
    let mut other = actor.clone();
    other.number = 18;
    let mut previous = Vec::new();
    for frame in 0..=8 {
        let time = frame as f32 * 0.05;
        let moving = DemoRenderEntity::from_snapshot(
            &actor, "players/ron.smd", [time * 200.0, 0.0, 0.0], 0.0, time, None, None, &mut previous,
        );
        let idle = DemoRenderEntity::from_snapshot(
            &other, "players/ron.smd", [0.0; 3], 0.0, time, None, None, &mut previous,
        );
        previous = vec![moving, idle];
    }
    assert_eq!(previous[0].animation.as_ref().unwrap().leg_state(), LegAnimState::Running);
    assert_eq!(previous[1].animation.as_ref().unwrap().leg_state(), LegAnimState::Staying);
    actor.fields[51] = 1;
    let respawn = DemoRenderEntity::from_snapshot(
        &actor, "players/ron.smd", [90.0, 0.0, 0.0], 0.0, 0.45, None, None, &mut previous,
    );
    assert_eq!(respawn.animation.unwrap().leg_frame(), 0.0);
    other.fields[0] = 0;
    let rigid = DemoRenderEntity::from_snapshot(
        &other, "players/ron.smd", [0.0; 3], 0.0, 0.45, None, None, &mut previous,
    );
    assert!(rigid.animation.is_none());
}

#[test]
fn player_anim_state_resists_knockback_flicker_and_crossfades_smoothly() {
    let mut anim = PlayerAnimState::new(2, 0.0);
    let dt = 1.0 / 30.0;
    let base_in = |vel: [f32; 3], on_ground: bool, jumped: bool, aiming: bool, fired: bool| PlayerAnimInput {
        velocity: vel,
        yaw_deg: 0.0,
        aim_pitch_deg: -12.0,
        active_weapon: 2,
        aiming,
        fired,
        switching: false,
        switch_progress: None,
        on_ground,
        jumped,
        crouching: false,
        water_level: 0,
    };

    // Accelerate forward -> transitions smoothly from Staying to Running.
    for _ in 0..6 {
        anim.step(base_in([240.0, 0.0, 0.0], true, false, true, false), dt);
    }
    assert_eq!(anim.leg_state(), LegAnimState::Running);
    assert!(anim.is_leg_crossfading(), "transition into Running should crossfade");
    for _ in 0..10 {
        anim.step(base_in([240.0, 0.0, 0.0], true, false, true, false), dt);
    }
    let bones = vec![b"Waist".to_vec(), b"Neck".to_vec(), b"L_hip".to_vec(), b"R_hip".to_vec()];
    let rots_run = anim.bone_rotations(&bones);
    let waist_run = rots_run.iter().find(|&&(i, _)| i == 0).unwrap().1;
    assert!((waist_run[0] - 32.76).abs() < 2.0, "running+aiming should apply Waist +32.76°, got {waist_run:?}");

    // 2-tick bullet knockback (upward bump + brief velocity reversal) must NOT blink to Jumping or WalkBack.
    for _ in 0..2 {
        anim.step(base_in([-90.0, 0.0, 75.0], false, false, true, false), dt);
    }
    assert_eq!(anim.leg_state(), LegAnimState::Running, "brief knockback must not snap to Jumping/WalkBack");

    // Sustained backward retreat transitions smoothly to WalkBack, animates continuously,
    // and clears Waist +32.76° (since walkback_legs already rotates _pelvis by +32.76°).
    for _ in 0..8 {
        anim.step(base_in([-220.0, 0.0, 0.0], true, false, true, false), dt);
    }
    assert_eq!(anim.leg_state(), LegAnimState::WalkBack);
    let f0 = anim.leg_frame();
    for _ in 0..12 {
        anim.step(base_in([-220.0, 0.0, 0.0], true, false, true, false), dt);
    }
    let f1 = anim.leg_frame();
    assert!((f1 - f0).abs() > 1.0, "walkback animation must keep advancing (f0={f0}, f1={f1})");
    let rots_back = anim.bone_rotations(&bones);
    let waist_back = rots_back.iter().find(|&&(i, _)| i == 0).map_or([0.0; 3], |&(_, r)| r);
    assert!(waist_back[0].abs() < 2.0, "walkback must not double-twist Waist +32.76°, got {waist_back:?}");

    // Genuine jump enters Jumping and returns on landing.
    anim.step(base_in([120.0, 0.0, 260.0], false, true, false, false), dt);
    assert_eq!(anim.leg_state(), LegAnimState::Jumping);
    for _ in 0..5 {
        anim.step(base_in([120.0, 0.0, -50.0], false, false, false, false), dt);
    }
    anim.step(base_in([200.0, 0.0, 0.0], true, false, false, false), dt);
    assert_eq!(anim.leg_state(), LegAnimState::Running);

    // Firing plays full weapon fire cycle then returns smoothly.
    anim.step(base_in([200.0, 0.0, 0.0], true, false, true, true), dt);
    assert_eq!(anim.upper_state(), UpperAnimState::Firing);
    for _ in 0..15 {
        anim.step(base_in([200.0, 0.0, 0.0], true, false, false, false), dt);
    }
    assert_eq!(anim.upper_state(), UpperAnimState::Running);

    // Verify shipped models evaluate crossfaded poses cleanly without NaN or exploded bounds.
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    for name in ["ron", "fatman", "lr300", "cat"] {
        let filename = format!("{name}.smd");
        let path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(mesh.prepare_rigid_player_preview(), "{name}");
        let actions = player_animation_actions(data, name.as_bytes());
        let bot_model = LoadedBotModel {
            lods: Vec::new(),
            model: LoadedPickupModel { mesh, texture_id: 0, lighting_diffuse: true, cull_mode: 2 },
            actions,
            anim_scale: None,
            weapon_bone: None,
            vertex_group: Vec::new(),
            is_robotic: name == "lr300",
        };
        let mut a = PlayerAnimState::new(2, 0.0);
        for _ in 0..5 {
            a.step(base_in([240.0, 0.0, 0.0], true, false, true, true), dt);
        }
        let (verts, mats) = pose_bot_model_stateful(&bot_model, &a).expect("stateful pose");
        assert!(!verts.is_empty() && !mats.is_empty());
        let max_abs = verts.iter().flatten().fold(0.0f32, |acc, &v| {
            assert!(v.is_finite(), "{name} nonfinite vertex");
            acc.max(v.abs())
        });
        assert!(max_abs < 85.0, "{name} exploded bounds: {max_abs}");
    }
}

#[test]
fn stencil_shadow_edges_weld_seams_and_orient_quads_outward() {
    // Clamping keeps horizontal/upward lights projecting downward onto the floor.
    let horiz = clamp_shadow_light_dir([1.0, 0.0, 0.0]);
    assert!(horiz[2] >= 0.45 && (len3(horiz) - 1.0).abs() < 1e-4);
    let upward = clamp_shadow_light_dir([0.0, 0.0, -1.0]);
    assert!(upward[2] >= 0.99);

    // Closed unit cube centered at origin with CCW outward faces, lit from +Z:
    // top face (+Z) is front-facing, 4 sides and bottom are back-facing -> 4 silhouette edges.
    let verts = [
        [-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0],
        [-1.0, -1.0,  1.0], [1.0, -1.0,  1.0], [1.0, 1.0,  1.0], [-1.0, 1.0,  1.0],
    ];
    let faces: Vec<([u16; 3], [u16; 3])> = vec![
        ([4, 5, 6], [0; 3]), ([4, 6, 7], [0; 3]), // +Z
        ([0, 2, 1], [0; 3]), ([0, 3, 2], [0; 3]), // -Z
        ([0, 1, 5], [0; 3]), ([0, 5, 4], [0; 3]), // -Y
        ([2, 3, 7], [0; 3]), ([2, 7, 6], [0; 3]), // +Y
        ([1, 2, 6], [0; 3]), ([1, 6, 5], [0; 3]), // +X
        ([3, 0, 4], [0; 3]), ([3, 4, 7], [0; 3]), // -X
    ];
    let ldir = [0.0, 0.0, 1.0];
    let edges = collect_stencil_silhouette_edges(&verts, &faces, ldir);
    assert_eq!(edges.len(), 4);
    let e = [-ldir[0] * 10.0, -ldir[1] * 10.0, -ldir[2] * 10.0];
    for (a, b) in edges {
        // Quad rendered as (a, a+e, b+e, b) has outward normal e x (b - a).
        let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = cross3(e, ba);
        let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, 0.0];
        assert!(dot3(n, mid) > 0.0, "shadow quad normal {n:?} must point outward from cube at {mid:?}");
    }

    // Shipped player model silhouette edges must be strictly bounded (welded across bone seams).
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let path = find_relative_file_ci(Path::new(&data), &["models", "players", "ron.smd"]).unwrap();
    let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    let edges = collect_stencil_silhouette_edges(&mesh.vertices, &mesh.faces, [0.3, 0.2, 0.93]);
    assert!(!edges.is_empty() && edges.len() < mesh.faces.len(), "unexpected edge count {}", edges.len());
}

#[test]
fn mode_pickup_rules_filter_health_and_medipacks_like_og() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mk = |kind| PickupItem {
        entity_slot: None,
        kind,
        origin: [0.0; 3],
        yaw: 0.0,
        model_index: 0,
        respawn_timer: 0.0,
        despawn_timer: None,
        drop_to_floor: false,
        mins: [-10.0, -10.0, 0.0],
        maxs: [10.0, 10.0, 16.0],
    };
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    map.pickups = vec![
        mk(PickupKind::Health { amount: 25, overheal: false }),
        mk(PickupKind::Medipack),
        mk(PickupKind::Ammo { weapon_idx: 2, amount: 10 }),
    ];
    let arcade = WeaponRulesOverrides { tactical_mode: false, ..Default::default() };
    map.apply_mode_pickup_rules(&arcade);
    assert_eq!(map.pickups.len(), 2);
    assert!(map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Health { .. })));
    assert!(!map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Medipack)));

    map.pickups = vec![
        mk(PickupKind::Health { amount: 25, overheal: false }),
        mk(PickupKind::Medipack),
        mk(PickupKind::Ammo { weapon_idx: 2, amount: 10 }),
    ];
    let tactical = WeaponRulesOverrides {
        tactical_mode: true,
        tct_healthitem_in_tactical: false,
        ..Default::default()
    };
    map.apply_mode_pickup_rules(&tactical);
    assert_eq!(map.pickups.len(), 2);
    assert!(!map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Health { .. })));
    assert!(map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Medipack)));
}







#[test]
fn requiem_lift1_applies_entity_origin_offset() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    let lift1 = map.lifts.iter().find(|l| l.targetname.as_deref() == Some("lift1")).unwrap();
    assert!((lift1.bounds_min[0] - 223.0).abs() < 1.0 && (lift1.bounds_max[0] - 353.0).abs() < 1.0, "got x={:?}..{:?}", lift1.bounds_min[0], lift1.bounds_max[0]);
    assert!((lift1.bounds_min[1] - 335.0).abs() < 1.0 && (lift1.bounds_max[1] - 449.0).abs() < 1.0, "got y={:?}..{:?}", lift1.bounds_min[1], lift1.bounds_max[1]);
    assert!((lift1.bounds_min[2] - (-9.0)).abs() < 1.0 && (lift1.bounds_max[2] - 5.0).abs() < 1.0, "got z={:?}..{:?}", lift1.bounds_min[2], lift1.bounds_max[2]);
}

#[test]
fn requiem_morph_n04_fixture_loads_wave_deform() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    let morph_surfs: Vec<_> = map.surfaces.iter().filter(|s| {
        s.wave_deform.is_some_and(|w| {
            w.kind == crate::renderer::formats::resource::DeformKind::Wave
                && (w.div - 150.0).abs() < 1e-4
                && (w.amp - 1.2).abs() < 1e-4
                && (w.freq - 0.6).abs() < 1e-4
        }) && s.vertices.iter().any(|v| {
            let [x, y, z] = v.position;
            (1110.0..=1260.0).contains(&x)
                && (660.0..=815.0).contains(&y)
                && (500.0..=690.0).contains(&z)
        })
    }).collect();
    assert!(
        !morph_surfs.is_empty(),
        "expected Requiem MorphN04 ceiling fixture surfaces near (1184, 736, 592) to have WaveDeformSpec"
    );
}

#[test]
fn requiem_cremation_doors_start_open_and_conveyor_is_opaque() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();

    // Doors *18 and *19 (spawnflags=1, angle=270/90) start at their open position (pos2)
    // and close back toward the doorway around y=1152..1248.
    let start_open_doors: Vec<_> = map.lifts.iter().filter(|l| {
        (l.spawnflags & 1 != 0) && l.waypoints.is_empty() && l.trigger_min[0] >= 800.0 && l.trigger_max[0] <= 1000.0
    }).collect();
    assert_eq!(start_open_doors.len(), 2, "expected Requiem cremation doors *18 and *19");
    for door in start_open_doors {
        assert!(door.portal_open);
        let t = door.translation();
        let moved_y = t[1].abs();
        assert!(moved_y > 20.0, "expected START_OPEN door to start shifted open, got translation={t:?}");
        // Travel direction points back toward the original doorway (opposite initial shift).
        assert!(t[1] * door.direction[1] < 0.0, "expected START_OPEN direction to close toward doorway");
    }

    // Conveyor ScrollN01 near (1491, 1200, -512) must render in the opaque pass (writes depth)
    // so LavaRed01 below it at z=-544 cannot overwrite it.
    let conveyor_surfs: Vec<_> = map.surfaces.iter().filter(|s| {
        s.tc_mods.iter().any(|m| matches!(m, crate::renderer::formats::resource::TexCoordMod::Scroll(uv) if (uv[1] - 0.6).abs() < 1e-4))
            && s.vertices.iter().any(|v| (v.position[2] - (-512.0)).abs() < 1.0 && v.position[1] >= 1160.0)
    }).collect();
    assert!(!conveyor_surfs.is_empty(), "expected Requiem ScrollN01 conveyor surfaces");
    for surf in conveyor_surfs {
        assert_eq!(surf.blend, SurfaceBlend::Opaque, "ScrollN01 conveyor must be Opaque to write depth over LavaRed01");
    }
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let scroll_tokens = scripts.get("ScrollN01").expect("ScrollN01 effector");
    // The opaque conveyor replaces the lightmap color while retaining depth.
    assert_eq!(recognized_wall_uses_lightmap(scroll_tokens), Some(false));
}

