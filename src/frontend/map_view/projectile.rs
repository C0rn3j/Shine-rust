use super::{load_headless_map, MapWorld, Projectile, launch::scenario};
use ProjectileStep::*;
use std::{
    ffi::OsString,
    io::{BufWriter, Write},
    path::Path,
};

#[path = "projectile_target.rs"]
mod target;

fn trace_step(map: &mut MapWorld, proj: &mut Projectile, dt: f32) -> Option<&'static str> {
    match begin_step(map, proj, dt) {
        Fuse => Some("explode"),
        Teleport => Some("move"),
        Settled => Some("rest"),
        Flight(segment) => {
            if !map.bots.is_empty()
                && let Some((_, hit)) = segment.actor_contact(map, proj, None)
            {
                proj.pos = hit;
                return Some("explode");
            }
            let (brush, button) = if proj.weapon_idx == 8 {
                let dir = segment.delta.map(|v| v / segment.distance.max(1e-6));
                (
                    map.trace_breakable_ray(proj.pos, dir, segment.bot_distance),
                    map.trace_button_ray(proj.pos, dir, segment.bot_distance),
                )
            } else {
                segment.brushes(map, proj)
            };
            if let Some((_, _, hit)) = brush.or(button) {
                proj.pos = hit;
                return Some("explode");
            }
            match segment.finish(map, proj) {
                // The server trace observes removal, including sky and expiry.
                Contact::Sky => Some("explode"),
                Contact::Solid | Contact::Wall | Contact::Expired => Some("explode"),
                Contact::Bounce => Some("bounce"),
                Contact::Rest => Some("rest"),
                Contact::Move => Some("move"),
            }
        }
    }
}

/// Run each shot against the initial map and optionally one stationary bot.
pub fn trace_projectiles(args: &[OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let [input, output, data, name, dt, seconds, extra @ ..] = args else {
        return Err("Usage: ShineNative --projectile-trace <scenarios.txt> <native.csv> <Data directory> <map> <dt> <seconds>".into());
    };
    let dt: f64 = dt.to_string_lossy().parse()?;
    let seconds: f64 = seconds.to_string_lossy().parse()?;
    let ticks = (seconds / dt - 1e-9).ceil().max(1.);
    if !dt.is_finite()
        || dt <= 0.
        || seconds <= 0.
        || !ticks.is_finite()
        || !seconds.is_finite()
        || ticks >= u32::MAX as f64
    {
        return Err("expected positive finite dt and seconds and a tick count fitting u32".into());
    }
    let mut starts = std::collections::HashMap::<i64, f32>::new();
    let mut snapshots = std::collections::HashMap::<i64, super::EntitySlots>::new();
    let continuous = matches!(extra, [_, flag] if flag == "--continuous");
    let churn = continuous || matches!(extra, [_, flag] if flag == "--churn");
    let mut callbacks = std::collections::VecDeque::new();
    let replay = matches!(extra, [_, flag] if flag == "--bot-inputs");
    let extra = if churn || replay { &extra[..1] } else { extra };
    if let [file] = extra {
        if continuous {
            for line in std::fs::read_to_string(Path::new(file).with_extension("events.txt"))?.lines() {
                let (time, source) = line.split_once(' ').ok_or("missing actor callback")?;
                let time = time.parse::<f32>()?;
                if !matches!(source, "1" | "2" | "3") || !time.is_finite() || time < 1.1
                    || callbacks.back().is_some_and(|&last| last > time) {
                    return Err("invalid actor callback".into());
                }
                callbacks.push_back(time);
            }
        }
        let slots = Path::new(file).with_extension("slots.txt");
        if churn && slots.exists() { return Err("churn trials cannot import slots".into()); }
        if slots.exists() {
            for line in std::fs::read_to_string(slots)?.lines() {
                let (id, list) = line.split_once(' ').ok_or("missing free list")?;
                let pool = super::EntitySlots::from_snapshot(list).ok_or("invalid free list")?;
                if snapshots.insert(id.parse()?, pool).is_some() { return Err("duplicate free list".into()); }
            }
        }
        for line in std::fs::read_to_string(file)?.lines() {
            let (id, value) = line.split_once(' ').ok_or("invalid launch clock")?;
            let time = value.parse::<f32>()?;
            if !time.is_finite() || starts.insert(id.parse()?, time).is_some() {
                return Err("invalid or duplicate launch time".into());
            }
        }
    } else if !extra.is_empty() {
        return Err("only one launch clock file is supported".into());
    }
    let scenarios = std::fs::read_to_string(input)?;
    let shots = scenarios
        .lines()
        .enumerate()
        .filter(|(_, s)| !s.trim().is_empty())
        .map(|(i, s)| {
            target::parse(s).ok_or_else(|| format!("invalid projectile scenario on line {}", i + 1))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let data = Path::new(data);
    let mut map = load_headless_map(
        &name.to_string_lossy(),
        &data.join("Maps"),
        Some(data),
    )?;
    let mut out = BufWriter::new(std::fs::File::create(output)?);
    let mut allocations = std::fs::File::create(Path::new(output).with_extension("slots.txt"))?;
    let mut targets = if shots.iter().any(|(_, _, feet)| feet.is_some()) {
        Some(target::Targets::new(data, Path::new(output))?)
    } else { None };
    if replay {
        if shots.len() != 1 || !shots[0].2.as_ref().is_some_and(|t| t.steering == 4) || !snapshots.is_empty() {
            return Err("command replay requires one surviving bot and no slot snapshot".into());
        }
        targets.as_mut().ok_or("missing replay target")?
            .load_commands(&Path::new(&extra[0]).with_extension("commands"))?;
    }
    let initial_lifts = map.lifts.clone();
    let frame_dt = dt as f32;
    for (id, mut shot, feet) in shots {
        if !extra.is_empty() {
            shot.spawn_time = *starts.get(&id).ok_or("missing launch time")?;
        }
        if let Some(targets) = &mut targets {
            targets.prepare(&mut map, data, feet.as_ref(), shot.spawn_time, frame_dt)?;
            if targets.target_index() > 0 {
                shot.owner_bot = Some(0);
            }
        }
        map.lifts.clone_from(&initial_lifts);
        if !continuous { map.entity_slots = snapshots.remove(&id).unwrap_or_default(); }
        let mut released = String::new();
        if churn {
            // The server removes the previous trial's entities three seconds
            // before rebuilding its free list. Preserve recent event cooldowns.
            let delay = match id { 1 => 0.5, 2 => 1.85, 3 => 2.2, _ => return Err("unknown churn trial".into()) };
            map.pickups.retain(|p| p.entity_slot.is_none());
            let setup = shot.spawn_time - delay;
            if continuous && (!(0.002..=0.1).contains(&frame_dt) || !(4.0..=3600.).contains(&setup)) {
                return Err("invalid continuous churn clock".into());
            }
            let advance = |map: &mut MapWorld, until: f32, events: &mut std::collections::VecDeque<f32>| {
                let pool = &mut map.entity_slots;
                while pool.time + frame_dt * 0.5 < until {
                    pool.time += frame_dt;
                    while events.front().is_some_and(|&time| time <= pool.time + frame_dt * 0.5) {
                        events.pop_front();
                        pool.gib_event();
                    }
                    pool.finish_frame(pool.time, map.pickups.iter().filter_map(|p| p.entity_slot));
                }
            };
            if continuous {
                map.entity_slots.time = setup - 3.;
                map.entity_slots.finish_frame(setup - 3., std::iter::empty());
                advance(&mut map, setup, &mut callbacks);
                map.entity_slots.rebuild_order();
            }
            map.entity_slots.time = setup;
            let first = map.pickups.len();
            for _ in 0..3 { map.drop_weapon_at([1408., 320., -224.], 5, 1); }
            if map.pickups.len() != first + 3 { return Err("churn allocation failed".into()); }
            released = format!(" {}", map.pickups[first].entity_slot.unwrap());
            map.pickups[first].despawn_timer = Some(0.);
            map.step_pickups([1e6; 3], 100, 0, 0.);
            if continuous { advance(&mut map, shot.spawn_time, &mut callbacks); }
            map.entity_slots.time = shot.spawn_time;
        }
        let projectile = map.entity_slots.allocate(shot.spawn_time).ok_or("no projectile slot")?;
        map.warm_trace_lifts(shot.spawn_time, dt)?;
        let mut frame = 0;
        for tick in 0u64.. {
            let dt = if tick == 0 {
                0.
            } else {
                if !shot.clock.has_remainder() {
                    if frame >= ticks as u32 {
                        break;
                    }
                    frame += 1;
                    map.step_brush_frame(&mut [1e6; 3], &mut [0.; 3],
                        shot.spawn_time + frame as f32 * dt as f32, dt as f32);
                }
                shot.dispatch_time(dt as f32)
            };
            if let Some(targets) = &targets { targets.drift(&mut map, dt); }
            let event = if tick == 0 {
                "spawn"
            } else if let Some(event) = trace_step(&mut map, &mut shot, dt) {
                event
            } else {
                break;
            };
            let [x, y, z] = shot.pos;
            if let Some(targets) = &mut targets && feet.is_some() {
                targets.record(&mut map, &shot, id, tick, event)?;
                if event == "explode" && shot.weapon_idx == 8 {
                    let slot = targets.cloud(&mut map, &shot, id, tick, dt, projectile, feet.as_ref().unwrap())?;
                    if continuous {
                        map.entity_slots.time = shot.clock.now;
                        map.entity_slots.release(projectile);
                    }
                    writeln!(allocations, "{id} {projectile} {slot}{released}")?;
                } else if event == "explode" && let Some(target) = &feet {
                    targets.follow(&mut map, id, tick, target, frame_dt, shot.clock.now)?;
                }
            }
            let [vx, vy, vz] = shot.vel;
            writeln!(out, "{id},{tick},{dt},{event},{x},{y},{z},{vx},{vy},{vz}")?;
            if event == "explode" {
                break;
            }
        }
    }
    if !callbacks.is_empty() { return Err("unconsumed actor callbacks".into()); }
    out.flush()?;
    Ok(())
}

pub(super) const SONIC_HALF_EXTENT: f32 = 4.;
// Server projectile initializers use a distinct mask. Player-only clip
// surfaces (including the bevel beside Enter's mirror) must be skipped.
pub(super) const PROJECTILE_MASK: u32 = 0x0203_0103;

/// EntityRunMovementByType splits a server frame at scheduled thinks.
/// Keep the server clock in f32: its rounding affects both splits and fuses.
#[derive(Clone, Debug, Default)]
pub struct ProjectileClock {
    pub(crate) slot: Option<usize>,
    started: bool,
    previous: f32,
    end: f32,
    now: f32,
    next: f32,
    remaining: f32,
    origin: [f32; 3],
    velocity: [f32; 3],
    epoch: f32,
    anchored: bool,
    settled: bool,
    due: bool,
}

impl ProjectileClock {
    pub(super) fn reset_trajectory(&mut self) {
        self.anchored = false;
        self.settled = false;
    }
    pub(crate) fn has_remainder(&self) -> bool {
        self.remaining > 0.
    }
}

impl Projectile {
    pub(crate) fn is_settled(&self) -> bool {
        self.clock.settled
    }

    pub(crate) fn dispatch_time(&mut self, dt: f32) -> f32 {
        let c = &mut self.clock;
        if !c.started {
            c.started = true;
            c.end = self.spawn_time;
            c.next = (self.spawn_time as f64 + 0.1) as f32;
        }
        let available = if c.has_remainder() {
            std::mem::take(&mut c.remaining)
        } else {
            c.previous = c.end;
            c.end += dt;
            dt
        };
        c.now = c.end;
        let scheduled = matches!(self.weapon_idx, 3 | 5);
        if scheduled && c.next < c.end && c.end - c.next < available {
            c.remaining = c.end - c.next;
            c.now = c.next;
        }
        c.due = scheduled && c.next as f64 <= c.now as f64 + 0.001;
        available - c.remaining
    }

    fn think(&mut self) -> bool {
        if !self.clock.due {
            return false;
        }
        self.clock.next = (self.clock.now as f64 + 0.1) as f32;
        self.clock.now as f64
            > self.spawn_time as f64 + Self::initial_lifetime(self.weapon_idx) as f64
    }
}

pub(crate) enum ProjectileStep {
    Fuse,
    Settled,
    Teleport,
    Flight(FlightSegment),
}

pub(crate) struct FlightSegment {
    pub next_pos: [f32; 3],
    pub delta: [f32; 3],
    pub distance: f32,
    pub proj_dir: [f32; 3],
    pub wall_hit: Option<[f32; 3]>,
    pub bot_distance: f32,
    pub blaster_expired: bool,
}

pub(crate) enum Contact {
    Move,
    Bounce,
    Rest,
    Sky,
    Wall,
    Solid,
    Expired,
}
type BrushHit = Option<(usize, f32, [f32; 3])>;

// Actors can intercept the segment before world contact is resolved.
pub(crate) fn begin_step(map: &MapWorld, proj: &mut Projectile, dt: f32) -> ProjectileStep {
    let (step_dt, blaster_expired) = if matches!(proj.weapon_idx, 6 | 8) {
        proj.blaster_step_time(dt)
    } else {
        proj.ttl -= dt;
        (dt, false)
    };
    if proj.clock.settled {
        return if proj.think() { Fuse } else { Settled };
    }
    if proj.weapon_idx == 5 && proj.think() {
        return Fuse;
    }
    let next_pos = if proj.bounce {
        let c = &mut proj.clock;
        if !c.anchored {
            c.epoch = c.previous;
            c.origin = proj.pos;
            c.velocity = proj.vel;
            c.anchored = true;
        }
        let t = c.now - c.epoch;
        proj.vel[2] = c.velocity[2] - t * proj.gravity;
        let mut pos = std::array::from_fn(|i| c.origin[i] + t * c.velocity[i]);
        pos[2] -= t * t * proj.gravity * 0.5;
        pos
    } else {
        std::array::from_fn(|i| proj.pos[i] + proj.vel[i] * step_dt)
    };
    // Projectiles enter `trigger_teleport` (`TeleportEntityToTarget` 0x1006b420):
    // non-player entities redirect velocity horizontally along dest_yaw clamped to
    // max_speed (or zero if max_speed <= 0) and play tele_in / tele_out sounds.
    if let Some(tp) = map.check_teleport_segment(proj.pos, next_pos, 4.0) {
        proj.clock.anchored = false;
        proj.pos = tp.dest_origin;
        if let Some(max_spd) = tp.max_speed.filter(|&s| s > 0.0) {
            let cur_spd =
                (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2])
                    .sqrt()
                    .min(max_spd);
            let dyaw = tp.dest_yaw.to_radians();
            proj.vel = [dyaw.cos() * cur_spd, dyaw.sin() * cur_spd, 0.0];
        } else {
            proj.vel = [0.0; 3];
        }
        return Teleport;
    }
    if proj.bounce {
        // A pusher may have entered the grenade's bounds since the previous
        // dispatch. Move the sweep start along with it, leaving the ballistic
        // endpoint anchored to the last bounce.
        let mask = PROJECTILE_MASK;
        for lift in &map.lifts {
            if lift.waypoints.is_empty() || lift.waypoint_wait > 0. { continue; }
            let shift = lift.translation();
            let local = std::array::from_fn(|i| proj.pos[i] - shift[i]);
            let inside = |p| map.collision.trace_world_brushes(
                p, p, [-4.; 3], [4.; 3], lift.first_node, mask,
            ).is_ok_and(|h| h.start_solid);
            if inside(local) {
                let push = lift.direction.map(|d| d * lift.speed * dt);
                if !inside(std::array::from_fn(|i| local[i] + push[i])) {
                    for (p, delta) in proj.pos.iter_mut().zip(push) { *p += delta; }
                }
            }
        }
    }
    let delta = std::array::from_fn::<_, 3, _>(|i| next_pos[i] - proj.pos[i]);
    let distance = delta.iter().map(|v| v * v).sum::<f32>().sqrt();
    // Arcade w_missile_size is 8; the original blaster uses half
    // that value as each extent. Rules overrides are not yet loaded.
    let wall_hit = if matches!(proj.weapon_idx, 5 | 6 | 8) {
        let half = if proj.weapon_idx == 8 {
            SONIC_HALF_EXTENT
        } else {
            4.
        };
        match map.trace_box_mask(proj.pos, next_pos, [-half; 3], [half; 3], PROJECTILE_MASK).map(|p| p.0) {
            Ok(hit) if hit.start_solid || hit.fraction < 1.0 => {
                // 0x1004ad70 stores the trace endpoint before dispatching
                // touches even when start_solid alone triggered the touch.
                let fraction = hit.fraction.clamp(0.0, 1.0);
                Some(std::array::from_fn(|i| proj.pos[i] + delta[i] * fraction))
            }
            Ok(_) => None,
            Err(_) => map.trace_ray(proj.pos, delta.map(|v| v / distance.max(1e-6)), distance),
        }
    } else {
        None
    };
    let bot_distance = wall_hit
        .map(|hit| {
            (0..3)
                .map(|i| (hit[i] - proj.pos[i]).powi(2))
                .sum::<f32>()
                .sqrt()
        })
        .unwrap_or(distance);
    let proj_dir = if distance > 1e-6 {
        delta.map(|v| v / distance)
    } else {
        [0.0, 0.0, 1.0]
    };
    Flight(FlightSegment {
        next_pos,
        delta,
        distance,
        proj_dir,
        wall_hit,
        bot_distance,
        blaster_expired,
    })
}
impl FlightSegment {
    pub(crate) fn brushes(&self, map: &MapWorld, proj: &Projectile) -> (BrushHit, BrushHit) {
        let Self {
            proj_dir,
            bot_distance,
            ..
        } = *self;
        let brk = map.trace_breakable_ray(proj.pos, proj_dir, bot_distance);
        let btn = map.trace_button_ray(proj.pos, proj_dir, bot_distance);
        let brk_first = match (brk, btn) {
            (Some((_, bd, _)), Some((_, td, _))) => bd <= td,
            (Some(_), None) => true,
            _ => false,
        };
        if brk_first { (brk, None) } else { (None, btn) }
    }
    pub(crate) fn finish(&self, map: &MapWorld, proj: &mut Projectile) -> Contact {
        let contact = self.resolve(map, proj);
        if proj.bounce && matches!(contact, Contact::Move | Contact::Bounce) && proj.think() {
            return Contact::Expired;
        }
        contact
    }
    fn resolve(&self, map: &MapWorld, proj: &mut Projectile) -> Contact {
        use Contact::*;
        let Self {
            next_pos,
            delta,
            wall_hit,
            blaster_expired,
            ..
        } = *self;
        if let Some(hit) = wall_hit {
            if (proj.weapon_idx == 8 && map.sonic_sky(proj.pos, next_pos))
                || (proj.weapon_idx != 8 && map.trace_world_sky_hit(proj.pos, next_pos))
            {
                return Sky;
            }
            proj.pos = hit;
            return if proj.weapon_idx == 5 { Solid } else { Wall };
        }
        if proj.bounce {
            // Match EntityMoveTrajectoryWithCollision (0x1004bb30) & GrenadeBounceTouchCallback (0x1005ecd0).
            let trace = map.trace_box_surface(
                proj.pos, next_pos, [-4.0; 3], [4.0; 3], PROJECTILE_MASK,
            );
            if let Ok((hit, _, surface)) = trace
                && hit.fraction < 1.0
            {
                let n = hit.normal;
                if map.trace_world_sky_hit(proj.pos, next_pos) && n[2] != -1.0 {
                    return Sky;
                }
                let frac = hit.fraction.clamp(0.0, 1.0);
                let hit_pos: [f32; 3] = std::array::from_fn(|i| proj.pos[i] + delta[i] * frac);
                // 0x1004bb30 evaluates velocity at the fractional impact time.
                let c = &mut proj.clock;
                let impact = c.previous + (c.now - c.previous) * frac;
                proj.vel[2] = c.velocity[2] - (impact - c.epoch) * proj.gravity;
                // 1004bb30: reflect relative to the hit entity, add its
                // velocity back, then damp and test for rest in world space.
                // R(v - u) + u = R(v - 2 n (n.u)) for unit plane normals.
                let speed = surface[0] * n[0] + surface[1] * n[1] + surface[2] * n[2];
                for (v, normal) in proj.vel.iter_mut().zip(n) {
                    *v -= 2.0 * speed * normal;
                }
                if crate::frontend::map_view::Projectile::bounce_grenade(&mut proj.vel, n) {
                    proj.pos = hit_pos;
                    c.anchored = false;
                    c.settled = true;
                    return Rest;
                } else {
                    proj.pos = std::array::from_fn(|i| hit_pos[i] + n[i]);
                }
                c.origin = proj.pos;
                c.velocity = proj.vel;
                c.epoch = c.now;
                return Bounce;
            } else if trace.is_err() && map.point_solid(next_pos) {
                proj.clock.anchored = false;
                let mut hit_floor = false;
                for axis in 0..3 {
                    let mut probe = proj.pos;
                    probe[axis] = next_pos[axis];
                    if map.point_solid(probe) {
                        if axis == 2 && proj.vel[2] < 0.0 {
                            hit_floor = true;
                        }
                        proj.vel[axis] = -proj.vel[axis] * 0.65;
                    } else {
                        proj.pos[axis] = next_pos[axis];
                    }
                }
                let speed = (proj.vel[0] * proj.vel[0]
                    + proj.vel[1] * proj.vel[1]
                    + proj.vel[2] * proj.vel[2])
                    .sqrt();
                if hit_floor && speed < 40.0 {
                    proj.vel = [0.0; 3];
                    proj.clock.settled = true;
                    return Rest;
                }
                return Bounce;
            } else {
                proj.pos = next_pos;
                return Move;
            }
        } else if proj.weapon_idx != 8 && map.point_solid(next_pos) {
            if map.trace_world_sky_hit(proj.pos, next_pos) {
                return Sky;
            }
            return Solid;
        }
        proj.pos = next_pos;
        if blaster_expired { Expired } else { Move }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_brush_frames_match_server_contacts_despite_wall_clock_changes() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.join("Maps").is_dir() { return; }
        for (name, line, hz, warmup, dispatch, height, rebound) in [
            ("Enter", "2 grenade 224 -1728 64 0 320 -90", 20., 3, 4, 39.3624, [148.3561, -145.78912, -141.33282]),
            ("Refinery", "24 grenade 521 -135 16 0 0 700", 120., 6348, 46, 211.97269, [0., 0., -271.2639]),
        ] {
            let mut map = load_headless_map(name, &data.join("Maps"), Some(&data)).unwrap();
            let (_, mut shot) = scenario(line).unwrap();
            let dt = 1. / hz;
            let mut elapsed = 0.;
            let mut server = 1.1;
            let mut feet = [1e6; 3];
            let mut tick = 0;
            'frames: for frame in 0..warmup + 100 {
                if frame == warmup { shot.spawn_time = server; }
                map.set_rotator_time(900. + frame as f32 * 0.41);
                map.step_brush_frame(&mut feet, &mut [0.; 3], 1.1 + elapsed + dt, dt);
                elapsed += dt;
                server += dt;
                if frame < warmup { continue; }
                if name == "Enter" {
                    let mirror = &map.rotators[0];
                    assert!((mirror.angle(5000.) - (server - 0.8) * 35.).abs() < 0.001);
                    map.step_rotators(&mut feet, dt);
                }
                loop {
                    tick += 1;
                    let slice = shot.dispatch_time(dt);
                    let event = trace_step(&mut map, &mut shot, slice);
                    if event == Some("bounce") {
                        assert!((shot.pos[2] - height).abs() < 0.01, "{name} {:?}", shot.pos);
                        for (a, b) in shot.vel.into_iter().zip(rebound) {
                            assert!((a - b).abs() < 0.01, "{name} {:?}", shot.vel);
                        }
                        assert_eq!(tick, dispatch);
                        break 'frames;
                    }
                    if !shot.clock.has_remainder() { break; }
                }
            }
            assert_eq!(tick, dispatch, "{name} missing rebound");
        }
    }

    #[test]
    fn scenario_requires_exact_finite_vectors() {
        for line in [
            "1 grenade 1 2 3 4 5",
            "1 rocket NaN 2 3 4 5 6",
            "1 blaster 1 2 3 4 5 6 7",
            "1 unknown 1 2 3 4 5 6",
        ] {
            assert!(scenario(line).is_none());
        }
    }

    #[test]
    fn scheduled_think_splits_frame_and_preserves_remainder() {
        let (_, mut shot) = scenario("1 grenade 0 0 10 0 0 0").unwrap();
        assert_eq!(shot.dispatch_time(0.06), 0.06);
        assert!(!shot.think());
        let first = shot.dispatch_time(0.06);
        assert!((first - 0.04).abs() < 1e-6);
        assert!(shot.clock.due && shot.clock.has_remainder());
        assert!(!shot.think());
        let second = shot.dispatch_time(0.06);
        assert!((first + second - 0.06).abs() < 1e-6);
        assert!(!shot.clock.due && !shot.clock.has_remainder());
    }

    #[test]
    fn enter_floor_contacts_and_fuse() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let data = Path::new(&dir);
        let mut map = load_headless_map("enter", &data.join("Maps"), Some(data)).unwrap();
        let (_, mut sonic) = scenario("1 sonic -32 -128 60 0 0 -500").unwrap();
        for _ in 0..13 {
            let dt = sonic.dispatch_time(0.008);
            assert_eq!(trace_step(&mut map, &mut sonic, dt), Some("move"));
        }
        assert_eq!(sonic.pos[2], 8.);
        let dt = sonic.dispatch_time(0.008);
        assert_eq!(trace_step(&mut map, &mut sonic, dt), Some("explode"));
        assert_eq!(sonic.pos[2], 4.);
        for kind in ["grenade", "rocket", "blaster", "sonic"] {
            let (_, mut shot) = scenario(&format!("1 {kind} -32 -128 60 0 0 -100")).unwrap();
            let mut events = Vec::new();
            for _ in 0..250 {
                let dt = shot.dispatch_time(0.01);
                let event = trace_step(&mut map, &mut shot, dt).unwrap();
                events.push(event);
                if event == "explode" {
                    break;
                }
            }
            assert_eq!(events[0], "move");
            assert_eq!(events.last(), Some(&"explode"));
            assert_eq!(events.contains(&"bounce"), kind == "grenade");
            if kind == "grenade" {
                assert!(events.contains(&"rest"));
                assert!(shot.ttl <= 0.);
            }
        }
    }
}
