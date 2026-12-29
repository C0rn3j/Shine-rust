//! Native VolumeBuhh simulation. See docs/SONIC-EXPLOSION.md.
use super::{LoadedMap, types::*};

/// CServer::ServerAllocateObjectIndex (10056920). The cursor advances
/// after swapping the selected entry with the head of the free list.
#[derive(Clone, Debug)]
pub(crate) struct EntitySlots {
    pub(crate) time: f32,
    free: Vec<(usize, f32)>,
    used: Vec<usize>,
    gib_events: Vec<(usize, f32)>,
}

impl Default for EntitySlots {
    fn default() -> Self {
        Self { time: 1.1, free: (1..1024).rev().map(|i| (i, 0.)).collect(), used: Vec::new(), gib_events: Vec::new() }
    }
}

impl EntitySlots {
    pub(super) fn from_snapshot(line: &str) -> Option<Self> {
        let mut seen = [false; 1024];
        let mut free = Vec::new();
        for pair in line.split_whitespace() {
            let (index, time) = pair.split_once(':')?;
            let index = index.parse::<usize>().ok()?;
            let time = time.parse::<f32>().ok()?;
            if index == 0 || !time.is_finite() || std::mem::replace(seen.get_mut(index)?, true) {
                return None;
            }
            free.push((index, time));
        }
        free.reverse();
        (free.len() >= 2).then_some(Self { time: 0., free, used: Vec::new(), gib_events: Vec::new() })
    }

    // SpawnPlayerGibVoiceEvent creates a network entity even with effects disabled.
    pub(crate) fn gib_event(&mut self) {
        if let Some(slot) = self.allocate(self.time) {
            self.gib_events.push((slot, self.time));
        }
    }

    pub(super) fn has_gib_event(&self) -> bool { !self.gib_events.is_empty() }

    pub(super) fn rebuild_order(&mut self) {
        self.free.sort_unstable_by_key(|&(slot, _)| std::cmp::Reverse(slot));
    }

    pub(crate) fn allocate(&mut self, now: f32) -> Option<usize> {
        let head = self.free.len().checked_sub(1)?;
        let threshold = (now - 2.).max(1.);
        let i = self.free.iter().rposition(|&(_, time)| time < threshold).unwrap_or(head);
        let (slot, _) = self.free.swap_remove(i);
        self.used.push(slot);
        Some(slot)
    }

    pub(super) fn release(&mut self, slot: usize) {
        let index = self.used.iter().position(|&s| s == slot).expect("live entity slot");
        self.used.swap_remove(index);
        self.free.push((slot, self.time));
    }

    pub(crate) fn finish_frame(&mut self, now: f32, alive: impl Iterator<Item = usize>) {
        let mut keep = [false; 1024];
        self.gib_events.retain(|&(slot, start)| {
            keep[slot] = now - start <= 0.3;
            keep[slot]
        });
        for slot in alive { keep[slot] = true; }
        self.used.sort_unstable();
        self.used.retain(|&slot| {
            if !keep[slot] { self.free.push((slot, now)); }
            keep[slot]
        });
    }
}

type V = [f32; 3];
fn clear_path(map: &LoadedMap, a: V, b: V) -> bool {
    map.trace_box_mask(a, b, [-1.; 3], [1.; 3], 0x103)
        .is_ok_and(|(hit, _)| hit.fraction == 1.)
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn add_scaled(a: V, b: V, scale: f32) -> V {
    std::array::from_fn(|i| a[i] + b[i] * scale)
}
fn unit(v: V) -> V {
    normalize3_or(v, [0.; 3])
}
fn cached(v: f32) -> f32 {
    (v + 0.5).trunc().max(0.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SonicStage {
    Damage,
    Burst,
    Wait,
    Wind,
    Remove,
}

#[derive(Debug)]
struct Lobe {
    hit: V,
    normal: V,
    fraction: f32,
    radius: f32,
    energy: f32,
}

#[derive(Debug)]
pub(crate) struct SonicCloud {
    pub(crate) id: crate::engine::sim::EntityId,
    pub(crate) slot: usize,
    skip_dispatch: bool,
    pub origin: V,
    pub owner_actor: Option<crate::engine::sim::ActorId>,
    pub owner: Option<usize>,
    stage: SonicStage,
    age: f32,
    delay: f32,
    clock: Option<(f32, f32, f32)>,
    radius: f32,
    damage: f32,
    length: f32,
    lobes: Vec<Lobe>,
    // Native health is integral. Preserve sub-point cloud hits between thinks.
    remainder: Vec<f32>,
}

impl SonicCloud {
    pub(crate) fn spawn(slots: &mut EntitySlots, projectile: usize, now: f32,
        origin: V, owner: Option<usize>, rules: &WeaponRulesOverrides) -> Option<Self> {
        let mut cloud = Self::new(origin, owner, rules);
        cloud.slot = slots.allocate(now)?;
        cloud.skip_dispatch = cloud.slot < projectile;
        Some(cloud)
    }

    pub(super) fn pending_damage(&self, slot: usize) -> f32 {
        self.remainder.get(slot).copied().unwrap_or_default()
    }

    pub fn new(origin: V, owner: Option<usize>, rules: &WeaponRulesOverrides) -> Self {
        Self {
            id: Default::default(),
            slot: 0,
            skip_dispatch: false,
            origin,
            owner_actor: None,
            owner,
            stage: SonicStage::Damage,
            age: 0.,
            delay: cached(rules.sonic_prepare_buhhh_time),
            clock: None,
            radius: rules.sonic_init_damage_radius,
            damage: rules.sonic_damage,
            length: 4. * rules.sonic_init_damage_radius,
            lobes: Vec::new(),
            remainder: Vec::new(),
        }
    }

    // EntityRunMovementByType splits the frame at the volume's think deadline.
    // Wind and cloud damage use only the portion preceding the split.
    pub fn step(&mut self, now: f32, dt: f32, lifetime: f32) -> Option<(SonicStage, f32, f32)> {
        let (end, next, start) = self.clock.unwrap_or((now, now + self.delay, now));
        let end = if self.clock.is_some() { end + dt } else { end };
        self.clock = Some((end, next, start));
        if std::mem::take(&mut self.skip_dispatch) { return None; }
        if next as f64 > end as f64 + 0.001 { return None; }
        let split = end > next && end - next < dt;
        let time = if split { next } else { end };
        let elapsed = if split { dt - (end - next) } else { dt };
        let start = if self.stage == SonicStage::Damage { time } else { start };
        self.clock = Some((end, (time as f64 + 0.1) as f32, start));
        self.age = time - start;
        Some((self.transition(lifetime), time, elapsed))
    }

    fn transition(&mut self, lifetime: f32) -> SonicStage {
        use SonicStage::*;
        let event = self.stage;
        self.stage = match event {
            Damage => {
                self.age = 0.;
                Burst
            }
            Burst => Wait,
            Wait => Wind,
            Wind if self.age <= lifetime => Wind,
            Wind | Remove => Remove,
        };
        event
    }

    // 10060cb0..10060e30: trace once, then use the amplified radius for eligibility.
    fn prepare(&mut self, mut probe: impl FnMut(V) -> Option<(f32, V)>) {
        let mut boost = 0.;
        let mut rays = Vec::with_capacity(26);
        for dir in VOLUME_BUHH_DIRS {
            let end = add_scaled(self.origin, unit(dir), self.length);
            if let Some((fraction, normal)) = probe(end) {
                let f = fraction.clamp(0., 1.);
                boost += 1. - f.sqrt();
                rays.push((f, normal, add_scaled(self.origin, sub(end, self.origin), f)));
            }
        }
        let base = self.radius;
        self.radius *= (1. + boost).sqrt();
        self.damage *= 1. + boost;
        for (fraction, normal, hit) in rays {
            if fraction * self.length >= self.radius {
                continue;
            }
            let q = 1. - (fraction * self.length / self.radius).powi(2);
            self.lobes.push(Lobe {
                hit,
                normal,
                fraction,
                radius: 2. * base * q.sqrt(),
                energy: q * self.damage * (1.5 / 26.),
            });
        }
    }

    pub fn trace(&mut self, map: &LoadedMap) {
        let origin = self.origin;
        self.prepare(|end| {
            let (hit, sky) = map
                .trace_box_mask(origin, end, [-1.; 3], [1.; 3], 0x103)
                .ok()?;
            (!sky).then_some((hit.fraction, hit.normal))
        });
    }

    // 10060f70 and 10062590 share visibility geometry but use different gains.
    fn sample(&self, point: V, wind: bool, clear: impl Fn(V, V) -> bool) -> (f32, V) {
        let delta = sub(self.origin, point);
        let d = len3(delta);
        let toward = unit(delta);
        let visible = d < self.radius && clear(self.origin, point);
        let direct = if visible {
            self.damage * (1. - d / self.radius)
        } else {
            0.
        };
        let mut pull = if wind && d > 128. {
            toward.map(|v| v * direct * 18.)
        } else {
            [0.; 3]
        };
        let (mut total, mut seen, mut reflected) = (1_f32, 1_f32, 0_f32);
        for ray in &self.lobes {
            // Even distant and occluded lobes enter the direct-path weighting.
            if !wind && visible && ray.fraction > 0. {
                let alignment = dot3(toward, unit(sub(self.origin, ray.hit)));
                if alignment > 0. {
                    let weight = alignment * alignment;
                    let range = d / self.length;
                    let lower = weight * range * 0.75;
                    let gain = if ray.fraction > (1. - weight) * range * 1.25 {
                        1.
                    } else if ray.fraction <= lower {
                        0.
                    } else {
                        (1.5 * (ray.fraction - lower) / lower).min(1.)
                    };
                    total += weight;
                    seen += weight * gain;
                }
            }
            let v = sub(ray.hit, point);
            let distance = len3(v);
            if distance >= ray.radius {
                continue;
            }
            let to_hit = unit(v);
            if wind && visible && dot3(toward, to_hit) <= 0. {
                continue;
            }
            if !clear(ray.hit, point) {
                continue;
            }
            let energy = ray.energy * (1. - distance / ray.radius);
            if wind {
                pull = add_scaled(pull, to_hit, 30. * energy);
            } else {
                let cosine = dot3(to_hit, ray.normal);
                let mut gain = 0.;
                if cosine <= 0. {
                    gain = 24. * (1. + cosine).powi(8);
                    if gain > 16. {
                        gain = (gain - 6. * (gain - 16.).powi(2)).max(0.);
                    }
                    gain *= 1. + cosine * len3(sub(to_hit, ray.normal));
                }
                reflected += (energy * (1. + gain)).min(ray.energy);
            }
        }
        (direct * (seen / total).sqrt() + reflected, pull)
    }

    pub(super) fn quake(&self, feet: V, rules: &WeaponRulesOverrides) -> V {
        let [x, y, z] = sub(self.origin, feet);
        let d2 = x * x + y * y + z * z;
        if d2 >= self.radius * self.radius {
            return [0.; 3];
        }
        let up = (self.damage * (1. - d2 / self.radius.powi(2)))
            .min(cached(rules.sonic_max_quake_amplitude));
        let phase =
            std::f32::consts::TAU * d2.sqrt() / cached(rules.sonic_quake_wavelength).max(1.);
        let lateral = up * cached(rules.sonic_quake_h_wave_amplitude) * phase.sin();
        let dir = unit([x, y, 0.]);
        [dir[0] * lateral, dir[1] * lateral, up]
    }

    fn wind(
        &self,
        force: V,
        distance: f32,
        velocity: V,
        grounded: bool,
        gravity: f32,
        dt: f32,
        rules: &WeaponRulesOverrides,
    ) -> (V, f32) {
        let t = self.age * 4.;
        let scale = (0.7 * (t - 1.1) / (0.7 + 0.2 * t).powi(2)).min(1.);
        let wind = force.map(|v| v * scale);
        let dir = unit(wind);
        let speed = len3(wind).min(cached(rules.sonic_max_wind_speed));
        let x = -(1. - cached(rules.sonic_gamma_of_wind).min(0.999)).ln() * dt;
        let blend = (1. - 1. / (1. + x + x.powi(3))) * if grounded { 0.5 } else { 1. };
        let mut impulse = dir.map(|v| v * (speed - dot3(velocity, dir)) * blend);
        if distance < self.radius && self.age <= 10. {
            let x = 3. * (10. - self.age) * distance / self.radius;
            impulse[2] += gravity * dt * (x * x / (1. + x)).clamp(0., 1.);
        }
        let radius = cached(rules.sonic_cloud_radius);
        let damage = if distance < radius {
            cached(rules.sonic_cloud_max_damage) * distance * dt / radius
        } else {
            0.
        };
        (impulse, damage)
    }

    /// Player slot 0, bot slots 1.. . Damage uses the bounds midpoint; quake,
    /// buoyancy and cloud damage use the native entity origin at the feet.
    pub fn affect(
        &mut self,
        map: &LoadedMap,
        event: SonicStage,
        slot: usize,
        feet: V,
        velocity: &mut V,
        grounded: &mut bool,
        armor: Option<&mut i32>,
        dt: f32,
        rules: &WeaponRulesOverrides,
    ) -> (i32, f32, f32) {
        let point = [feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5];
        let clear = |a, b| clear_path(map, a, b);
        let (impulse, mut damage) = match event {
            SonicStage::Damage => (
                [0.; 3],
                (self.sample(point, false, clear).0 * 0.05)
                    .min(cached(rules.sonic_max_shockwave_damage)),
            ),
            SonicStage::Burst if *grounded => (self.quake(feet, rules), 0.),
            SonicStage::Wind => self.wind(
                self.sample(point, true, clear).1,
                len3(sub(self.origin, feet)),
                *velocity,
                *grounded,
                map.gravity(),
                dt,
                rules,
            ),
            _ => return (0, 0., 0.),
        };
        *velocity = add_scaled(*velocity, impulse, 1.);
        // 10061cc0 and 10062090 clear FL_ONGROUND only for toss/bounce
        // entities. Actor movement resolves ground contact on its next step.
        if self.owner.map_or(0, |i| i + 1) == slot {
            damage *= rules.tct_self_radius_damage_factor;
        }
        // ApplyEntityDamageAndKnockback (101131e0) starts PMF_TIME_KNOCKBACK
        // even with zero direction. Compute it before armor and health rounding.
        let duration = if damage > 0. {
            (damage.trunc() * 2.).clamp(50., 200.) * 0.001
        } else { 0. };
        // 101131e0 passes the truncated individual pulse to armor, then
        // deducts the integer absorption from the original float damage.
        if let Some(armor) = armor {
            damage -= apply_armor_absorption(damage as i32, armor, rules.tactical_mode, 0) as f32;
        }
        if self.remainder.len() <= slot {
            self.remainder.resize(slot + 1, 0.);
        }
        let raw = self.remainder[slot] + damage;
        let take = raw.round().max(0.) as i32;
        self.remainder[slot] = raw - take as f32;
        (
            take,
            if event == SonicStage::Burst && rules.tactical_mode {
                impulse[2] * 8.
            } else {
                0.
            },
            duration,
        )
    }

    // Settled bouncing projectiles have zero velocity in the native simulation.
    // They receive the full wind response, even on the ground.
    pub fn grenades(
        &self,
        map: &LoadedMap,
        event: SonicStage,
        dt: f32,
        rules: &WeaponRulesOverrides,
        shots: &mut [Projectile],
    ) {
        for shot in shots.iter_mut().filter(|s| s.bounce) {
            let pos = shot.pos;
            let impulse = match event {
                SonicStage::Burst if shot.vel == [0.; 3] => self.quake(pos, rules),
                SonicStage::Wind => {
                    let (_, force) = self.sample(pos, true, |a, b| clear_path(map, a, b));
                    self.wind(
                        force,
                        len3(sub(self.origin, pos)),
                        shot.vel,
                        false,
                        map.gravity(),
                        dt,
                        rules,
                    )
                    .0
                }
                _ => continue,
            };
            shot.vel = add_scaled(shot.vel, impulse, 1.);
            if impulse != [0.; 3] {
                shot.clock.reset_trajectory();
            }
        }
    }

    /// Apply `VolumeBuhhApplyDamageToObjects` (`0x10061ee0`) shockwave damage to unbroken
    /// `func_breakable` brushes and shootable `func_button`s. Returns broken brush centers.
    pub fn objects(&self, map: &mut LoadedMap, event: SonicStage, rules: &WeaponRulesOverrides) -> Vec<V> {
        if event != SonicStage::Damage {
            return Vec::new();
        }
        let cap = cached(rules.sonic_max_shockwave_damage);
        let brk_hits: Vec<(usize, V, f32)> = map.breakables.iter().enumerate()
            .filter(|(_, b)| !b.broken && b.health > 0.0)
            .filter_map(|(idx, b)| {
                let center = [
                    (b.bounds_min[0] + b.bounds_max[0]) * 0.5,
                    (b.bounds_min[1] + b.bounds_max[1]) * 0.5,
                    (b.bounds_min[2] + b.bounds_max[2]) * 0.5,
                ];
                let dmg = (self.sample(center, false, |a, c| clear_path(map, a, c)).0 * 0.05).min(cap);
                (dmg > 0.0).then_some((idx, center, dmg))
            })
            .collect();
        let btn_hits: Vec<(usize, f32)> = map.effect_triggers.iter().enumerate()
            .filter(|(_, t)| t.is_button && t.max_health > 0.0 && !(t.once && t.fired) && t.health > 0.0)
            .filter_map(|(idx, t)| {
                let center = [
                    (t.bounds_min[0] + t.bounds_max[0]) * 0.5,
                    (t.bounds_min[1] + t.bounds_max[1]) * 0.5,
                    (t.bounds_min[2] + t.bounds_max[2]) * 0.5,
                ];
                let dmg = (self.sample(center, false, |a, c| clear_path(map, a, c)).0 * 0.05).min(cap);
                (dmg > 0.0).then_some((idx, dmg))
            })
            .collect();
        let mut broken = Vec::new();
        for (idx, center, dmg) in brk_hits {
            if map.apply_breakable_damage(idx, center, [0.0; 3], dmg) {
                broken.push(center);
            }
        }
        for (idx, dmg) in btn_hits {
            map.apply_button_damage(idx, dmg);
        }
        broken
    }

    pub fn bots(
        &mut self,
        map: &mut LoadedMap,
        event: SonicStage,
        dt: f32,
        rules: &WeaponRulesOverrides,
        player_credit: &mut [bool],
    ) {
        for i in 0..map.bots.len() {
            let bot = &map.bots[i];
            if bot.health <= 0 {
                continue;
            }
            let (mut vel, mut ground) = (bot.velocity, bot.on_ground);
            let mut armor = bot.armor;
            let (damage, _, duration) = self.affect(
                map,
                event,
                i + 1,
                bot.feet,
                &mut vel,
                &mut ground,
                Some(&mut armor),
                dt,
                rules,
            );
            let bot = &mut map.bots[i];
            if bot.knockback_time == 0. && bot.landing_time == 0. {
                bot.knockback_time = duration;
            }
            bot.armor = armor;
            bot.velocity = vel;
            bot.on_ground = ground;
            if damage <= 0 {
                continue;
            }
            let take = damage;
            bot.add_body_damage(take as f32, None);
            bot.apply_raw_health_damage(take);
            if bot.health <= 0 {
                bot.respawn_timer = BOT_RESPAWN_DELAY;
                bot.deaths = bot.deaths.saturating_add(1);
                let feet = bot.feet;
                let robotic = bot.is_robotic();
                if let Some(owner) = self.owner {
                    player_credit[i] = false;
                    if let Some(attacker) = map.bots.get_mut(owner) {
                        attacker.frags =
                            attacker
                                .frags
                                .saturating_add(if owner == i { -1 } else { 1 });
                    }
                }
                map.splatter_blood_nearby(
                    [feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5],
                    unit(sub(feet, self.origin)),
                    robotic,
                );
            }
        }
    }
}

impl LoadedMap {
    #[allow(dead_code)]
    pub(crate) fn sonic_actor_hit(
        &self,
        start: V,
        end: V,
        limit: f32,
        owner: Option<usize>,
        player: Option<V>,
    ) -> Option<V> {
        let bots = self
            .bots
            .iter()
            .enumerate()
            .filter(|(i, b)| Some(*i) != owner && b.health > 0)
            .map(|(i, b)| (i, b.feet));
        let targets = bots.chain(player.map(|feet| (usize::MAX, feet)));
        nearest_projectile_actor(start, end, limit, targets)
            .map(|(_, f)| add_scaled(start, sub(end, start), f))
    }

    pub(crate) fn sonic_actor_hit_multi(
        &self,
        start: V,
        end: V,
        limit: f32,
        owner_actor: Option<crate::engine::sim::ActorId>,
        owner_bot: Option<usize>,
        humans: &[(crate::engine::sim::PlayerId, V)],
    ) -> Option<V> {
        let bot_count = self.bots.len();
        let owner_player = match owner_actor {
            Some(crate::engine::sim::ActorId::Player(pid)) => Some(pid),
            _ => None,
        };
        let owner_bot_id = match owner_actor {
            Some(crate::engine::sim::ActorId::Bot(eid)) => Some(eid),
            _ => None,
        };
        let bots = self
            .bots
            .iter()
            .enumerate()
            .filter(|(i, b)| {
                b.health > 0
                    && if let Some(eid) = owner_bot_id {
                        b.entity_id != eid
                    } else {
                        Some(*i) != owner_bot
                    }
            })
            .map(|(i, b)| (i, b.feet));
        let targets = bots.chain(
            humans
                .iter()
                .enumerate()
                .filter(|(_, (pid, _))| Some(*pid) != owner_player)
                .map(|(hi, (_, feet))| (bot_count + hi, *feet)),
        );
        nearest_projectile_actor(start, end, limit, targets)
            .map(|(_, f)| add_scaled(start, sub(end, start), f))
    }

    pub(crate) fn sonic_sky(&self, start: V, end: V) -> bool {
        let half = super::projectile::SONIC_HALF_EXTENT;
        self.trace_box_mask(start, end, [-half; 3], [half; 3], super::projectile::PROJECTILE_MASK)
            .is_ok_and(|(hit, sky)| sky && hit.fraction < 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SonicStage::*;

    #[test]
    fn gib_event_expires_on_first_frame_past_300ms_then_cools_down() {
        let mut pool = EntitySlots::default();
        pool.time = 11.483331;
        pool.gib_event();
        for _ in 0..18 {
            pool.time += 1. / 60.;
            pool.finish_frame(pool.time, std::iter::empty());
            assert_eq!(pool.used, [1]);
        }
        pool.time += 1. / 60.;
        pool.finish_frame(pool.time, std::iter::empty());
        assert!(pool.used.is_empty());
        assert_eq!(pool.allocate(13.7), Some(2));
        assert_eq!(pool.allocate(13.81), Some(1));
    }

    #[test]
    fn sonic_live_slot_reuse_skips_only_the_already_visited_frame() {
        let rules = WeaponRulesOverrides { sonic_prepare_buhhh_time: 0., ..Default::default() };
        let mut pool = EntitySlots::default();
        let first = pool.allocate(1.1).unwrap();
        let mut immediate = SonicCloud::spawn(&mut pool, first, 1.2, [0.; 3], None, &rules).unwrap();
        assert!(immediate.slot > first);
        assert_eq!(immediate.step(1.2, 0.05, 2.), Some((Damage, 1.2, 0.05)));
        pool.finish_frame(1.25, [immediate.slot].into_iter());
        // Exactly two seconds is still ineligible. During flight the
        // original projectile's slot becomes available below the new one.
        let second = pool.allocate(3.25).unwrap();
        assert!(second > immediate.slot);
        let mut deferred = SonicCloud::spawn(&mut pool, second, 3.3, [0.; 3], None, &rules).unwrap();
        assert_eq!(deferred.slot, first);
        assert_eq!(deferred.step(3.3, 0.05, 2.), None);
        let (stage, time, elapsed) = deferred.step(3.35, 0.05, 2.).unwrap();
        assert_eq!(stage, Damage);
        // The next frame straddles the deadline by a rounding residual,
        // as in Enter's 120 Hz deferred capture.
        assert_eq!(deferred.clock.unwrap().0, 3.3_f32 + 0.05);
        assert_eq!(time, 3.3);
        assert!(elapsed > 0. && elapsed < 1e-6);
    }

    #[test]
    fn sonic_thinks_reschedule_from_actual_frame() {
        assert_eq!(Projectile::initial_lifetime(8), 60.);
        let mut cloud = SonicCloud::new([0.; 3], None, &Default::default());
        assert_eq!(cloud.step(0., 0., 0.35), None);
        assert_eq!(cloud.step(0.7, 0.7, 0.35), None);
        let (stage, time, dt) = cloud.step(1.01, 0.31, 0.35).unwrap();
        assert_eq!((stage, time), (Damage, 1.));
        assert!((dt - 0.30).abs() < 1e-6);
        for stage in [Burst, Wait, Wind, Wind, Remove] {
            let (actual, _, dt) = cloud.step(0., 0.1, 0.35).unwrap();
            assert_eq!(actual, stage);
            assert!((dt - 0.09).abs() < 1e-6);
        }
    }

    #[test]
    fn sonic_enclosure_and_occlusion() {
        let mut c = SonicCloud::new([0.; 3], None, &Default::default());
        let mut count = 0;
        c.prepare(|end| {
            assert!((len3(end) - 1024.).abs() < 0.001);
            count += 1;
            if count == 1 {
                Some((0.0625, [0., 0., -1.]))
            } else {
                None
            }
        });
        assert_eq!(count, 26);
        assert_eq!(c.damage, 35.);
        assert_eq!(c.radius, 256. * 1.75_f32.sqrt());
        assert_eq!(c.lobes.len(), 1);
        let l = &c.lobes[0];
        assert_eq!(l.hit, [0., 0., 64.]);
        let p = [0., 0., 32.];
        assert_eq!(c.sample(p, false, |_, _| false).0, 0.);
        let reflection = c.sample(p, false, |a, _| a == l.hit).0;
        assert!((reflection - l.energy * (1. - 32. / l.radius)).abs() < 0.0001);
        assert_eq!(c.sample(p, true, |_, _| true).1, [0.; 3]); // opposing lobe, inside dead zone
        assert!(c.sample(p, true, |a, _| a == l.hit).1[2] > 0.);
        assert_eq!(
            c.sample([128., 0., 0.], false, |a, _| a == c.origin).0,
            c.damage * (1. - 128. / c.radius)
        );
    }

    #[test]
    fn sonic_distant_lobe_still_weights_direct_damage() {
        let mut c = SonicCloud::new([0.; 3], None, &Default::default());
        c.lobes.push(Lobe {
            hit: [0., 0., 32.],
            normal: [0., 0., -1.],
            fraction: 32. / c.length,
            radius: 8.,
            energy: 2.,
        });
        // Alignment squared = 1/2. Fraction is below both thresholds,
        // so this ray only adds to the denominator.
        let point = [100., 0., 100.];
        let direct = c.damage * (1. - len3(point) / c.radius);
        let (actual, _) = c.sample(point, false, |a, _| a == c.origin);
        assert!((actual - direct / 1.5_f32.sqrt()).abs() < 1e-5);
    }

    #[test]
    fn sonic_wind_projection_and_cloud_distance() {
        let r = WeaponRulesOverrides {
            sonic_gamma_of_wind: 0.75,
            sonic_max_wind_speed: 100.,
            sonic_cloud_radius: 150.,
            sonic_cloud_max_damage: 120.,
            ..Default::default()
        };
        let mut c = SonicCloud::new([0.; 3], None, &r);
        c.age = 1.;
        let wind = |d, ground| c.wind([400., 0., 0.], d, [20., 70., 0.], ground, 800., 0.05, &r);
        let (v, damage) = wind(75., false);
        assert_eq!(damage, 3.);
        assert_eq!(wind(0., false).1, 0.);
        assert_eq!(wind(150., false).1, 0.);
        assert_eq!(v[1], 0.);
        assert_eq!(v[2], 40.);
        let x = -(1.0_f32 - 0.999).ln() * 0.05;
        assert!((v[0] - 80. * (1. - 1. / (1. + x + x * x * x))).abs() < 0.001);
        assert_eq!(wind(75., true).0[0], v[0] * 0.5);
        assert_eq!(c.sample([128., 0., 0.], true, |_, _| true).1, [0.; 3]);
        assert_eq!(
            c.sample([192., 0., 0.], true, |_, _| true).1,
            [-90., 0., 0.]
        );
    }

    #[test]
    fn sonic_shipped_profiles_and_grounded_burst() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let data = std::path::Path::new(&dir);
        let script = std::fs::read(data.join("Scripts/DMRules.scr")).unwrap();
        let mut map =
            super::super::load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
        map.spawn_bot_previews(data, &entries, false, |_| None);
        for (profile, damage) in [("Arcade", 60.), ("Tactical", 70.)] {
            let r = parse_weapon_rules_from_script(&script, profile);
            assert_eq!(r.sonic_damage, damage);
            assert_eq!(r.sonic_shot_size, 100);
            let feet = map.spawn_pos;
            let mut c = SonicCloud::new([feet[0], feet[1], feet[2] + 32.], None, &r);
            assert_eq!(c.step(0., 0., 3.).unwrap().0, Damage);
            c.trace(&map);
            assert!(c.damage > damage && c.radius > 256.);
            let bot = &mut map.bots[0];
            bot.feet = feet;
            bot.velocity = [0.; 3];
            bot.on_ground = false;
            bot.health = 1000;
            bot.armor = 0;
            bot.knockback_time = 0.;
            c.bots(&mut map, Damage, 0.05, &r, &mut [true]);
            assert!(map.bots[0].health < 1000);
            assert!((0.05..=0.2).contains(&map.bots[0].knockback_time));
            map.bots[0].knockback_time = 0.012;
            c.bots(&mut map, Burst, 0.05, &r, &mut [true]);
            assert_eq!(map.bots[0].velocity, [0.; 3]);
            map.bots[0].on_ground = true;
            c.bots(&mut map, Burst, 0.05, &r, &mut [true]);
            let up = (c.damage * (1. - 1024. / c.radius.powi(2))).min(r.sonic_max_quake_amplitude);
            assert_eq!(map.bots[0].velocity, [0., 0., up]);
            assert!(map.bots[0].on_ground);
            assert_eq!(c.quake([feet[0] + 40., feet[1], feet[2]], &r)[0], 0.);
            let mut credit = [true];
            let before = map.bots[0].frags;
            map.bots[0].health = 1;
            c.owner = Some(0);
            c.bots(&mut map, Damage, 0.05, &r, &mut credit);
            assert_eq!(map.bots[0].knockback_time, 0.012);
            assert!(map.bots[0].health <= 0);
            assert_eq!(map.bots[0].frags, before - 1);
            assert!(!credit[0]);
        }
    }
}
