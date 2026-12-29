use super::{FlightSegment, LoadedMap, Projectile, scenario};
use super::super::weapon_rules::{WeaponRulesOverrides, parse_weapon_rules_from_script};
use std::{fs::File, io::Write, path::Path};

impl FlightSegment {
    /// Sweep the projectile hull against actors before resolving any damage.
    /// Return the nearest impact and bot index (None for the local player).
    pub(crate) fn actor_contact(
        &self, map: &LoadedMap, shot: &mut Projectile, player: Option<([f32; 3], [f32; 3])>,
    ) -> Option<(Option<usize>, [f32; 3])> {
        let mut limit = if self.wall_hit.is_some() {
            self.bot_distance / self.distance.max(1e-6)
        } else { 1. };
        if shot.bounce {
            if let Ok((wall, _)) = map.trace_box_mask(shot.pos, self.next_pos, [-4.; 3], [4.; 3], super::PROJECTILE_MASK) {
                limit = wall.fraction;
            }
        }
        let actors = map.bots.iter().enumerate()
            .filter(|(index, bot)| bot.health > 0 && Some(*index) != shot.owner_bot)
            .map(|(index, bot)| (index, bot.feet))
            .chain(player.map(|(feet, _)| (usize::MAX, feet)));
        let (index, f) = super::super::nearest_projectile_actor(shot.pos, self.next_pos, limit, actors)?;
        let (brush, button) = self.brushes(map, shot);
        if brush.or(button).is_some_and(|(_, dist, _)| dist <= f * self.distance) {
            return None;
        }
        let mut hit: [f32; 3] = std::array::from_fn(|i| shot.pos[i] + self.delta[i] * f);
        if shot.bounce {
            // Ballistic movement reflects and backs off before the actor touch detonates.
            let (feet, velocity) = if index == usize::MAX { player? } else {
                (map.bots[index].feet, map.bots[index].velocity)
            };
            let n = super::super::trace_box_against_actor(
                shot.pos, self.next_pos, feet, [-4.; 3], [4.; 3],
            )?.normal;
            let c = &shot.clock;
            let impact = c.previous + (c.now - c.previous) * f;
            shot.vel[2] = c.velocity[2] - (impact - c.epoch) * shot.gravity;
            let speed = velocity.iter().zip(n).map(|(v, axis)| v * axis).sum::<f32>();
            for (v, axis) in shot.vel.iter_mut().zip(n) { *v -= 2. * speed * axis; }
            if !Projectile::bounce_grenade(&mut shot.vel, n) {
                hit = std::array::from_fn(|i| hit[i] + n[i]);
            }
        }
        Some(((index != usize::MAX).then_some(index), hit))
    }

    /// Multi-player projectile contact sweep across all living non-owner bots and human players.
    /// Returns `(hit_bot_index, hit_human_id, impact_pos)`.
    pub(crate) fn actor_contact_multi(
        &self,
        map: &LoadedMap,
        shot: &mut Projectile,
        humans: &[(crate::engine::sim::PlayerId, [f32; 3], [f32; 3])],
    ) -> Option<(Option<usize>, Option<crate::engine::sim::PlayerId>, [f32; 3])> {
        let mut limit = if self.wall_hit.is_some() {
            self.bot_distance / self.distance.max(1e-6)
        } else {
            1.0
        };
        if shot.bounce
            && let Ok((wall, _)) =
                map.trace_box_mask(shot.pos, self.next_pos, [-4.0; 3], [4.0; 3], super::PROJECTILE_MASK)
        {
            limit = wall.fraction;
        }
        let bot_count = map.bots.len();
        let owner_player = match shot.owner_actor {
            Some(crate::engine::sim::ActorId::Player(pid)) => Some(pid),
            _ => None,
        };
        let owner_bot_id = match shot.owner_actor {
            Some(crate::engine::sim::ActorId::Bot(eid)) => Some(eid),
            _ => None,
        };
        let actors = map
            .bots
            .iter()
            .enumerate()
            .filter(|(index, bot)| {
                bot.health > 0
                    && if let Some(eid) = owner_bot_id {
                        bot.entity_id != eid
                    } else {
                        Some(*index) != shot.owner_bot
                    }
            })
            .map(|(index, bot)| (index, bot.feet))
            .chain(
                humans
                    .iter()
                    .enumerate()
                    .filter(|(_, (pid, _, _))| Some(*pid) != owner_player)
                    .map(|(hi, (_, feet, _))| (bot_count + hi, *feet)),
            );
        let (index, f) = super::super::nearest_projectile_actor(shot.pos, self.next_pos, limit, actors)?;
        let (brush, button) = self.brushes(map, shot);
        if brush.or(button).is_some_and(|(_, dist, _)| dist <= f * self.distance) {
            return None;
        }
        let mut hit: [f32; 3] = std::array::from_fn(|i| shot.pos[i] + self.delta[i] * f);
        let is_human = index >= bot_count;
        if shot.bounce {
            let (feet, velocity) = if is_human {
                let (_, f, v) = humans[index - bot_count];
                (f, v)
            } else {
                (map.bots[index].feet, map.bots[index].velocity)
            };
            let n = super::super::trace_box_against_actor(
                shot.pos,
                self.next_pos,
                feet,
                [-4.0; 3],
                [4.0; 3],
            )?
            .normal;
            let c = &shot.clock;
            let impact = c.previous + (c.now - c.previous) * f;
            shot.vel[2] = c.velocity[2] - (impact - c.epoch) * shot.gravity;
            let speed = velocity.iter().zip(n).map(|(v, axis)| v * axis).sum::<f32>();
            for (v, axis) in shot.vel.iter_mut().zip(n) {
                *v -= 2.0 * speed * axis;
            }
            if !Projectile::bounce_grenade(&mut shot.vel, n) {
                hit = std::array::from_fn(|i| hit[i] + n[i]);
            }
        }
        if is_human {
            Some((None, Some(humans[index - bot_count].0), hit))
        } else {
            Some((Some(index), None, hit))
        }
    }
}

pub(super) struct Target {
    pub(super) steps: u64,
    pub(super) steering: i8,
    feet: [f32; 3],
    velocity: Option<[f32; 3]>,
    armor: i32,
}

pub(super) fn parse(line: &str) -> Option<(i64, Projectile, Option<Target>)> {
    let fields = line.split_whitespace().collect::<Vec<_>>();
    if matches!(fields.len(), 11 | 15 | 16 | 17) && fields[1] == "fire" {
        let (id, shot) = scenario(&fields[..8].join(" "))?;
        let feet: [f32; 3] = [fields[8].parse().ok()?, fields[9].parse().ok()?, fields[10].parse().ok()?];
        let mut target = Target { feet, velocity: None, armor: 0, steps: 0, steering: 0 };
        if fields.len() == 17 {
            target.steering = fields[16].parse().ok()?;
            if !matches!(target.steering, -1 | 1 | 2 | 3 | 4 | 5) { return None; }
        }
        if fields.len() >= 16 {
            target.steps = fields[15].parse().ok()?;
            if shot.weapon_idx == 8 {
                if target.steering != 4 || target.steps != 0 { return None; }
            } else if !(1..=2000).contains(&target.steps) { return None; }
        }
        if fields.len() >= 15 {
            let v: [f32; 3] = [fields[11].parse().ok()?, fields[12].parse().ok()?, fields[13].parse().ok()?];
            target.armor = fields[14].parse().ok()?;
            if !v.iter().all(|x| x.is_finite()) || !(0..=200).contains(&target.armor) { return None; }
            target.velocity = Some(v);
        }
        feet.iter().all(|v| v.is_finite()).then_some((id, shot, Some(target)))
    } else {
        let (id, shot) = scenario(line)?;
        Some((id, shot, None))
    }
}

pub(super) struct Targets {
    commands: Option<BotCommands>,
    output: File,
    rules: WeaponRulesOverrides,
    moving: bool,
    target_idx: usize,
    pre_launch_safe: Option<[f32; 3]>,
}

struct BotCommands {
    safe: [f32; 3],
    queue: std::collections::VecDeque<[f32; 6]>,
    previous: f32,
}

impl BotCommands {
    fn advance(&mut self, map: &mut LoadedMap, now: f32, pinned: bool) -> std::io::Result<()> {
        while self.queue.front().is_some_and(|c| c[0] <= now + 0.0001) {
            let [time, forward, right, _, yaw, brakes] = self.queue.pop_front().unwrap();
            let dt = time - self.previous;
            if dt < 0. || dt > 0.11 { return Err(std::io::Error::other("invalid bot command interval")); }
            // ServerProcessClientMoveCommand leaves flCommand_time unchanged
            // for sub-millisecond remainders after an AI think.
            if dt < 0.001 { continue; }
            self.previous = time;
            let bot = &map.bots[0];
            let (mut feet, mut velocity, mut ground) = (bot.feet, bot.velocity, bot.on_ground);
            let mut knock = bot.knockback_time;
            let mut land = bot.landing_time;
            if pinned {
                feet = self.safe;
                velocity = [0.; 3];
                ground = false;
                knock = 0.;
            }
            for _ in 0..brakes as usize { super::super::sim_bots::apply_arrival_braking(&mut velocity); }
            let (s, c) = yaw.to_radians().sin_cos();
            let len = forward.hypot(right).max(1.);
            let wish = [(forward*c + right*s)/len, (forward*s - right*c)/len];
            let speed = map.movement.player_speed;
            map.movement.player_speed *= forward.abs().max(right.abs()) / 127.;
            map.step_player_with_actors(&mut feet, &mut velocity, &mut ground, wish, false, false, 0., dt, &[], &mut knock, &mut land);
            map.movement.player_speed = speed;
            self.safe = feet;
            if !pinned {
                let bot = &mut map.bots[0];
                bot.feet = feet;
                bot.velocity = velocity;
                bot.on_ground = ground;
                bot.knockback_time = knock;
                bot.landing_time = land;
            }
        }
        Ok(())
    }
}

impl Targets {
    pub(super) fn load_commands(&mut self, path: &Path) -> std::io::Result<()> {
        let text = std::fs::read_to_string(path)?;
        let mut lines = text.lines();
        let parse = |line: &str| line.split_whitespace().map(|x| x.parse::<f32>().ok()
            .filter(|v| v.is_finite()).ok_or_else(|| std::io::Error::other("invalid command value")))
            .collect::<std::io::Result<Vec<_>>>();
        let mut safe: [f32; 3] = parse(lines.next().unwrap_or(""))?.try_into().map_err(|_| std::io::Error::other("invalid bot spawn"))?;
        // Last valid origin is saved before the final slice of the second
        // 100 ms spawn command (66 ms + 34 ms).
        safe[2] -= 400. * (0.1_f32 + 0.066).powi(2);
        let mut queue = std::collections::VecDeque::new();
        for line in lines {
            let cmd: [f32; 6] = parse(line)?.try_into().map_err(|_| std::io::Error::other("invalid bot command"))?;
            if !(0. ..=2.).contains(&cmd[5]) || cmd[5].fract() != 0. { return Err(std::io::Error::other("invalid brake count")); }
            if cmd[3] != 0. || cmd[1..3].iter().any(|v| !(-128.0..=127.0).contains(v)) { return Err(std::io::Error::other("unsupported bot axes")); }
            if cmd[0] > 1.1001 { queue.push_back(cmd); }
        }
        self.commands = Some(BotCommands { safe, queue, previous: 1.1 });
        Ok(())
    }

    pub(super) fn new(data: &Path, output: &Path) -> std::io::Result<Self> {
        let script = std::fs::read(data.join("Scripts/DMRules.scr"))?;
        Ok(Self {
            commands: None,
            moving: false,
            output: File::create(output.with_extension("hits.csv"))?,
            rules: parse_weapon_rules_from_script(&script, "Arcade"),
            target_idx: 0,
            pre_launch_safe: None,
        })
    }

    pub(super) fn target_index(&self) -> usize {
        self.target_idx
    }

    pub(super) fn prepare(
        &mut self,
        map: &mut LoadedMap,
        data: &Path,
        target: Option<&Target>,
        spawn_time: f32,
        frame_dt: f32,
    ) -> Result<(), &'static str> {
        self.moving = target.is_some_and(|t| t.velocity.is_some());
        self.pre_launch_safe = None;
        let Some(target) = target else {
            map.bots.clear();
            self.target_idx = 0;
            return Ok(());
        };
        if target.steering == 4 && self.commands.is_none() {
            // Autonomous surviving-bot trials: spawn the exact 2-bot DM roster matching
            // OG `projectile_trace.rs:312-316` and run pre-impact frames from t=1.0 to
            // `spawn_time` with no fake human enemy.
            let roster = [
                crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Shooter").unwrap(),
                crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=Target").unwrap(),
            ];
            map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
            self.target_idx = 1;
            let target_spawn = map.bots.get(self.target_idx).map(|b| b.feet);
            let mut pre_t = 1.0f32;
            map.set_sim_time(pre_t);
            while pre_t + frame_dt * 0.5 < spawn_time {
                pre_t += frame_dt;
                map.set_sim_time(pre_t);
                if pre_t >= 1.15 {
                    map.step_bots_with_rules_and_projectiles(
                        [1e6; 3],
                        0.0,
                        false,
                        false,
                        frame_dt,
                        None,
                        &self.rules,
                        &[],
                    );
                } else {
                    for bot in &mut map.bots {
                        bot.velocity[2] -= map.gravity * frame_dt;
                        bot.feet[2] += bot.velocity[2] * frame_dt;
                    }
                }
                map.step_pickups([1e6; 3], 0, 0, frame_dt);
            }
            self.pre_launch_safe = if spawn_time <= 1.2 {
                target_spawn.map(|s| [s[0], s[1], s[2] - 400.0 * (0.1_f32 + 0.066).powi(2)])
            } else {
                map.bots.get(self.target_idx).map(|b| b.feet)
            };
        } else {
            self.target_idx = 0;
            if map.bots.is_empty() {
                let logic: &[u8] = if target.steering >= 4 { b"LR300 t=2 s=0 n=Target" } else { b"Mario m=lr300" };
                let roster = [crate::engine::bot_logic::BotRosterEntry::parse(logic).unwrap()];
                map.spawn_bot_previews(data, &roster, false, |_| None);
            }
        }
        let bot = map.bots.get_mut(self.target_idx).ok_or("could not create target bot")?;
        bot.feet = target.feet;
        bot.health = if target.steering == 5 { 30 } else { 500 };
        bot.armor = target.armor;
        bot.velocity = target.velocity.unwrap_or_default();
        bot.on_ground = true;
        bot.knockback_time = 0.;
        if target.steering >= 4 { bot.yaw = 180.; }
        Ok(())
    }

    pub(super) fn drift(&self, map: &mut LoadedMap, dt: f32) {
        if self.moving {
            let bot = &mut map.bots[self.target_idx];
            for i in 0..3 { bot.feet[i] += bot.velocity[i] * dt; }
        }
    }

    fn motion(&self, map: &LoadedMap) -> String {
        if !self.moving { return String::new(); }
        let bot = &map.bots[self.target_idx];
        let [x,y,z] = bot.feet;
        format!(",{x},{y},{z},{}", bot.on_ground as u8)
    }

    pub(super) fn follow(&mut self, map: &mut LoadedMap, id: i64, tick: u64, target: &Target, dt: f32, mut now: f32) -> std::io::Result<()> {
        let bot = &map.bots[self.target_idx];
        let (mut feet, mut velocity, mut ground) = (bot.feet, bot.velocity, bot.on_ground);
        let mut timer = bot.knockback_time;
        let mut landing = 0.;
        let mut triggered = false;
        if let Some(cmd) = &mut self.commands {
            while cmd.queue.front().is_some_and(|c| c[0] <= now + 0.0001) {
                cmd.previous = cmd.queue.pop_front().unwrap()[0];
            }
        }
        for frame in 1..=target.steps {
            if target.steering >= 4 {
                // First observation runs at the end of the impact frame.
                if frame > 1 {
                    now += dt;
                    map.set_sim_time(now);
                    if let Some(cmd) = &mut self.commands {
                        cmd.advance(map, now, false)?;
                    } else {
                        map.step_bots_with_rules_and_projectiles([1e6; 3], 0., false, false, dt, None, &self.rules, &[]);
                        map.step_pickups([1e6; 3], 0, 0, dt);
                    }
                }
                map.entity_slots.time = now;
                map.entity_slots.finish_frame(now, map.pickups.iter().filter_map(|p| p.entity_slot));
                if map.bots[self.target_idx].take_gibbed() {
                    map.entity_slots.gib_event();
                    triggered = true;
                }
                let suffix = if target.steering != 5 { "" } else if map.entity_slots.has_gib_event() {
                    ",1"
                } else if triggered { ",2" } else { ",0" };
                self.sample(map, id, tick + frame, suffix)?;
                continue;
            }
            now += dt;
            // CUserCmd and the previous command time are both stored as floats.
            let dt = now - (now - dt);
            let forward = match target.steering {
                2 => if feet[0] < 128. { 1. } else { -1. },
                3 => if feet[0] < 96. { 1. } else { -1. },
                axis => axis as f32,
            };
            map.step_player_with_actors(&mut feet, &mut velocity, &mut ground, [forward, 0.], false, false, 0., dt, &[], &mut timer, &mut landing);
            let bot = &mut map.bots[self.target_idx];
            bot.feet = feet;
            bot.velocity = velocity;
            bot.on_ground = ground;
            let mut suffix = String::new();
            if target.steering == 3 {
                let pool = &mut map.entity_slots;
                pool.time = now;
                pool.finish_frame(now, std::iter::empty());
                if !triggered && feet[0] >= 96. {
                    pool.gib_event();
                    triggered = true;
                }
                let state = if !triggered { 0 } else if pool.has_gib_event() { 1 } else { 2 };
                suffix = format!(",{state}");
            }
            self.sample(map, id, tick + frame, &suffix)?;
        }
        Ok(())
    }

    pub(super) fn record(&mut self, map: &mut LoadedMap, shot: &Projectile, id: i64, tick: u64, event: &str) -> std::io::Result<()> {
        if event == "explode" {
            let radius = match shot.weapon_idx {
                3 => self.rules.grenade_radius,
                5 => self.rules.missile_radius,
                6 => 20.,
                _ => 0.,
            };
            map.damage_bots_splash_with_rules(shot.pos, radius, self.rules.damages[shot.weapon_idx], None, &self.rules);
        }
        self.sample(map, id, tick, "")
    }

    pub(super) fn cloud(&mut self, map: &mut LoadedMap, shot: &Projectile, id: i64, tick: u64, dt: f32, projectile: usize, target: &Target) -> std::io::Result<usize> {
        use super::super::{SonicCloud, SonicStage};
        let mut cloud = SonicCloud::spawn(&mut map.entity_slots, projectile, shot.clock.now, shot.pos, None, &self.rules)
            .ok_or_else(|| std::io::Error::other("no Sonic cloud slot"))?;
        let mut tick = tick;
        let mut previous = shot.clock.now;
        map.entity_slots.time = shot.clock.now;
        if let Some(cmd) = &mut self.commands {
            cmd.advance(map, shot.clock.now, true)?;
        }
        for frame in 0..= (60. / dt).ceil() as u64 {
            if target.steering == 4 && frame > 0 {
                map.set_sim_time(map.entity_slots.time + dt);
                if let Some(cmd) = &mut self.commands {
                    if frame == 1 {
                        map.bots[self.target_idx].feet = cmd.safe;
                        map.bots[self.target_idx].on_ground = false;
                    }
                    cmd.advance(map, map.entity_slots.time + dt, false)?;
                } else {
                    if frame == 1
                        && let Some(safe) = self.pre_launch_safe
                    {
                        map.bots[self.target_idx].feet = safe;
                        map.bots[self.target_idx].on_ground = false;
                    }
                    map.step_bots_with_rules_and_projectiles([1e6; 3], 0., false, false, dt, None, &self.rules, &[]);
                    map.step_pickups([1e6; 3], 0, 0, dt);
                }
                map.entity_slots.time += dt;
                map.entity_slots.finish_frame(map.entity_slots.time, std::iter::once(cloud.slot)
                    .chain(map.pickups.iter().filter_map(|p| p.entity_slot)));
                if map.bots[self.target_idx].take_gibbed() { map.entity_slots.gib_event(); }
            }
            let Some((stage, time, elapsed)) = cloud.step(shot.clock.now, dt, self.rules.sonic_life_time) else { continue };
            if target.steering == 4 {
                // Production bot movement already integrated each server frame.
            } else if self.moving {
                self.drift(map, time - previous);
                previous = time;
            } else {
                map.bots[self.target_idx].velocity = [0.; 3];
                map.bots[self.target_idx].on_ground = true;
            }
            if matches!(stage, SonicStage::Damage) { cloud.trace(map); }
            let mut credit = vec![true; map.bots.len()];
            cloud.bots(map, stage, elapsed, &self.rules, &mut credit);
            tick += 1;
            let bot = &map.bots[self.target_idx];
            let health = bot.health as f32 - cloud.pending_damage(self.target_idx + 1);
            let [x,y,z] = bot.velocity;
            let motion = self.motion(map);
            writeln!(self.output, "{id},{tick},{health},{},{x},{y},{z}{motion},{time},{elapsed}", bot.armor)?;
            if matches!(stage, SonicStage::Remove) { return Ok(cloud.slot); }
        }
        Err(std::io::Error::other("Sonic cloud exceeded trace limit"))
    }

    fn sample(&mut self, map: &LoadedMap, id: i64, tick: u64, suffix: &str) -> std::io::Result<()> {
        let bot = &map.bots[self.target_idx];
        let [vx, vy, vz] = bot.velocity;
        let motion = self.motion(map);
        let health = if bot.health == 0 { bot.death_raw_health } else { bot.health };
        writeln!(self.output, "{id},{tick},{health},{},{vx},{vy},{vz}{motion}{suffix}", bot.armor)
    }
}

