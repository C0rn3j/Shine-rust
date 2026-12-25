use super::{FlightSegment, LoadedMap, Projectile, scenario};
use super::super::weapon_rules::{WeaponRulesOverrides, parse_weapon_rules_from_script};
use std::{fs::File, io::Write, path::Path};

impl FlightSegment {
    /// Sweep the projectile hull against actors before resolving any damage.
    /// Return the nearest impact and bot index (None for the local player).
    pub(crate) fn actor_contact(
        &self, map: &LoadedMap, shot: &mut Projectile, player: Option<[f32; 3]>,
    ) -> Option<(Option<usize>, [f32; 3])> {
        let mut limit = if self.wall_hit.is_some() {
            self.bot_distance / self.distance.max(1e-6)
        } else { 1. };
        if shot.bounce {
            if let Ok(wall) = map.trace_world_box(shot.pos, self.next_pos, [-4.; 3], [4.; 3]) {
                limit = wall.fraction;
            }
        }
        let actors = map.bots.iter().enumerate()
            .filter(|(index, bot)| bot.health > 0 && Some(*index) != shot.owner_bot)
            .map(|(index, bot)| (index, bot.feet))
            .chain(player.map(|feet| (usize::MAX, feet)));
        let (index, f) = super::super::nearest_projectile_actor(shot.pos, self.next_pos, limit, actors)?;
        let (brush, button) = self.brushes(map, shot);
        if brush.or(button).is_some_and(|(_, dist, _)| dist <= f * self.distance) {
            return None;
        }
        let mut hit: [f32; 3] = std::array::from_fn(|i| shot.pos[i] + self.delta[i] * f);
        if shot.bounce {
            // Ballistic movement reflects and backs off before the actor touch detonates.
            let feet = if index == usize::MAX { player? } else { map.bots[index].feet };
            let n = super::super::trace_box_against_actor(
                shot.pos, self.next_pos, feet, [-4.; 3], [4.; 3],
            )?.normal;
            let c = &shot.clock;
            let impact = c.previous + (c.now - c.previous) * f;
            shot.vel[2] = c.velocity[2] - (impact - c.epoch) * shot.gravity;
            if !Projectile::bounce_grenade(&mut shot.vel, n) {
                hit = std::array::from_fn(|i| hit[i] + n[i]);
            }
        }
        Some(((index != usize::MAX).then_some(index), hit))
    }
}

pub(super) fn parse(line: &str) -> Option<(i64, Projectile, Option<[f32; 3]>)> {
    let fields = line.split_whitespace().collect::<Vec<_>>();
    if fields.len() == 11 && fields[1] == "fire" {
        let (id, shot) = scenario(&fields[..8].join(" "))?;
        let feet: [f32; 3] = [fields[8].parse().ok()?, fields[9].parse().ok()?, fields[10].parse().ok()?];
        feet.iter().all(|v| v.is_finite()).then_some((id, shot, Some(feet)))
    } else {
        let (id, shot) = scenario(line)?;
        Some((id, shot, None))
    }
}

pub(super) struct Targets {
    output: File,
    rules: WeaponRulesOverrides,
}

impl Targets {
    pub(super) fn new(data: &Path, output: &Path) -> std::io::Result<Self> {
        let script = std::fs::read(data.join("Scripts/DMRules.scr"))?;
        Ok(Self {
            output: File::create(output.with_extension("hits.csv"))?,
            rules: parse_weapon_rules_from_script(&script, "Arcade"),
        })
    }

    pub(super) fn prepare(&self, map: &mut LoadedMap, data: &Path, feet: Option<[f32; 3]>) -> Result<(), &'static str> {
        let Some(feet) = feet else {
            map.bots.clear();
            return Ok(());
        };
        if map.bots.is_empty() {
            let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
            map.spawn_bot_previews(data, &roster, false, |_| None);
        }
        let bot = map.bots.first_mut().ok_or("could not create target bot")?;
        bot.feet = feet;
        bot.health = 500;
        bot.armor = 0;
        bot.velocity = [0.; 3];
        bot.on_ground = true;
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
        self.sample(map, id, tick)
    }

    pub(super) fn cloud(&mut self, map: &mut LoadedMap, shot: &Projectile, id: i64, tick: u64, dt: f32, deferred: bool) -> std::io::Result<()> {
        use super::super::{SonicCloud, SonicStage};
        let mut cloud = SonicCloud::new(shot.pos, None, &self.rules);
        if deferred { cloud.defer_first_frame(shot.clock.now); }
        let mut tick = tick;
        for _ in 0..= (60. / dt).ceil() as u64 {
            let Some((stage, time, elapsed)) = cloud.step(shot.clock.now, dt, self.rules.sonic_life_time) else { continue };
            let bot = &mut map.bots[0];
            bot.velocity = [0.; 3];
            bot.on_ground = true;
            if matches!(stage, SonicStage::Damage) { cloud.trace(map); }
            cloud.bots(map, stage, elapsed, &self.rules, &mut [true]);
            tick += 1;
            let bot = &map.bots[0];
            let health = bot.health as f32 - cloud.pending_damage(1);
            let [x,y,z] = bot.velocity;
            writeln!(self.output, "{id},{tick},{health},{},{x},{y},{z},{time},{elapsed}", bot.armor)?;
            if matches!(stage, SonicStage::Remove) { return Ok(()); }
        }
        Err(std::io::Error::other("Sonic cloud exceeded trace limit"))
    }

    fn sample(&mut self, map: &LoadedMap, id: i64, tick: u64) -> std::io::Result<()> {
        let bot = &map.bots[0];
        let [vx, vy, vz] = bot.velocity;
        writeln!(self.output, "{id},{tick},{},{},{vx},{vy},{vz}", bot.health, bot.armor)
    }
}

