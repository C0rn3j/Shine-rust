//! Headless `ShineNative --physics-trace` runner for OG vs. Native player and elevator parity.
//!
//! Usage:
//!   ShineNative --physics-trace <scenarios.txt> <out_prefix> <Data_dir> <map> <dt>
//!
//! Writes `<out_prefix>.actor.csv` and `<out_prefix>.movers.csv` matching
//! `src/win32_bridge/physics_trace.rs` column-for-column.

use super::{
    calculate_fall_damage_from_speed, compute_fall_impact_speed, load_slv_map, Lift, LiftPhase,
    LoadedMap, RotatingBrush,
};
use std::{
    ffi::OsString,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

#[derive(Clone, Debug)]
struct Segment {
    duration: f64,
    fwd: i8,
    side: i8,
    up: i8,
    yaw: f32,
    pitch: f32,
    buttons: u16,
}

#[derive(Clone, Debug)]
struct Case {
    id: u32,
    pos: [f32; 3],
    vel: [f32; 3],
    _yaw: f32,
    _pitch: f32,
    grounded: bool,
    watch: Vec<String>,
    segments: Vec<Segment>,
}

fn seg_ticks(duration: f64, dt: f64) -> u32 {
    ((duration / dt).round().max(1.0)) as u32
}

fn parse_buttons(s: &str) -> Option<u16> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u16>().ok()
    }
}

fn parse_scenarios(text: &str) -> Result<Vec<Case>, String> {
    let mut cases = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    let mut current: Option<Case> = None;

    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        match toks[0] {
            "case" => {
                if let Some(c) = current.take() {
                    if c.segments.is_empty() {
                        return Err(format!("case {} has no seg lines", c.id));
                    }
                    cases.push(c);
                }
                if toks.len() < 12 || toks[2] != "start" {
                    return Err(format!("line {}: invalid case header: {line}", line_no + 1));
                }
                let id: u32 = toks[1]
                    .parse()
                    .map_err(|_| format!("line {}: invalid case id", line_no + 1))?;
                if id == 0 || !seen_ids.insert(id) {
                    return Err(format!("line {}: invalid or duplicate case id {id}", line_no + 1));
                }
                let p = |i: usize| -> Result<f32, String> {
                    toks[i]
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| format!("line {}: invalid float {:?}", line_no + 1, toks[i]))
                };
                let grounded = match toks[11] {
                    "0" => false,
                    "1" => true,
                    _ => return Err(format!("line {}: grounded must be 0 or 1", line_no + 1)),
                };
                let mut watch = Vec::new();
                if toks.len() > 12 {
                    if toks.len() != 14 || toks[12] != "watch" {
                        return Err(format!("line {}: expected optional 'watch <list>'", line_no + 1));
                    }
                    watch = toks[13]
                        .split(',')
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                current = Some(Case {
                    id,
                    pos: [p(3)?, p(4)?, p(5)?],
                    vel: [p(6)?, p(7)?, p(8)?],
                    _yaw: p(9)?,
                    _pitch: p(10)?,
                    grounded,
                    watch,
                    segments: Vec::new(),
                });
            }
            "seg" => {
                let c = current
                    .as_mut()
                    .ok_or_else(|| format!("line {}: seg before case", line_no + 1))?;
                if toks.len() != 8 {
                    return Err(format!("line {}: seg expects 7 args", line_no + 1));
                }
                let duration: f64 = toks[1]
                    .parse()
                    .ok()
                    .filter(|v: &f64| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| format!("line {}: invalid duration", line_no + 1))?;
                let axis = |i: usize| -> Result<i8, String> {
                    toks[i]
                        .parse::<i8>()
                        .ok()
                        .filter(|&v| v >= -127)
                        .ok_or_else(|| format!("line {}: invalid axis {:?}", line_no + 1, toks[i]))
                };
                let angle = |i: usize| -> Result<f32, String> {
                    toks[i]
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| format!("line {}: invalid angle {:?}", line_no + 1, toks[i]))
                };
                let buttons = parse_buttons(toks[7])
                    .ok_or_else(|| format!("line {}: invalid buttons {:?}", line_no + 1, toks[7]))?;
                c.segments.push(Segment {
                    duration,
                    fwd: axis(2)?,
                    side: axis(3)?,
                    up: axis(4)?,
                    yaw: angle(5)?,
                    pitch: angle(6)?,
                    buttons,
                });
            }
            other => return Err(format!("line {}: unknown directive {other:?}", line_no + 1)),
        }
    }
    if let Some(c) = current {
        if c.segments.is_empty() {
            return Err(format!("case {} has no seg lines", c.id));
        }
        cases.push(c);
    }
    if cases.is_empty() {
        return Err("empty physics scenario file".into());
    }
    Ok(cases)
}

fn phase_to_move_state(phase: LiftPhase) -> i32 {
    match phase {
        LiftPhase::Waiting(_) => 0,
        LiftPhase::Bottom => 1,
        LiftPhase::Up => 2,
        LiftPhase::Down => 3,
    }
}

fn lift_velocity(lift: &Lift) -> [f32; 3] {
    if !lift.waypoints.is_empty() {
        if lift.waypoint_wait > 0.0 {
            lift.correction
                .map_or([0.0; 3], |(_, s)| lift.direction.map(|d| d * s))
        } else {
            lift.direction.map(|d| d * lift.speed)
        }
    } else if let Some((_, corr)) = lift.door_correction {
        lift.direction.map(|d| d * corr)
    } else {
        match lift.phase {
            LiftPhase::Up => lift.direction.map(|d| d * lift.speed),
            LiftPhase::Down => lift.direction.map(|d| d * -lift.speed),
            _ => [0.0; 3],
        }
    }
}

fn should_watch(watch: &[String], watch_all: bool, model: &str, targetname: &str) -> bool {
    if watch_all {
        return true;
    }
    let m = model.to_ascii_lowercase();
    let t = targetname.to_ascii_lowercase();
    watch
        .iter()
        .any(|w| *w == m || (!t.is_empty() && *w == t))
}

fn write_mover_rows(
    out: &mut BufWriter<File>,
    map: &LoadedMap,
    case_id: u32,
    tick: u32,
    server_time: f32,
    watch: &[String],
) -> std::io::Result<()> {
    if watch.is_empty() {
        return Ok(());
    }
    let watch_all = watch.iter().any(|w| w == "all");
    for lift in &map.lifts {
        let model = format!("*{}", lift.submodel);
        let targetname = lift.targetname.as_deref().unwrap_or("");
        if !should_watch(watch, watch_all, &model, targetname) {
            continue;
        }
        let cls = if !lift.waypoints.is_empty() {
            "func_train"
        } else {
            "func_door"
        };
        let [ox, oy, oz] = lift.translation();
        let [vx, vy, vz] = lift_velocity(lift);
        let move_state = if !lift.waypoints.is_empty() {
            0
        } else {
            phase_to_move_state(lift.phase)
        };
        writeln!(
            out,
            "{case_id},{tick},{server_time},{model},{cls},{targetname},{ox},{oy},{oz},{vx},{vy},{vz},{move_state}"
        )?;
    }
    for rot in &map.rotators {
        let model = format!("*{}", rot.submodel);
        let targetname = rot.targetname.as_deref().unwrap_or("");
        if !should_watch(watch, watch_all, &model, targetname) {
            continue;
        }
        let is_door = rot.door_target_angle.is_some();
        let cls = if is_door {
            "func_door_rotating"
        } else {
            "func_rotating"
        };
        let [ox, oy, oz] = rot.origin;
        let move_state = if is_door {
            phase_to_move_state(rot.door_phase)
        } else {
            0
        };
        writeln!(
            out,
            "{case_id},{tick},{server_time},{model},{cls},{targetname},{ox},{oy},{oz},0,0,0,{move_state}"
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_actor_row(
    out: &mut BufWriter<File>,
    map: &LoadedMap,
    case_id: u32,
    tick: u32,
    server_time: f32,
    dt: f32,
    feet: [f32; 3],
    vel: [f32; 3],
    on_ground: bool,
    knockback_time: f32,
    landing_time: f32,
    health: f32,
) -> std::io::Result<()> {
    let ground_ent = if on_ground { 0 } else { 0x3ff };
    let water_level = map.player_water_level(feet);
    let pm_flags = u32::from(landing_time > 0.0);
    let pm_time = knockback_time.max(landing_time);
    writeln!(
        out,
        "{case_id},{tick},{server_time},{dt},{},{},{},{},{},{},{},{ground_ent},{water_level},{pm_flags},{pm_time},{health}",
        feet[0], feet[1], feet[2], vel[0], vel[1], vel[2], u8::from(on_ground)
    )
}

pub fn trace_physics(args: &[OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let [scenarios_path, out_prefix, data_dir, map_name, dt_arg] = args else {
        return Err(
            "Usage: ShineNative --physics-trace <scenarios.txt> <out_prefix> <Data_dir> <map> <dt>"
                .into(),
        );
    };
    let dt_f64: f64 = dt_arg.to_string_lossy().parse()?;
    if !dt_f64.is_finite() || dt_f64 <= 0.0 || dt_f64 > 1.0 {
        return Err("expected finite dt in (0, 1.0]".into());
    }
    let dt = dt_f64 as f32;

    let text = std::fs::read_to_string(scenarios_path)?;
    let cases = parse_scenarios(&text)?;

    let data = Path::new(data_dir);
    let mut map = load_slv_map(
        &map_name.to_string_lossy(),
        &data.join("Maps"),
        Some(data),
        |_| None,
    )?;

    let prefix_str = out_prefix.to_string_lossy();
    let mut actor_out = BufWriter::new(File::create(format!("{prefix_str}.actor.csv"))?);
    let mut movers_out = BufWriter::new(File::create(format!("{prefix_str}.movers.csv"))?);

    let initial_lifts = map.lifts.clone();
    let initial_rotators: Vec<RotatingBrush> = map.rotators.clone();
    let base_player_speed = map.movement.player_speed;

    for case in &cases {
        map.lifts.clone_from(&initial_lifts);
        map.rotators.clone_from(&initial_rotators);
        // Match OG g_flServer_game_time accumulation from 0.0f32 until >= 1.2f32.
        let mut sim_time = 0.0f32;
        while sim_time < 1.2f32 {
            sim_time += dt;
        }
        map.set_sim_time(sim_time);
        for lift in &mut map.lifts {
            lift.door_time = sim_time;
        }

        let mut feet = case.pos;
        let mut vel = case.vel;
        let mut on_ground = case.grounded;
        let mut knockback_time = 0.0f32;
        let mut landing_time = 0.0f32;
        let mut health = 500.0f32;
        let mut ducked = false;
        let mut jump_held = false;
        let mut teleport_cd = 0.0f32;
        let mut jumppad_cd = 0.0f32;
        let mut hurt_cd = 0.0f32;
        let mut tick = 0u32;

        write_actor_row(
            &mut actor_out,
            &map,
            case.id,
            tick,
            sim_time,
            0.0,
            feet,
            vel,
            on_ground,
            knockback_time,
            landing_time,
            health,
        )?;
        write_mover_rows(&mut movers_out, &map, case.id, tick, sim_time, &case.watch)?;

        for seg in &case.segments {
            let n_ticks = seg_ticks(seg.duration, dt_f64);
            for _ in 0..n_ticks {
                let prev_sim_time = sim_time;
                sim_time += dt;
                // ExecutePlayerMoveStep (0x101225d0:76): flDt = cmd.command_time - ps.flCommand_time in f32.
                let pm_dt = (sim_time - prev_sim_time).clamp(0.001, 0.2);
                map.set_sim_time(sim_time);

                let sounds = map.step_lifts_og_motion(&mut feet, &mut vel, dt);
                map.step_rotators_og_motion(&mut feet, dt);
                if sounds.crush_damage > 0 {
                    health = (health - sounds.crush_damage as f32).max(0.0);
                }

                let was_on_ground = on_ground;
                let prev_z = feet[2];
                let prev_vel = vel;
                let prev_water = map.player_water_level(feet);

                let fwd = seg.fwd as f32;
                let side = seg.side as f32;
                let clear_jump_held = seg.up < 10;
                if clear_jump_held {
                    jump_held = false;
                }
                // PlayerTryGroundJump (0x101204d0:21-22): when grounded with PMF_JUMP_HELD set,
                // zero cmd.up_move before PlayerCalculateCommandScale runs.
                let jump_btn = seg.up >= 10 || (seg.buttons & 0x0002 != 0);
                let effective_up = if on_ground && jump_btn && jump_held {
                    0.0
                } else {
                    seg.up as f32
                };
                let len = fwd.hypot(side);
                let q_yaw = ((seg.yaw * 65536.0 / 360.0).round() as i32 as i16 as f32)
                    * (360.0 / 65536.0);
                let q_pitch = ((seg.pitch * 65536.0 / 360.0).round() as i32 as i16 as f32)
                    * (360.0 / 65536.0);
                let wish = if len > 0.0 {
                    let (s, c) = q_yaw.to_radians().sin_cos();
                    [(fwd * c + side * s) / len, (fwd * s - side * c) / len]
                } else {
                    [0.0, 0.0]
                };
                // Exact OG PlayerCalculateCommandScale (0x1011fe50).
                let max_axis = fwd.abs().max(side.abs()).max(effective_up.abs());
                let total_3d = (fwd * fwd + side * side + effective_up * effective_up).sqrt();
                let wish_speed = if max_axis > 0.0 && total_3d > 0.0 {
                    let scale = (max_axis * base_player_speed) / (total_3d * 127.0);
                    len * scale
                } else {
                    0.0
                };
                let crouch = seg.up < 0;
                map.step_player_with_actors_full(
                    &mut feet,
                    &mut vel,
                    &mut on_ground,
                    wish,
                    jump_btn,
                    false,
                    q_pitch,
                    pm_dt,
                    &[],
                    &mut knockback_time,
                    &mut landing_time,
                    Some(wish_speed),
                    crouch,
                    Some(&mut ducked),
                    Some(&mut jump_held),
                    clear_jump_held,
                );

                if !was_on_ground && on_ground {
                    let (ground_normal, ground_flags, _) = map.ground_surface_info(feet);
                    if let Some(fall_speed) = compute_fall_impact_speed(
                        prev_z,
                        feet[2],
                        prev_vel,
                        map.gravity,
                        false,
                        prev_water,
                        ground_normal,
                        ground_flags,
                    ) {
                        let dmg = calculate_fall_damage_from_speed(fall_speed, false);
                        if dmg > 1.0 {
                            health = (health - dmg).max(0.0);
                        }
                    }
                }

                teleport_cd = (teleport_cd - dt).max(0.0);
                jumppad_cd = (jumppad_cd - dt).max(0.0);
                hurt_cd = (hurt_cd - dt).max(0.0);
                if teleport_cd <= 0.0 {
                    if let Some(tp) = map.check_teleport(feet) {
                        feet = tp.dest_origin;
                        on_ground = false;
                        vel = if let Some(max_speed) = tp.max_speed.filter(|&s| s > 0.0) {
                            let speed = vel.iter().map(|v| v * v).sum::<f32>().sqrt().min(max_speed);
                            let yaw = tp.dest_yaw.to_radians();
                            [yaw.cos() * speed, yaw.sin() * speed, 0.0]
                        } else {
                            [0.0; 3]
                        };
                        teleport_cd = 0.25;
                    }
                }
                if let Some(jp) = map.check_jumppad(feet) {
                    if jp.continuous_push {
                        let blend = (dt * 6.0).min(1.0);
                        for i in 0..3 {
                            vel[i] += (jp.velocity[i] - vel[i]) * blend;
                        }
                        on_ground = false;
                    } else if jumppad_cd <= 0.0 {
                        vel = jp.velocity;
                        on_ground = false;
                        jumppad_cd = 0.15;
                    }
                }
                if hurt_cd <= 0.0 {
                    if let Some((dmg, interval)) = map.check_hurt(feet) {
                        if dmg < 0 {
                            health = (health - dmg as f32).min(500.0);
                        } else {
                            health = (health - dmg as f32).max(0.0);
                        }
                        hurt_cd = interval;
                    }
                }

                map.step_lifts_og_triggers(feet);
                map.step_rotators_og_triggers(feet);
                tick += 1;
                write_actor_row(
                    &mut actor_out,
                    &map,
                    case.id,
                    tick,
                    sim_time,
                    dt,
                    feet,
                    vel,
                    on_ground,
                    knockback_time,
                    landing_time,
                    health,
                )?;
                write_mover_rows(&mut movers_out, &map, case.id, tick, sim_time, &case.watch)?;
            }
        }
    }

    actor_out.flush()?;
    movers_out.flush()?;
    Ok(())
}
