//! EffectLab dynamic scenarios for snapshots and playable gallery previews.
//!
//! Snapshots opt in via `--lab-scenario <kind>:<cx>`. When
//! `--lab-trace <path>` is also supplied, replays OG's recorded `lab-state.txt`
//! timings, projectile trajectories, and bot poses frame-by-frame.

use std::collections::HashMap;
use std::path::Path;

use crate::engine::bot_logic::BotRosterEntry;
use crate::engine::custom_maps::DataLayers;
use crate::frontend::map_view::{
    ImpactEffect, LabActor, LoadedMap, Projectile, ReplaySmokeSprite, SurfaceMarkKind,
    WorldEffectKind,
};

const LIVE_BAYS: &str = include_str!("../../../effectlab/live-bays.txt");

const LAB_ACTOR_MODELS: &[&str] = &[
    "Baster", "LR300", "Fatman", "Ron", "Cat", "Paul", "Soldier", "KC_301F", "RD_600M", "Rock_Ray",
];

fn lab_actor_slot(kind: &str) -> Option<usize> {
    if kind.starts_with("baster_") {
        return Some(0);
    }
    let stem = kind.strip_suffix("_idle")?;
    LAB_ACTOR_MODELS.iter().position(|m| m.eq_ignore_ascii_case(stem))
}

pub(super) struct Gallery {
    bays: Vec<(&'static str, f32, f32)>,
    current: Option<(usize, f32, LabScenarioDriver)>,
    actors: Vec<Option<LabActor>>,
    attached: Option<usize>,
}

impl Gallery {
    pub(super) fn load(map: &mut LoadedMap, layers: &DataLayers,
        mut upload: impl FnMut(&[u8]) -> Option<u32>) -> Self {
        let actors = LAB_ACTOR_MODELS.iter().map(|name| {
            let spec = if matches!(*name, "Baster" | "LR300" | "Ron") {
                format!("{name} t=1 s=0 n=LabBot")
            } else {
                format!("Baster t=1 s=0 m={} n=LabBot", name.to_ascii_lowercase())
            };
            let entry = BotRosterEntry::parse(spec.as_bytes())?;
            map.load_lab_actor(layers, &entry, &mut upload)
        }).collect();
        let bays = LIVE_BAYS.lines().map(|spec| {
            let mut parts = spec.split(':');
            let _kind = parts.next().unwrap();
            let x: f32 = parts.next().unwrap().parse().unwrap();
            let ry: f32 = parts.next().map_or(0.0, |s| s.parse().unwrap());
            (spec, x, ry)
        }).collect();
        Self { bays, current: None, actors, attached: None }
    }

    pub(super) fn begin_draw(&mut self, map: &mut LoadedMap, eye: [f32; 3], now: f32, smoke_trails: bool)
        -> (Vec<Projectile>, Vec<ImpactEffect>) {
        let Some(i) = self.bays.iter().position(|&(_, x, ry)| in_bay(eye, x, ry)) else {
            self.current = None;
            return Default::default();
        };
        let (spec, _, _) = self.bays[i];
        let period = if spec.contains("_fly:") { 0.6 }
            else if spec.starts_with("pulser_ribbon:") { 0.4 }
            else if spec.starts_with("blood_flow:") || spec.starts_with("blood_mark:") { 8.0 }
            else { 2.0 };
        if self.current.as_ref().is_none_or(|(prev, start, _)| *prev != i || now - start >= period) {
            let mut driver = LabScenarioDriver::new(spec, None).unwrap();
            driver.preview_start = Some(now + 0.3);
            self.current = Some((i, now, driver));
        }
        let (_, _, driver) = self.current.as_mut().unwrap();
        if let Some(slot) = lab_actor_slot(&driver.kind) {
            if let Some(actor) = self.actors[slot].take() {
                map.attach_lab_actor(actor);
                self.attached = Some(slot);
            }
            driver.bot_loaded = self.attached.is_some();
        }
        // World particles and decals share the live renderer's clock.
        driver.step(map, 0, now, false, smoke_trails)
    }

    pub(super) fn end_draw(&mut self, map: &mut LoadedMap) {
        if let Some(slot) = self.attached.take() {
            self.actors[slot] = Some(map.detach_lab_actor());
        }
    }
}

fn in_bay([x, y, z]: [f32; 3], center: f32, ry: f32) -> bool {
    (x - center).abs() <= 88.0 && (ry - 32.0..=ry + 256.0).contains(&y) && (0.0..=208.0).contains(&z)
}

#[test]
fn gallery_leaves_static_sonic_bay_alone() {
    assert!(in_bay([29216.0, 40.0, 64.0], 29216.0, 0.0));
    assert!(!in_bay([29392.0, 40.0, 64.0], 29216.0, 0.0));
    assert!(!in_bay([29216.0, 400.0, 64.0], 29216.0, 0.0));
    assert!(in_bay([1232.0, 2600.0, 64.0], 1232.0, 2560.0));
    assert!(!in_bay([1232.0, 40.0, 64.0], 1232.0, 2560.0));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires staged game, SDL display and SHINE_LAB_PACK pointing to unpacked EffectLab"]
fn staged_gallery() {
    let root = std::env::var_os("SHINE_LAB_PACK").unwrap();
    let mut engine = super::tests::staged_engine();
    let mut window = super::Sdl3Window::open("Gallery", 800, 600, false, 24, 8).unwrap();
    window.sub_menu.custom_maps = crate::engine::custom_maps::discover_custom_maps(&[root.into()]);
    window.game_options.smoke_trails = true;
    window.load_custom_map(0, &mut engine);
    window.start_time = std::time::Instant::now() - std::time::Duration::from_secs(10);
    let gallery = window.gallery.as_mut().unwrap();
    let map = window.active_map.as_mut().unwrap();
    // Two original Gameplay pickups and all 33 labeled pickup entities.
    assert_eq!(map.pickups.len(), 35);
    let positions: Vec<_> = map.pickups.iter().filter(|p| p.origin[0] < -15048.0)
        .map(|p| [p.origin[0], p.origin[1], 1.0]).collect();
    assert_eq!(positions.len(), 33);
    for feet in positions {
        assert_eq!(map.step_pickups(feet, 25, 0, 0.05).len(), 1, "{feet:?}");
    }
    assert!(gallery.actors.iter().all(Option::is_some));
    let count = map.bots.len();
    for (spec, x, ry) in gallery.bays.clone() {
        let eye = [x, ry + 56.0, 72.0];
        let before = map.curved_effect_count();
        let (p, impacts) = gallery.begin_draw(map, eye, 10.0, true);
        if spec.contains("_fly:") { assert_eq!(p.len(), 1, "{spec}"); }
        if spec.starts_with("blood_explode:") { assert_eq!(impacts.len(), 1); }
        if spec.starts_with("baster_") || spec.starts_with("lr300_") {
            assert_eq!(map.bots.len(), count + 1);
        }
        gallery.end_draw(map);
        gallery.begin_draw(map, eye, 10.5, true);
        gallery.end_draw(map);
        if spec.starts_with("pulser_ribbon:") { assert_eq!(map.curved_effect_count(), before + 2); }
        assert_eq!(map.bots.len(), count);
    }
    for x in [29216.0, 29392.0, 29568.0, 30448.0] {
        window.game_session.as_mut().unwrap().local_player_mut().feet_pos = [x, 56.0, 1.0];
        window.cam_yaw = 0.0;
        window.clear_and_swap();
        assert_eq!(window.active_map.as_ref().unwrap().bots.len(), count);
        assert_eq!(window.gallery.as_ref().unwrap().current.is_none(), x == 29392.0);
    }
}

#[derive(Clone, Debug)]
struct ProjSample {
    time: f32,
    alive: bool,
    pos: [f32; 3],
    vel: [f32; 3],
}

#[derive(Clone, Debug)]
struct BotSample {
    time: f32,
    pos: [f32; 3],
    vel: [f32; 3],
    yaw: f32,
    weapon: usize,
    on_ground: bool,
    crouching: bool,
    fired: bool,
    health: i32,
    death_variant: usize,
}

struct BotClientSample {
    pos: [f32; 3],
    yaw: f32,
    weapon: usize,
    anim: usize,
    flags: usize,
}

#[derive(Default)]
struct ParsedTrace {
    blood_spawn: Option<(usize, f32, [f32; 3])>,
    blood_angle_deg: Option<f32>,
    blood_mark: Option<(usize, f32, [f32; 3], [f32; 3], f32)>,
    blood_flow: Option<(usize, f32, [f32; 3])>,
    pool_roll: Option<u32>,
    explode: Option<(usize, f32, [f32; 3])>,
    explode_rng: Option<usize>,
    explosion_sprays: HashMap<usize, (usize, Vec<u32>)>,
    sonic_cloud: HashMap<usize, u32>,
    pulsers: Vec<(usize, f32, [f32; 3], [f32; 3], Option<(usize, usize)>)>,
    proj: HashMap<usize, ProjSample>,
    bot: HashMap<usize, BotSample>,
    bot_client: HashMap<usize, BotClientSample>,
    brass: HashMap<usize, Vec<[f32; 12]>>,
    dlights: HashMap<usize, Vec<([f32; 3], f32, [f32; 3])>>,
    smoke: HashMap<usize, Vec<ReplaySmokeSprite>>,
    spawn_spray: HashMap<usize, ([f32; 3], u32)>,
    bot_actions: HashMap<usize, [u8; 0x114]>,
}

// Projectiles02 server velocities and original GL modelviews agree on the
// next f32 above 800. Six ticks after launch, the trace reports 359.9998.
const GRENADE_GRAVITY: f32 = 800.00006;

fn grenade_flight(origin: [f32; 3], mut velocity: [f32; 3], elapsed: f32) -> ([f32; 3], [f32; 3]) {
    // 1000d97f retains the linear term in the x87 register until gravity
    // is subtracted. The server trace's increasing Z velocity has opposite sign.
    let t = f64::from(elapsed);
    let mut position = std::array::from_fn(|i| f64::from(origin[i]) + f64::from(velocity[i]) * t);
    let gravity_delta = f64::from(GRENADE_GRAVITY) * t;
    position[2] -= 0.5 * gravity_delta * t;
    velocity[2] = (f64::from(velocity[2]) - gravity_delta) as f32;
    (position.map(|x| x as f32), velocity)
}

#[test]
fn projectile_grenade_height_at_client_and_server_times() {
    let spawn = projectile_spawn_tick(1.7409668);
    let flight = |time| grenade_flight([-1816., 2740., 112.], [180., 0., 120.], time - spawn);
    let (position, velocity) = flight(2.03833);
    assert_eq!(position, [-1764.1005, 2740., 113.34583]);
    assert_eq!(velocity[2], -110.66465);
    assert_eq!(flight(projectile_spawn_tick(2.139)).0[2], 96.00007);
}

// The DM clock starts at 1.0 and adds a float per tick. Bound the work
// for external traces outside the short EffectLab capture window.
fn projectile_spawn_tick(client_time: f32) -> f32 {
    let ticks = ((client_time - 1.) / 0.05).round();
    if (0.0..=4096.0).contains(&ticks) {
        (0..ticks as usize).fold(1.0f32, |t, _| t + 0.05)
    } else {
        (client_time / 0.05).round() * 0.05
    }
}

#[test]
fn projectile_clock_accumulates_server_ticks() {
    assert_eq!(projectile_spawn_tick(1.740097), 1.7499993);
    assert_eq!(projectile_spawn_tick(2.03833), 2.049999);
}

fn parse_trace(path: &Path) -> Result<ParsedTrace, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read --lab-trace {}: {e}", path.display()))?;
    parse_trace_text(&text)
}

fn parse_trace_text(text: &str) -> Result<ParsedTrace, String> {
    let mut trace = ParsedTrace::default();
    for line in text.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        let Some(&tag) = p.first() else { continue; };
        let pf = |i: usize| p.get(i).and_then(|s| s.parse::<f32>().ok());
        let pu = |i: usize| p.get(i).and_then(|s| s.parse::<usize>().ok());
        match tag {
            "explosion_spray" => {
                let (Some(frame), Some(start), Some(draws)) = (pu(1), pu(2).filter(|&n| n <= 1_000_000), pu(3).filter(|&n| n <= 1_000_000))
                    else { return Err(format!("invalid explosion spray: {line}")); };
                let (tick, sprays) = trace.explosion_sprays.entry(frame).or_insert((start, Vec::new()));
                if p.len() != 4 || *tick != start || draws < start || sprays.len() >= 3 {
                    return Err(format!("invalid explosion spray group: {line}"));
                }
                sprays.push(draws as u32);
            }
            "spawn_spray" => {
                let (Some(frame), Some(x), Some(y), Some(z), Some(draws)) =
                    (pu(1), pf(2), pf(3), pf(4), pu(5).filter(|&n| n <= 10_000_000))
                else { return Err(format!("invalid spawn_spray record: {line}")); };
                if ![x, y, z].iter().all(|v| v.is_finite()) || p.len() != 6 {
                    return Err(format!("invalid spawn_spray pose: {line}"));
                }
                trace.spawn_spray.insert(frame, ([x, y, z], draws as u32));
            }
            "smoke" => {
                let invalid = || format!("invalid smoke record: {line}");
                let frame = pu(1).filter(|_| p.len() == 13).ok_or_else(invalid)?;
                let kind = pu(2).filter(|&k| k <= 1).ok_or_else(invalid)?;
                let variant = pu(3).filter(|&v| v < 8).ok_or_else(invalid)?;
                let x = pf(4).filter(|v| v.is_finite()).ok_or_else(invalid)?;
                let y = pf(5).filter(|v| v.is_finite()).ok_or_else(invalid)?;
                let z = pf(6).filter(|v| v.is_finite()).ok_or_else(invalid)?;
                let radius = pf(7).filter(|v| v.is_finite()).ok_or_else(invalid)?;
                let angle_deg = pf(8).filter(|v| v.is_finite()).ok_or_else(invalid)?;
                let mut rgba = [0u8; 4];
                for (i, c) in rgba.iter_mut().enumerate() {
                    *c = p.get(9 + i).and_then(|s| s.parse::<u8>().ok()).ok_or_else(invalid)?;
                }
                trace.smoke.entry(frame).or_default().push(ReplaySmokeSprite {
                    is_debris: kind == 1,
                    variant,
                    pos: [x, y, z],
                    radius,
                    angle_deg,
                    rgba,
                });
            }
            "brass" => {
                let invalid = || format!("invalid brass record: {line}");
                let frame = pu(1).filter(|_| p.len() == 14).ok_or_else(invalid)?;
                let mut pose = [0.; 12];
                for (i, v) in pose.iter_mut().enumerate() {
                    *v = pf(i + 2).filter(|v| v.is_finite()).ok_or_else(invalid)?;
                }
                trace.brass.entry(frame).or_default().push(pose);
            }
            "blood_explode" | "oil_explode" | "blood_trail" => {
                if let (Some(frame), Some(t), Some(x), Some(y), Some(z)) = (pu(1), pf(2), pf(3), pf(4), pf(5)) {
                    trace.blood_spawn = Some((frame, t, [x, y, z]));
                    trace.blood_angle_deg = pf(6).filter(|v| v.is_finite());
                }
            }
            "blood_mark" => {
                if let (Some(frame), Some(t), Some(x), Some(y), Some(z), Some(nx), Some(ny), Some(nz), Some(r)) =
                    (pu(1), pf(2), pf(3), pf(4), pf(5), pf(6), pf(7), pf(8), pf(9))
                {
                    trace.blood_mark = Some((frame, t, [x, y, z], [nx, ny, nz], r));
                }
            }
            "blood_flow" => {
                if let (Some(frame), Some(t), Some(x), Some(y), Some(z)) = (pu(1), pf(2), pf(3), pf(4), pf(5)) {
                    trace.blood_flow = Some((frame, t, [x, y, z]));
                    trace.pool_roll = pu(6).filter(|&n| n <= 0x7fff).map(|n| n as u32);
                }
            }
            "sonic_cloud" => {
                let (Some(frame), Some(draws)) = (pu(1), pu(2).filter(|&n| n <= 1_000_000 && p.len() == 3))
                    else { return Err(format!("invalid sonic cloud: {line}")); };
                trace.sonic_cloud.insert(frame, draws as u32);
            }
            "explode_rng" => {
                trace.explode_rng = Some(pu(1).filter(|&n| n <= 1_000_000 && p.len() == 2)
                    .ok_or_else(|| format!("invalid explosion RNG: {line}"))?);
            }
            "explode" => {
                if let (Some(frame), Some(t), Some(x), Some(y), Some(z)) = (pu(1), pf(2), pf(3), pf(4), pf(5)) {
                    trace.explode = Some((frame, t, [x, y, z]));
                }
            }
            "pulser" => {
                if let (Some(frame), Some(t), Some(sx), Some(sy), Some(sz), Some(ex), Some(ey), Some(ez)) =
                    (pu(1), pf(2), pf(3), pf(4), pf(5), pf(6), pf(7), pf(8))
                {
                    if ![t, sx, sy, sz, ex, ey, ez].iter().all(|v| v.is_finite()) {
                        return Err(format!("invalid pulser coordinates: {line}"));
                    }
                    let rolls = match (p.len(), pu(9), pu(10)) {
                        (9, _, _) => None,
                        (11, Some(n), Some(count @ 8..=10)) if n <= 1_000_000 => Some((n, count)),
                        _ => return Err(format!("invalid pulser RNG: {line}")),
                    };
                    trace.pulsers.push((frame, t, [sx, sy, sz], [ex, ey, ez], rolls));
                } else {
                    return Err(format!("invalid pulser record: {line}"));
                }
            }
            "dlight" => {
                if let (Some(frame), Some(x), Some(y), Some(z), Some(rad), Some(r), Some(g), Some(b)) =
                    (pu(1), pf(2), pf(3), pf(4), pf(5), pf(6), pf(7), pf(8))
                {
                    if p.len() == 9 && [x, y, z, rad, r, g, b].iter().all(|v| v.is_finite()) && rad > 0.0 {
                        trace.dlights.entry(frame).or_default().push(([x, y, z], rad, [r, g, b]));
                    }
                }
            }
            "proj" => {
                if let (Some(frame), Some(t), Some(alive), Some(x), Some(y), Some(z), Some(vx), Some(vy), Some(vz)) =
                    (pu(1), pf(2), pu(3), pf(4), pf(5), pf(6), pf(7), pf(8), pf(9))
                {
                    trace.proj.insert(frame, ProjSample {
                        time: t,
                        alive: alive != 0,
                        pos: [x, y, z],
                        vel: [vx, vy, vz],
                    });
                }
            }
            "bot_action" => {
                let (Some(frame), Some(slot @ 0..=3)) = (pu(1), pu(2))
                else { return Err(format!("invalid bot_action record: {line}")); };
                let state = trace.bot_actions.entry(frame).or_insert([0; 0x114]);
                for (field, index) in (0..13).chain([15]).enumerate() {
                    let value = p.get(field + 3).and_then(|v| v.parse::<u32>().ok())
                        .ok_or_else(|| format!("invalid bot_action field: {line}"))?;
                    let offset = 0x14 + slot * 64 + index * 4;
                    state[offset..offset+4].copy_from_slice(&value.to_le_bytes());
                }
            }
            "bot_client" => {
                let (Some(frame), Some(x), Some(y), Some(z), Some(yaw), Some(weapon), Some(anim), Some(flags)) =
                    (pu(1), pf(2), pf(3), pf(4), pf(5), pu(6), pu(7), pu(8))
                else { return Err(format!("invalid bot_client record: {line}")); };
                trace.bot_client.insert(frame, BotClientSample { pos: [x,y,z], yaw, weapon, anim, flags });
            }
            "bot" => {
                if let (
                    Some(frame), Some(t),
                    Some(x), Some(y), Some(z),
                    Some(vx), Some(vy), Some(vz),
                    Some(yaw), Some(weapon),
                    Some(on_ground), Some(crouching), Some(fired),
                    Some(health), Some(death_variant),
                ) = (
                    pu(1), pf(2),
                    pf(3), pf(4), pf(5),
                    pf(6), pf(7), pf(8),
                    pf(9), pf(10),
                    pu(11), pu(12), pu(13),
                    pf(14), pu(15),
                ) {
                    trace.bot.insert(frame, BotSample {
                        time: t,
                        pos: [x, y, z],
                        vel: [vx, vy, vz],
                        yaw,
                        weapon: weapon as usize,
                        on_ground: on_ground != 0,
                        crouching: crouching != 0,
                        fired: fired != 0,
                        health: health.round() as i32,
                        death_variant,
                    });
                }
            }
            _ => {}
        }
    }
    Ok(trace)
}

#[test]
fn explosion_spray_groups_use_the_client_tick() {
    let rows = "explosion_spray 19 25644 27244\nexplosion_spray 19 25644 27385\nexplosion_spray 19 25644 27826";
    let trace = parse_trace_text(rows).unwrap();
    assert_eq!(trace.explosion_sprays[&19], (25644, vec![27244, 27385, 27826]));
    for bad in ["19 25644 27827", "20 100 99", "20 1 1000001", "20 1 2 3"] {
        assert!(parse_trace_text(&format!("{rows}\nexplosion_spray {bad}")).is_err());
    }
}

#[test]
fn explosion_rng_is_optional_and_bounded() {
    let event = "explode 18 1.94 10 20 30";
    assert_eq!(parse_trace_text(event).unwrap().explode_rng, None);
    assert_eq!(parse_trace_text(&format!("{event}\nexplode_rng 25644")).unwrap().explode_rng, Some(25644));
    for bad in ["explode_rng", "explode_rng -1", "explode_rng 1000001", "explode_rng 1 2"] {
        assert!(parse_trace_text(bad).is_err());
    }
}

#[test]
fn pulser_records_accept_legacy_and_bounded_rng_counts() {
    let line = "pulser 18 1.94 10 20 30 40 50 60";
    assert_eq!(parse_trace_text(line).unwrap().pulsers[0].4, None);
    for count in [8, 10] {
        let trace = parse_trace_text(&format!("{line} 25644 {count}")).unwrap();
        assert_eq!(trace.pulsers[0].4, Some((25644, count)));
    }
    for suffix in [" 1", " 12 7", " 12 11", " 1000001 8"] {
        assert!(parse_trace_text(&format!("{line}{suffix}")).is_err());
    }
    assert!(parse_trace_text(&line.replace("1.94", "NaN")).is_err());
}

#[test]
fn smoke_records_parse_and_validate() {
    let line = "smoke 20 0 3 10 20 30 64.5 -12.25 255 255 255 180";
    let debris = "smoke 20 1 7 1 2 3 34 0 255 255 255 102";
    let trace = parse_trace_text(&format!("{line}\n{debris}")).unwrap();
    assert_eq!(trace.smoke[&20].len(), 2);
    assert!(!trace.smoke[&20][0].is_debris);
    assert_eq!(trace.smoke[&20][0].variant, 3);
    assert_eq!(trace.smoke[&20][0].pos, [10., 20., 30.]);
    assert_eq!(trace.smoke[&20][0].radius, 64.5);
    assert_eq!(trace.smoke[&20][0].angle_deg, -12.25);
    assert_eq!(trace.smoke[&20][0].rgba, [255, 255, 255, 180]);
    assert!(trace.smoke[&20][1].is_debris);
    assert_eq!(trace.smoke[&20][1].variant, 7);
    for bad in [
        "smoke 20 0 3 10 20 30",
        "smoke 20 2 3 10 20 30 64 0 255 255 255 180",
        "smoke 20 0 8 10 20 30 64 0 255 255 255 180",
        "smoke 20 0 3 NaN 20 30 64 0 255 255 255 180",
        "smoke 20 0 3 10 20 30 64 0 255 255 255 256",
    ] {
        assert!(parse_trace_text(bad).is_err(), "expected error for {bad}");
    }
}

#[test]
fn brass_records_keep_multiple_client_poses_per_frame() {
    let pose = "brass 23 10 20 30 1 0 0 0 1 0 0 0 1";
    let trace = parse_trace_text(&format!("{pose}\n{pose}")).unwrap();
    assert_eq!(trace.brass[&23].len(), 2);
    assert_eq!(trace.brass[&23][0][2], 30.);
    assert!(!trace.brass.contains_key(&20));
    assert!(parse_trace_text("brass 23 10").is_err());
    assert!(parse_trace_text(&pose.replace("10", "NaN")).is_err());
}

#[test]
fn bot_client_events_are_independent_of_server_commands() {
    let server = "bot 20 2.0 0 180 0 0 0 0 0 1 1 0 1 100 0";
    assert!(parse_trace_text(server).unwrap().bot_client.is_empty());
    let trace = parse_trace_text(&format!(
        "bot_client 20 2.5 180 0 0 1 16 36864\n{server}\nbot_client 23 3 180 0 0 1 16 53248"
    )).unwrap();
    assert!(trace.bot[&20].fired);
    assert_eq!(trace.bot_client[&20].pos[0], 2.5);
    assert_eq!(trace.bot_client[&20].flags & 0x4000, 0);
    assert_ne!(trace.bot_client[&23].flags & 0x4000, 0);
    assert!(parse_trace_text("bot_client 20 2.5").is_err());
    let trace = parse_trace_text("bot_action 20 1 17 4 5 8 0 5 4294967295 4294967295 0 0 0 1065353216 1056964608 1").unwrap();
    let slots = crate::renderer::formats::sma::parse_pose_slots(&trace.bot_actions[&20], 17).unwrap();
    assert_eq!(slots.len(), 1);
    assert_eq!((slots[0].action_index, slots[0].frame, slots[0].next_frame), (16, 4, 5));
    assert_eq!(slots[0].fraction, 0.5);
    assert_eq!(slots[0].blend_mode, 1);
    assert!(parse_trace_text("bot_action 20 4").is_err());
}

pub(super) struct LabScenarioDriver {
    kind: String,
    cx: f32,
    ry: f32,
    trace: Option<ParsedTrace>,
    spawned: bool,
    spawn_time: f32,
    spawn_pos: [f32; 3],
    blood_sprite: crate::frontend::map_view::AirBloodSprite,
    pulsers_done: usize,
    shock_wave_spawned: bool,
    trail_next_time: f32,
    bot_loaded: bool,
    bot_death_time: Option<f32>,
    bot_flow_emitted: bool,
    last_time: Option<f32>,
    proj: Option<Projectile>,
    proj_spawn_pos: [f32; 3],
    proj_spawn_vel: [f32; 3],
    impact_origin: Option<[f32; 3]>,
    preview_start: Option<f32>,
}

impl LabScenarioDriver {
    pub(super) fn mirror_pose(&self, map: &LoadedMap, frame: usize) -> Option<([f32; 3], f32, [f32; 3], usize)> {
        if self.kind != "mirror_player" { return None; }
        let trace = self.trace.as_ref()?;
        let actor = trace.bot_client.get(&frame)?;
        map.set_mirror_actions(trace.bot_actions.get(&frame));
        Some((actor.pos, actor.yaw - 90.0, [0.0; 3], actor.weapon))
    }

    pub(super) fn new(spec: &str, trace_path: Option<&Path>) -> Result<Self, String> {
        let mut parts = spec.split(':');
        let kind = parts
            .next()
            .ok_or_else(|| format!("--lab-scenario must be <kind>:<cx>[:<ry>], got {spec:?}"))?;
        let cx_str = parts
            .next()
            .ok_or_else(|| format!("--lab-scenario must be <kind>:<cx>[:<ry>], got {spec:?}"))?;
        let cx: f32 = cx_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid cx in --lab-scenario: {cx_str:?}"))?;
        let ry: f32 = match parts.next() {
            Some(ry_str) => ry_str
                .trim()
                .parse()
                .map_err(|_| format!("invalid ry in --lab-scenario: {ry_str:?}"))?,
            None => 0.0,
        };
        if !cx.is_finite() || !ry.is_finite() {
            return Err("non-finite coordinate in --lab-scenario".into());
        }
        let trace = trace_path.map(parse_trace).transpose()?;
        Ok(Self {
            kind: kind.trim().to_ascii_lowercase(),
            cx,
            ry,
            trace,
            spawned: false,
            spawn_time: 0.0,
            spawn_pos: [cx, ry + 180.0, 108.0],
            blood_sprite: Default::default(),
            pulsers_done: 0,
            shock_wave_spawned: false,
            trail_next_time: 0.0,
            bot_loaded: false,
            bot_death_time: None,
            bot_flow_emitted: false,
            last_time: None,
            proj: None,
            proj_spawn_pos: [0.0; 3],
            proj_spawn_vel: [0.0; 3],
            impact_origin: None,
            preview_start: None,
        })
    }

    pub(super) fn prepare_map<F>(
        &mut self,
        map: &mut LoadedMap,
        layers: &DataLayers,
        upload_tex: F,
    ) where
        F: FnMut(&[u8]) -> Option<u32>,
    {
        if let Some(slot) = lab_actor_slot(&self.kind) {
            let model = LAB_ACTOR_MODELS[slot];
            let spec = if matches!(model, "Baster" | "LR300" | "Ron") {
                format!("{model} t=1 s=0 n=LabBot")
            } else {
                format!("Baster t=1 s=0 m={} n=LabBot", model.to_ascii_lowercase())
            };
            if let Some(roster) = BotRosterEntry::parse(spec.as_bytes()) {
                let warnings = map.spawn_bots_og_rules_with_layers(layers, &[roster], false, false, upload_tex);
                self.bot_loaded = !map.bots.is_empty();
                if !self.bot_loaded {
                    eprintln!("Shine: lab_scenario failed to spawn bot for '{}': {warnings:?}", self.kind);
                }
            }
        }
    }

    /// Advance scenario state for the given frame index and scene time, returning
    /// transient `(projectiles, impacts)` to pass to `LoadedMap::render`.
    pub(super) fn step(
        &mut self,
        map: &mut LoadedMap,
        frame_idx: usize,
        time_sec: f32,
        replay_frames: bool,
        smoke_trails: bool,
    ) -> (Vec<Projectile>, Vec<ImpactEffect>) {
        let dt = match self.last_time {
            Some(prev) if time_sec >= prev => (time_sec - prev).min(0.1),
            _ => 0.05,
        };
        self.last_time = Some(time_sec);
        let cx = self.cx;
        let ry = self.ry;
        let mut projectiles = Vec::new();
        let mut impacts = Vec::new();

        if let Some(&(origin, draws)) = self.trace.as_ref().and_then(|t| t.spawn_spray.get(&frame_idx)) {
            map.replay_spawn_spray(origin, draws, frame_idx == 0);
        }
        map.replay_smoke.clear();
        if smoke_trails && let Some(sprites) = self.trace.as_ref().and_then(|t| t.smoke.get(&frame_idx)) {
            map.replay_smoke.extend_from_slice(sprites);
        }
        match self.kind.as_str() {
            "blood_explode" | "oil_explode" => {
                let oil = self.kind == "oil_explode";
                let trigger = self.trace.as_ref().and_then(|t| t.blood_spawn);
                if !self.spawned {
                    let ready = match trigger {
                        Some((f, _, _)) => frame_idx > f || (!replay_frames && time_sec >= 0.9),
                        None => (replay_frames && frame_idx >= 15) || (!replay_frames && time_sec >= 0.9),
                    };
                    if ready {
                        self.spawned = true;
                        self.spawn_time = trigger.map_or(time_sec, |(_, t, _)| t);
                        self.spawn_pos = trigger.map_or([cx, ry + 180.0, 108.0], |(_, _, p)| p);
                        self.blood_sprite.angle_deg = self.trace.as_ref().and_then(|t| t.blood_angle_deg);
                    }
                }
                if self.spawned {
                    let age = (time_sec - self.spawn_time).max(0.0);
                    let ttl = (1.0 - age).max(0.0);
                    if ttl > 0.0 {
                        // Snapshot impacts are rebuilt every frame. Carry growth
                        // across shots, including frames that aren't saved.
                        self.blood_sprite.step(time_sec);
                        impacts.push(ImpactEffect {
                            smoke_variant: None,
                            sprite: self.blood_sprite.clone(),
                            pos: self.spawn_pos,
                            beam_start: None,
                            color: [1.0, 0.0, 0.0],
                            ttl,
                            size: 20.0,
                            blood: !oil,
                            oil,
                            weapon_idx: None,
                        });
                    }
                }
            }
            "blood_trail" => {
                if !self.spawned {
                    let trigger = self.trace.as_ref().and_then(|t| t.blood_spawn);
                    let ready = match trigger {
                        Some((f, _, _)) => frame_idx > f || (!replay_frames && time_sec >= 0.9),
                        None => (replay_frames && frame_idx >= 15) || (!replay_frames && time_sec >= 0.9),
                    };
                    if ready {
                        self.spawned = true;
                        let pos = trigger.map_or([cx, ry + 180.0, 108.0], |(_, _, p)| p);
                        let t0 = trigger.map_or(time_sec, |(_, t, _)| t);
                        map.spawn_blood_trail(pos, t0, false, self.trace.as_ref().and_then(|t| t.blood_angle_deg));
                    }
                }
            }
            "blood_mark" => {
                if !self.spawned {
                    let trigger = self.trace.as_ref().and_then(|t| t.blood_mark);
                    let ready = match trigger {
                        Some((f, _, _, _, _)) => frame_idx > f || (!replay_frames && time_sec >= 0.9),
                        None => (replay_frames && frame_idx >= 15) || (!replay_frames && time_sec >= 0.9),
                    };
                    if ready {
                        self.spawned = true;
                        let (pos, normal, radius) = trigger.map_or(
                            ([cx, ry + 256.0, 96.0], [0.0, -1.0, 0.0], 28.0),
                            |(_, _, p, n, r)| (p, n, r),
                        );
                        map.project_blood_mark(pos, normal, radius, 0, 0.0);
                    }
                }
            }
            "blood_flow" => {
                if !self.spawned {
                    let trigger = self.trace.as_ref().and_then(|t| t.blood_flow);
                    let ready = match trigger {
                        Some((f, _, _)) => frame_idx > f || (!replay_frames && time_sec >= 0.9),
                        None => (replay_frames && frame_idx >= 10) || (!replay_frames && time_sec >= 0.9),
                    };
                    if ready {
                        self.spawned = true;
                        let pos = trigger.map_or([cx, ry + 192.0, 0.0], |(_, _, p)| p);
                        if let Some(roll) = self.trace.as_ref().and_then(|t| t.pool_roll) {
                            map.project_blood_pool(pos, roll);
                        } else {
                            map.spawn_blood_flow(pos, false);
                        }
                    }
                }
            }
            "rocket_fly" | "grenade_fly" | "blaster_fly" | "sonic_fly" => {
                let weapon_idx = match self.kind.as_str() {
                    "rocket_fly" => 5,
                    "grenade_fly" => 3,
                    "blaster_fly" => 6,
                    _ => 8,
                };
                if let Some(sample) = self.trace.as_ref().and_then(|t| t.proj.get(&frame_idx)) {
                    if sample.alive {
                        if !self.spawned {
                            self.spawned = true;
                            // Server snaps projectile ticks at 50 ms intervals; client evaluates
                            // trajectory at g_flClient_game_time relative to the server spawn tick.
                            let server_t0 = projectile_spawn_tick(sample.time);
                            self.spawn_time = server_t0;
                            self.proj_spawn_pos = sample.pos;
                            self.proj_spawn_vel = sample.vel;
                            self.trail_next_time = server_t0;
                        }
                        let elapsed = (time_sec - self.spawn_time).max(0.0);
                        let (pos, vel) = if weapon_idx == 3 {
                            grenade_flight(self.proj_spawn_pos, self.proj_spawn_vel, elapsed)
                        } else {
                            (
                                [
                                    self.proj_spawn_pos[0] + self.proj_spawn_vel[0] * elapsed,
                                    self.proj_spawn_pos[1] + self.proj_spawn_vel[1] * elapsed,
                                    self.proj_spawn_pos[2] + self.proj_spawn_vel[2] * elapsed,
                                ],
                                self.proj_spawn_vel,
                            )
                        };
                        if smoke_trails && self.trace.is_none() && (weapon_idx == 5 || weapon_idx == 3) && time_sec >= self.trail_next_time {
                            map.spawn_smoke_puff(
                                pos,
                                if weapon_idx == 5 { 64.0 } else { 50.0 },
                                time_sec,
                                if weapon_idx == 5 { 2.0 } else { 1.5 },
                            );
                            self.trail_next_time = time_sec + 0.05;
                        }
                        let launch_angles = (weapon_idx == 3).then(|| {
                            let v = self.proj_spawn_vel;
                            let horiz = (v[0] * v[0] + v[1] * v[1]).sqrt();
                            let pitch = (-v[2]).atan2(horiz.max(1e-4)).to_degrees().round();
                            let yaw = v[1].atan2(v[0]).to_degrees().round();
                            [pitch, yaw]
                        });
                        projectiles.push(Projectile {
                            id: Default::default(),
                            clock: Default::default(),
                            weapon_idx,
                            pos,
                            vel,
                            gravity: if weapon_idx == 3 { GRENADE_GRAVITY } else { 0.0 },
                            bounce: weapon_idx == 3,
                            color: match weapon_idx {
                                6 => [0.3, 1.0, 0.5],
                                8 => [0.4, 0.7, 1.0],
                                _ => [1.0, 0.65, 0.2],
                            },
                            ttl: 10.0,
                            in_water: false,
                            spawn_time: self.spawn_time,
                            next_trail_time: self.trail_next_time,
                            owner_actor: None,
                            owner_bot: None,
                            launch_angles,
                        });
                    }
                } else if !replay_frames || self.trace.is_none() {
                    // Built-in deterministic flight path for --native-only gallery captures.
                    let ready = (replay_frames && frame_idx >= 15) || (!replay_frames && time_sec >= 0.9);
                    if ready {
                        let p = self.proj.get_or_insert_with(|| {
                            self.spawn_time = time_sec;
                            self.trail_next_time = time_sec;
                            let (pos, vel, gravity, bounce): ([f32; 3], [f32; 3], f32, bool) = match weapon_idx {
                                3 => ([cx - 56.0, ry + 180.0, 112.0], [180.0, 0.0, 120.0], 800.0, true),
                                _ => ([cx - 60.0, ry + 180.0, 96.0], [200.0, 0.0, 0.0], 0.0, false),
                            };
                            let launch_angles = (weapon_idx == 3).then(|| {
                                let horiz = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
                                let pitch = (-vel[2]).atan2(horiz.max(1e-4)).to_degrees().round();
                                let yaw = vel[1].atan2(vel[0]).to_degrees().round();
                                [pitch, yaw]
                            });
                            Projectile {
                                id: Default::default(),
                                clock: Default::default(),
                                weapon_idx,
                                pos,
                                vel,
                                gravity,
                                bounce,
                                color: match weapon_idx {
                                    6 => [0.3, 1.0, 0.5],
                                    8 => [0.4, 0.7, 1.0],
                                    _ => [1.0, 0.65, 0.2],
                                },
                                ttl: 10.0,
                                in_water: false,
                                spawn_time: time_sec,
                                next_trail_time: time_sec,
                                owner_actor: None,
                                owner_bot: None,
                                launch_angles,
                            }
                        });
                        p.vel[2] -= p.gravity * dt;
                        for k in 0..3 {
                            p.pos[k] += p.vel[k] * dt;
                        }
                        if smoke_trails && (weapon_idx == 5 || weapon_idx == 3) && time_sec >= self.trail_next_time {
                            map.spawn_smoke_puff(
                                p.pos,
                                if weapon_idx == 5 { 64.0 } else { 50.0 },
                                time_sec,
                                if weapon_idx == 5 { 2.0 } else { 1.5 },
                            );
                            self.trail_next_time = time_sec + 0.05;
                        }
                        projectiles.push(p.clone());
                    }
                }
            }
            "rocket_explode" | "grenade_explode" | "blaster_explode" | "sonic_explode" => {
                let weapon_idx = match self.kind.as_str() {
                    "rocket_explode" => 5,
                    "grenade_explode" => 3,
                    "blaster_explode" => 6,
                    _ => 8,
                };
                let trigger = self.trace.as_ref().and_then(|t| t.explode);
                let spray = self.trace.as_ref().and_then(|t| t.explosion_sprays.get(&frame_idx))
                    .filter(|(_, draws)| matches!((weapon_idx, draws.len()), (3, 3) | (5, 1)));
                if !self.spawned {
                    let ready = match trigger {
                        Some((f, _, _)) => frame_idx > f || (!replay_frames && time_sec >= 0.9),
                        None => (replay_frames && frame_idx >= if weapon_idx == 8 { 17 } else { 18 })
                            || (!replay_frames && time_sec >= 0.9),
                    };
                    if ready && self.trace.as_ref().is_none_or(|t| t.explosion_sprays.is_empty() || spray.is_some()) {
                        self.spawned = true;
                        // Rocket and blaster events snap the server collision
                        // point. SonicCloud retains its fractional position.
                        let pos = trigger.map_or([cx, ry + 240.0, 96.0], |(_, _, p)| {
                            if matches!(weapon_idx, 5 | 6) { p.map(f32::round) } else { p }
                        });
                        // Client arrival occurs on frame_idx > f; HBExp1 (0x1000a280, dwEffects=0x10000)
                        // offsets its origin by +8.0 * normal while HBExpWave projects at the impact point.
                        let t0 = if matches!(weapon_idx, 3 | 5 | 6) && replay_frames {
                            time_sec
                        } else {
                            trigger.map_or(time_sec, |(_, t, _)| t)
                        };
                        self.spawn_time = t0;
                        let normal = [0.0, -1.0, 0.0];
                        // ExplodeProjectileWithRadiusDamage (0x1005f4d0) offsets rocket explosion
                        // event origin by +8.0 * normal; HBExp1 (0x1000a280, dwEffects=0x10000)
                        // also offsets by +8.0 * normal while HBExpWave/HB_Mark stay at impact pos.
                        let event_pos = [pos[0] + normal[0] * 8.0, pos[1] + normal[1] * 8.0, pos[2] + normal[2] * 8.0];
                        let impact = if matches!(weapon_idx, 5 | 6) { event_pos } else { pos };
                        self.impact_origin = Some(impact);
                        match (weapon_idx, spray) {
                            (3 | 5, Some((start, _))) => {
                                map.replay_explosion(impact, normal, weapon_idx, t0, *start);
                            }
                            (5, None) => {
                                map.spawn_explosion_sprays(event_pos, normal, 5, t0);
                                map.spawn_explosion_debris(event_pos, normal, 5, t0);
                                map.project_surface_mark(event_pos, normal, 50.0, SurfaceMarkKind::Burn, [1.0; 4]);
                            }
                            (3, None) => {
                                map.spawn_explosion_sprays(pos, normal, 3, t0);
                                map.spawn_explosion_debris(pos, normal, 3, t0);
                                map.project_surface_mark(pos, normal, 30.0, SurfaceMarkKind::Burn, [1.0; 4]);
                            }
                            (6, _) => {
                                if let Some(draws) = self.trace.as_ref().and_then(|t| t.explode_rng) {
                                    map.replay_hb_impact(pos, normal, t0, draws);
                                } else {
                                    map.spawn_hb_exp_wave(pos, normal, t0);
                                    map.project_surface_mark(pos, normal, 16.0, SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                                }
                            }
                            _ => {
                                map.spawn_sonic_cloud(pos, 3.0);
                            }
                        }
                    }
                }
                if let Some((_, draws)) = spray {
                    map.replay_explosion_sprays(draws);
                }
                if let Some(&draws) = self.trace.as_ref().and_then(|t| t.sonic_cloud.get(&frame_idx)) {
                    map.set_spray_replay_draws(b"SonicCloud", draws);
                }
                // VolumeBuhh (0x10061ae0) spawns in SONIC_STAGE_DAMAGE, transitions to
                // SONIC_STAGE_BURST after +0.1s, and emits SNAP_EVENT_SUPERSONIC_EXPLODE (0x49)
                // which reaches the client ~1 frame later (explode_frame + 3).
                if weapon_idx == 8 && !self.shock_wave_spawned && let Some(pos) = self.impact_origin {
                    let ready = match trigger {
                        Some((f, _, _)) => frame_idx >= f + 3 || (!replay_frames && time_sec >= self.spawn_time + 0.15),
                        None => (replay_frames && frame_idx >= 20) || (!replay_frames && time_sec >= self.spawn_time + 0.15),
                    };
                    if ready {
                        self.shock_wave_spawned = true;
                        map.spawn_world_effect(WorldEffectKind::ShockWave, pos, None, time_sec);
                    }
                }
                if self.trace.is_none() {
                    map.step_debris_fragments(time_sec, 0.05, smoke_trails, true);
                }
                if self.spawned && matches!(weapon_idx, 5 | 6) && let Some(pos) = self.impact_origin {
                    let max_ttl = if weapon_idx == 5 { 0.65 } else { 0.55 };
                    let age = (time_sec - self.spawn_time).max(0.0);
                    let ttl = (max_ttl - age).max(0.0);
                    if ttl > 0.0 {
                        impacts.push(ImpactEffect {
                            smoke_variant: None,
                            sprite: Default::default(),
                            pos,
                            beam_start: None,
                            color: if weapon_idx == 6 { [0.3, 1.0, 0.5] } else { [1.0, 0.65, 0.2] },
                            ttl,
                            size: if weapon_idx == 5 { 50.0 } else { 30.0 },
                            blood: false,
                            oil: false,
                            weapon_idx: Some(weapon_idx),
                        });
                    }
                }
            }
            "pulser_ribbon" => {
                if let Some(trace) = self.trace.as_ref() {
                    while self.pulsers_done < trace.pulsers.len() {
                        let (f, t, start, end, rolls) = trace.pulsers[self.pulsers_done];
                        if frame_idx > f || (!replay_frames && time_sec >= t) {
                            map.replay_pulser(start, end, [0.0, -1.0, 0.0], t, rolls);
                            self.pulsers_done += 1;
                        } else {
                            break;
                        }
                    }
                } else if (replay_frames && matches!(frame_idx, 19 | 22))
                    || (!replay_frames && !self.spawned && time_sec >= 0.9)
                {
                    self.spawned = true;
                    map.spawn_pulser_ribbon_and_mark(
                        [cx - 60.0, ry + 180.0, 96.0],
                        [cx + 60.0, ry + 254.0, 96.0],
                        [0.0, -1.0, 0.0],
                        time_sec,
                    );
                }
            }
            k if lab_actor_slot(k).is_some() => {
                map.replay_brass.clear();
                if let Some(poses) = self.trace.as_ref().and_then(|t| t.brass.get(&frame_idx)) {
                    map.replay_brass.extend_from_slice(poses);
                }
                map.replay_dlights.clear();
                if let Some(dlights) = self.trace.as_ref().and_then(|t| t.dlights.get(&frame_idx)) {
                    map.replay_dlights.extend_from_slice(dlights);
                }
                if self.bot_loaded {
                    if let Some(sample) = self.trace.as_ref().and_then(|t| t.bot.get(&frame_idx)) {
                        let client = self.trace.as_ref().and_then(|t| t.bot_client.get(&frame_idx));
                        // RF_DEAD_ENTITY can arrive while CAF_ALIVE is still set.
                        // Only start the visual death sequence on CAF_DYING/DEAD_HOLD.
                        let visual_health = if client.is_some_and(|c| c.anim & 0x900 == 0 && c.anim & 16 != 0) {
                            sample.health.max(1)
                        } else {
                            sample.health
                        };
                        if visual_health <= 0 && self.bot_death_time.is_none() {
                            self.bot_death_time = Some(sample.time);
                            if !self.bot_flow_emitted {
                                self.bot_flow_emitted = true;
                                map.spawn_blood_flow(sample.pos, false);
                            }
                        }
                        let death_age = self.bot_death_time.map_or(0.0, |t0| (sample.time - t0).max(0.0));
                        map.update_lab_bot(
                            0,
                            client.map_or(sample.pos, |c| c.pos),
                            client.map_or(sample.yaw, |c| c.yaw),
                            sample.vel,
                            client.map_or(sample.weapon, |c| c.weapon),
                            sample.on_ground,
                            sample.crouching,
                            client.map_or(sample.fired, |c| c.flags & 0x8000 != 0),
                            client.map(|c| c.flags & 0x4000 != 0),
                            self.trace.as_ref().and_then(|t| t.bot_actions.get(&frame_idx)),
                            visual_health,
                            sample.death_variant,
                            death_age,
                            dt,
                        );
                    } else if self.trace.is_none() {
                        // Built-in deterministic poses for --native-only gallery captures.
                        let start = self.preview_start.unwrap_or(0.9);
                        let active = (replay_frames && frame_idx >= 16) || (!replay_frames && time_sec >= start);
                        let elapsed = if active { (time_sec - start).max(0.0) } else { 0.0 };
                        let (mut pos, mut vel, yaw, weapon, mut on_ground, mut fired, health) = match k {
                            "baster_run" => (
                                [cx - 64.0 + (elapsed * 220.0).min(128.0), ry + 180.0, 0.0],
                                if active { [220.0, 0.0, 0.0] } else { [0.0; 3] },
                                0.0,
                                0,
                                true,
                                false,
                                100,
                            ),
                            "baster_jump" => (
                                [cx, ry + 180.0, if active { 32.0 } else { 0.0 }],
                                if active { [0.0, 0.0, 200.0] } else { [0.0; 3] },
                                270.0,
                                0,
                                !active,
                                false,
                                100,
                            ),
                            "baster_fire" => (
                                [cx, ry + 180.0, 0.0],
                                [0.0; 3],
                                0.0,
                                1,
                                true,
                                active,
                                100,
                            ),
                            "baster_pistol" | "baster_machinegun" | "baster_shotgun"
                            | "baster_grenade" | "baster_rifle" | "baster_rocket"
                            | "baster_hyperblaster" | "baster_elektra" | "baster_supersonic" => {
                                let w = match k {
                                    "baster_pistol" => 0,
                                    "baster_machinegun" => 1,
                                    "baster_shotgun" => 2,
                                    "baster_grenade" => 3,
                                    "baster_rifle" => 4,
                                    "baster_rocket" => 5,
                                    "baster_hyperblaster" => 6,
                                    "baster_elektra" => 7,
                                    "baster_supersonic" => 8,
                                    _ => 0,
                                };
                                ([cx, ry + 180.0, 0.0], [0.0; 3], 225.0, w, true, active, 100)
                            }
                            "baster_death" => {
                                if active && !self.bot_flow_emitted {
                                    self.bot_flow_emitted = true;
                                    self.bot_death_time = Some(time_sec);
                                    map.spawn_blood_flow([cx, ry + 180.0, 0.0], false);
                                }
                                ([cx, ry + 180.0, 0.0], [0.0; 3], 270.0, 0, true, false, if active { -10 } else { 100 })
                            }
                            _ => ([cx, ry + 180.0, 0.0], [0.0; 3], 270.0, 0, true, false, 100),
                        };
                        if self.preview_start.is_some() && active {
                            match k {
                                "baster_run" if elapsed * 220.0 >= 128.0 => vel = [0.0; 3],
                                "baster_jump" => {
                                    pos[2] = (elapsed * (240.0 - 400.0 * elapsed)).max(0.0);
                                    on_ground = elapsed >= 0.6;
                                    vel[2] = if on_ground { 0.0 } else { 240.0 - 800.0 * elapsed };
                                }
                                "baster_fire" => fired = elapsed % 0.3 < 0.075,
                                _ => {}
                            }
                        }
                        let death_age = self.bot_death_time.map_or(0.0, |t0| (time_sec - t0).max(0.0));
                        let index = if self.preview_start.is_some() { map.bots.len() - 1 } else { 0 };
                        map.update_lab_bot(index, pos, yaw, vel, weapon, on_ground, false, fired, None, None, health, 0, death_age, dt);
                    }
                }
            }
            _ => {}
        }

        (projectiles, impacts)
    }
}
