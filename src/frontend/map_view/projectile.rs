use super::{LoadedMap, Projectile, WEAPONS, load_slv_map};
use ProjectileStep::*;
use std::{
    ffi::OsString,
    io::{BufWriter, Write},
    path::Path,
};

fn scenario(line: &str) -> Option<(i64, Projectile)> {
    let mut fields = line.split_whitespace();
    let id = fields.next()?.parse().ok()?;
    let weapon_idx = match fields.next()? {
        "grenade" => 3,
        "rocket" => 5,
        "blaster" => 6,
        "sonic" => 8,
        _ => return None,
    };
    let mut vector = || {
        let mut v = [0f32; 3];
        for x in &mut v {
            *x = fields.next()?.parse().ok()?;
            if !x.is_finite() {
                return None;
            }
        }
        Some(v)
    };
    let pos = vector()?;
    let vel = vector()?;
    if fields.next().is_some() {
        return None;
    }
    let weapon = &WEAPONS[weapon_idx];
    Some((
        id,
        Projectile {
            weapon_idx,
            pos,
            vel,
            gravity: weapon.projectile_gravity,
            bounce: weapon_idx == 3,
            color: weapon.color,
            ttl: Projectile::initial_lifetime(weapon_idx),
            in_water: false,
            spawn_time: 0.,
            next_trail_time: 0.05,
            owner_bot: None,
        },
    ))
}

fn trace_step(map: &LoadedMap, proj: &mut Projectile, dt: f32) -> Option<&'static str> {
    match begin_step(map, proj, dt) {
        Removed => None,
        Fuse => Some("explode"),
        Teleport => Some("move"),
        Settled => Some("rest"),
        Flight(segment) => {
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
                Contact::Sky => None,
                Contact::Solid | Contact::Wall | Contact::Expired => Some("explode"),
                Contact::Bounce => Some("bounce"),
                Contact::Rest => Some("rest"),
                Contact::Move => Some("move"),
            }
        }
    }
}

/// Run each shot independently against the initial map, without spawning actors.
pub fn trace_projectiles(args: &[OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let [input, output, data, name, dt, seconds] = args else {
        return Err("Usage: ShineNative --projectile-trace <scenarios.txt> <native.csv> <Data directory> <map> <dt> <seconds>".into());
    };
    let dt: f32 = dt.to_string_lossy().parse()?;
    let seconds: f32 = seconds.to_string_lossy().parse()?;
    let ticks = (seconds / dt).ceil();
    if !dt.is_finite()
        || dt <= 0.
        || seconds <= 0.
        || !ticks.is_finite()
        || ticks >= u32::MAX as f32
    {
        return Err("expected positive finite dt and seconds and a tick count fitting u32".into());
    }
    let scenarios = std::fs::read_to_string(input)?;
    let shots = scenarios
        .lines()
        .enumerate()
        .filter(|(_, s)| !s.trim().is_empty())
        .map(|(i, s)| {
            scenario(s).ok_or_else(|| format!("invalid projectile scenario on line {}", i + 1))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let data = Path::new(data);
    let map = load_slv_map(
        &name.to_string_lossy(),
        &data.join("Maps"),
        Some(data),
        |_| None,
    )?;
    let mut out = BufWriter::new(std::fs::File::create(output)?);
    for (id, mut shot) in shots {
        for tick in 0..=ticks as u32 {
            let event = if tick == 0 {
                "spawn"
            } else if let Some(event) = trace_step(&map, &mut shot, dt) {
                event
            } else {
                break;
            };
            let [x, y, z] = shot.pos;
            let [vx, vy, vz] = shot.vel;
            writeln!(out, "{id},{tick},{dt},{event},{x},{y},{z},{vx},{vy},{vz}")?;
            if event == "explode" {
                break;
            }
        }
    }
    out.flush()?;
    Ok(())
}

pub(super) const SONIC_HALF_EXTENT: f32 = 4.;

pub(crate) enum ProjectileStep {
    Fuse,
    Settled,
    Teleport,
    Removed,
    Flight(FlightSegment),
}

pub(crate) struct FlightSegment {
    gravity_step: f32,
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
pub(crate) fn begin_step(map: &LoadedMap, proj: &mut Projectile, dt: f32) -> ProjectileStep {
    let (step_dt, blaster_expired) = if matches!(proj.weapon_idx, 6 | 8) {
        proj.blaster_step_time(dt)
    } else {
        proj.ttl -= dt;
        (dt, false)
    };
    let settled = proj.bounce
        && proj.vel == [0.0; 3]
        && matches!(
            map.trace_world_box(
                proj.pos,
                [proj.pos[0], proj.pos[1], proj.pos[2] - 1.0],
                [-4.0; 3],
                [4.0; 3],
            ),
            Ok(hit) if hit.start_solid || hit.fraction < 1.0
        );
    if !settled {
        proj.vel[2] -= proj.gravity * step_dt;
    }
    if !matches!(proj.weapon_idx, 6 | 8) && proj.ttl <= 0.0 {
        return if proj.bounce { Fuse } else { Removed };
    }
    if settled {
        return Settled;
    }
    let next_pos = [
        proj.pos[0] + proj.vel[0] * step_dt,
        proj.pos[1] + proj.vel[1] * step_dt,
        // ClientEvaluateTrajectory (0x1000d8b0), ballistic kind 6.
        proj.pos[2] + (proj.vel[2] + 0.5 * proj.gravity * step_dt) * step_dt,
    ];
    // Projectiles enter `trigger_teleport` (`TeleportEntityToTarget` 0x1006b420):
    // non-player entities redirect velocity horizontally along dest_yaw clamped to
    // max_speed (or zero if max_speed <= 0) and play tele_in / tele_out sounds.
    if let Some(tp) = map.check_teleport_segment(proj.pos, next_pos, 4.0) {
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
        match map.trace_world_box(proj.pos, next_pos, [-half; 3], [half; 3]) {
            Ok(hit) if hit.start_solid || hit.fraction < 1.0 => {
                let fraction = if hit.start_solid {
                    0.0
                } else {
                    hit.fraction.clamp(0.0, 1.0)
                };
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
        gravity_step: proj.gravity * step_dt,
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
    pub(crate) fn brushes(&self, map: &LoadedMap, proj: &Projectile) -> (BrushHit, BrushHit) {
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
    pub(crate) fn finish(&self, map: &LoadedMap, proj: &mut Projectile) -> Contact {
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
                || (proj.weapon_idx != 8 && map.trace_world_sky_hit(proj.pos, next_pos)) {
                return Sky;
            }
            proj.pos = hit;
            return if proj.weapon_idx == 5 { Solid } else { Wall };
        }
        if proj.bounce {
            // Match EntityMoveTrajectoryWithCollision (0x1004bb30) & GrenadeBounceTouchCallback (0x1005ecd0).
            let trace = map.trace_world_box(proj.pos, next_pos, [-4.0; 3], [4.0; 3]);
            if let Ok(hit) = trace
                && hit.fraction < 1.0
            {
                let n = hit.normal;
                if map.trace_world_sky_hit(proj.pos, next_pos) && n[2] != -1.0 {
                    return Sky;
                }
                let frac = hit.fraction.clamp(0.0, 1.0);
                let hit_pos: [f32; 3] = std::array::from_fn(|i| proj.pos[i] + delta[i] * frac);
                // 0x1004bb30 evaluates velocity at the fractional impact time.
                proj.vel[2] += self.gravity_step * (1.0 - frac);
                if crate::frontend::map_view::Projectile::bounce_grenade(&mut proj.vel, n) {
                    proj.pos = hit_pos;
                    return Rest;
                } else {
                    proj.pos = std::array::from_fn(|i| hit_pos[i] + n[i]);
                }
                return Bounce;
            } else if map.point_solid(next_pos) {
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
    fn enter_floor_contacts_and_fuse() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let data = Path::new(&dir);
        let map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        for kind in ["grenade", "rocket", "blaster", "sonic"] {
            let (_, mut shot) = scenario(&format!("1 {kind} -32 -128 60 0 0 -100")).unwrap();
            let mut events = Vec::new();
            for _ in 0..250 {
                let event = trace_step(&map, &mut shot, 0.01).unwrap();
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
