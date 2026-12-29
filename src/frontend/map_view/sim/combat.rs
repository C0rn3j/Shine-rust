//! Hitscan, blaster, splash damage, domination ticks, and crosshair bot queries.

use super::*;
use super::super::types::*;
use super::super::*;

impl LoadedMap {
    /// Approximate bot/player hitscan collision, including BSP occlusion.
    pub fn damage_bot_ray(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32) -> Option<[f32; 3]> {
        self.damage_bot_ray_kind(start, dir, max, damage).map(|(p, _)| p)
    }

    /// Trace line-of-sight for radius damage matching `CheckDamageTraceToEntity` (`0x101129d0`):
    /// tests the center ray first, then 5 offset rays (`fwd*18`, `+/-right*18`, `+/-up*18` toward
    /// target points shifted by `0.25 * diag`).
    pub(in crate::frontend::map_view) fn check_damage_trace_to_actor(&self, origin: [f32; 3], mins: [f32; 3], maxs: [f32; 3]) -> bool {
        let center: [f32; 3] = std::array::from_fn(|i| (mins[i] + maxs[i]) * 0.5);
        let clear = |a: [f32; 3], b: [f32; 3]| {
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist <= 1e-4 {
                true
            } else {
                self.trace_ray(a, [d[0] / dist, d[1] / dist, d[2] / dist], dist).is_none()
            }
        };
        if clear(origin, center) {
            return true;
        }
        let delta = [center[0] - origin[0], center[1] - origin[1], center[2] - origin[2]];
        let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if dist <= 1e-4 {
            return true;
        }
        let fwd = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
        let ref_up = if fwd[2].abs() < 0.99 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let right = normalize3_or(cross3(fwd, ref_up), [1.0, 0.0, 0.0]);
        let up = cross3(right, fwd);
        let ext = [maxs[0] - mins[0], maxs[1] - mins[1], maxs[2] - mins[2]];
        let offset = (ext[0] * ext[0] + ext[1] * ext[1] + ext[2] * ext[2]).sqrt() * 0.25;
        let probes: [([f32; 3], f32); 5] = [
            (fwd, -offset),
            (right, offset),
            (right.map(|v| -v), offset),
            (up, offset),
            (up.map(|v| -v), offset),
        ];
        probes.into_iter().any(|(axis, target_scale)| {
            let s = [origin[0] + axis[0] * 18.0, origin[1] + axis[1] * 18.0, origin[2] + axis[2] * 18.0];
            let t = [center[0] + axis[0] * target_scale, center[1] + axis[1] * target_scale, center[2] + axis[2] * target_scale];
            clear(s, t)
        })
    }

    /// Unified closest-hit hitscan trace matching `ServerFireHitscanAndSpawnImpact` (`0x1011b060`).
    /// Picks the nearest hit among world geometry, alive/non-gibbed bots, intact corpses, unbroken
    /// `func_breakable` brushes, and shootable `func_button`s, then applies lead-weapon distance
    /// falloff (`w_max_lead_dist`, `w_lead_dist_factor`) to damage and knockback.
    pub fn apply_hitscan_ray_weapon(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        base_damage: i32,
        base_kick: i32,
        weapon_idx: usize,
        rules: &WeaponRulesOverrides,
    ) -> Option<HitscanHit> {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len < 1e-6 || !max_dist.is_finite() || max_dist <= 0.0 || base_damage < 0 {
            return None;
        }
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let wall_pos = self.trace_ray(start, ndir, max_dist);
        let wall_dist = wall_pos
            .map(|p| ((p[0] - start[0]).powi(2) + (p[1] - start[1]).powi(2) + (p[2] - start[2]).powi(2)).sqrt())
            .unwrap_or(max_dist);

        enum HitTarget {
            World([f32; 3]),
            Bot(usize),
            Corpse(usize),
            Breakable(usize, [f32; 3]),
            Button(usize, [f32; 3]),
        }

        let mut best: Option<(f32, HitTarget)> = wall_pos.map(|p| (wall_dist, HitTarget::World(p)));
        let update_best = |best: &mut Option<(f32, HitTarget)>, dist: f32, target: HitTarget| {
            if best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
                *best = Some((dist, target));
            }
        };

        for (i, bot) in self.bots.iter().enumerate() {
            if bot.health > 0 || !bot.gibbed {
                if let Some(d) = player_ray_distance(start, ndir, bot.feet, wall_dist) {
                    update_best(&mut best, d, HitTarget::Bot(i));
                }
            }
        }
        for (i, corpse) in self.player_corpses.iter().enumerate() {
            if corpse.health > 0 {
                if let Some(d) = player_ray_distance(start, ndir, corpse.feet, wall_dist) {
                    update_best(&mut best, d, HitTarget::Corpse(i));
                }
            }
        }
        if let Some((idx, d, pos)) = self.trace_breakable_ray(start, ndir, wall_dist) {
            update_best(&mut best, d, HitTarget::Breakable(idx, pos));
        }
        if let Some((idx, d, pos)) = self.trace_button_ray(start, ndir, wall_dist) {
            update_best(&mut best, d, HitTarget::Button(idx, pos));
        }

        let (dist, target) = best?;
        let (dmg, kick) = hitscan_damage_and_knockback(weapon_idx, dist, base_damage, base_kick, rules);
        let eff_dmg = if dmg == 0 { 0.1 } else { dmg as f32 };
        let hit_pos = [start[0] + ndir[0] * dist, start[1] + ndir[1] * dist, start[2] + ndir[2] * dist];
        match target {
            HitTarget::World(p) => Some(HitscanHit {
                pos: p,
                blood: false,
                oil: false,
                hit_actor: false,
                broke_now: false,
                hit_unbroken_breakable: false,
            }),
            HitTarget::Bot(index) => {
                let robotic = self.apply_bot_ray_damage(index, hit_pos, ndir, dmg, kick, Some(rules));
                Some(HitscanHit {
                    pos: hit_pos,
                    blood: !robotic,
                    oil: robotic,
                    hit_actor: true,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
            HitTarget::Corpse(index) => {
                let (is_robot, gibbed) = self.apply_corpse_ray_damage(index, hit_pos, ndir, dmg.max(1));
                Some(HitscanHit {
                    pos: hit_pos,
                    blood: gibbed && !is_robot,
                    oil: gibbed && is_robot,
                    hit_actor: true,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
            HitTarget::Breakable(idx, pos) => {
                let broke_now = self.apply_breakable_damage(idx, pos, ndir, eff_dmg);
                Some(HitscanHit {
                    pos,
                    blood: false,
                    oil: false,
                    hit_actor: false,
                    broke_now,
                    hit_unbroken_breakable: !broke_now,
                })
            }
            HitTarget::Button(idx, pos) => {
                self.apply_button_damage(idx, eff_dmg);
                Some(HitscanHit {
                    pos,
                    blood: false,
                    oil: false,
                    hit_actor: false,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
        }
    }

    fn apply_bot_ray_damage(
        &mut self,
        index: usize,
        hit_pos: [f32; 3],
        dir: [f32; 3],
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
    ) -> bool {
        let robotic = self.bots[index].is_robotic();
        let bot = &mut self.bots[index];
        let was_alive = bot.health > 0;
        if knockback > 0 {
            let kb_factor = rules.map_or(1.0, |r| r.tct_knockback_factor);
            let scale = (kb_factor * knockback as f32 * 500.0) / 200.0;
            bot.velocity[0] += dir[0] * scale;
            bot.velocity[1] += dir[1] * scale;
            bot.velocity[2] += dir[2] * scale;
        }
        if let Some(rules) = rules {
            let scaled_damage = if bot.boomer_timer > 0.0 { damage * 2 } else { damage };
            let view_height = if bot.crouching { 24.0 } else { PLAYER_EYE_HEIGHT };
            let body_group = hit_group_for_bot_hit(hit_pos, bot.feet, bot.yaw, view_height);
            let (loc, mult) = if rules.tactical_mode {
                tactical_hit_location_and_multiplier(hit_pos[2], bot.feet[2], view_height)
            } else {
                (0, 1.0)
            };
            let absorbed = apply_armor_absorption(scaled_damage, &mut bot.armor, rules.tactical_mode, loc);
            let take = (scaled_damage - absorbed).max(0);
            if take > 0 {
                // OG ApplyEntityDamageAndKnockback (0x101137ad): post-armor, pre-hitloc-multiplier.
                bot.add_body_damage(take as f32, Some(body_group));
            }
            let final_damage = if rules.tactical_mode {
                if !robotic && take > 0 {
                    let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    let max_bleed = rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                    bot.hit_location_damage[loc] = (f32::from(bot.hit_location_damage[loc]) + take as f32).min(max_dmg) as i16;
                    bot.hit_location_bleed[loc] = (f32::from(bot.hit_location_bleed[loc]) + take as f32).min(max_bleed) as i8;
                }
                if take > 0 {
                    ((take as f32) * mult).round().max(1.0) as i32
                } else {
                    0
                }
            } else {
                take
            };
            bot.apply_raw_health_damage(final_damage);
        } else {
            bot.apply_combat_damage(damage);
        }
        if was_alive && bot.health == 0 {
            bot.respawn_timer = BOT_RESPAWN_DELAY;
            bot.deaths = bot.deaths.saturating_add(1);
            self.splatter_blood_nearby(hit_pos, dir, robotic);
        } else if !was_alive && bot.gibbed_now {
            self.splatter_blood_nearby(hit_pos, dir, robotic);
        }
        robotic
    }

    pub fn damage_bot_ray_kind(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_kind_ignoring(start, dir, max, damage, None)
    }

    pub fn damage_bot_ray_kind_ignoring(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        ignore_bot: Option<usize>,
    ) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_tactical_ignoring(start, dir, max, damage, 0, None, ignore_bot)
    }

    pub fn damage_bot_ray_knockback(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32, knockback: i32) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_tactical(start, dir, max, damage, knockback, None)
    }

    pub fn damage_bot_ray_tactical(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
    ) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_tactical_ignoring(start, dir, max, damage, knockback, rules, None)
    }

    /// Hitscan against both bots (alive or dead non-gibbed) and `bodyque` corpses,
    /// picking the closest hit along the ray like `ServerTraceBoxWorldAndObjects`.
    /// Returns `(hit_pos, blood, oil)`.
    /// Per `ServerFireHitscanAndSpawnImpact` (`0x1011b060`), `bodyque` corpses have
    /// `pPlayer_state == NULL`, so per-bullet blood/oil only emits when the corpse gibs.
    pub fn damage_bot_or_corpse_ray_tactical(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
    ) -> Option<([f32; 3], bool, bool)> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 || damage <= 0 { return None; }
        let ndir = dir.map(|x| x / length);
        let wall = self.trace_ray(start, ndir, max).map(|p| {
            (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt()
        }).unwrap_or(max);
        let bot_dist = self.bots.iter()
            .filter(|b| b.health > 0 || !b.gibbed)
            .filter_map(|b| player_ray_distance(start, ndir, b.feet, wall))
            .min_by(f32::total_cmp);
        let corpse_dist = self.player_corpses.iter()
            .filter(|c| c.health > 0)
            .filter_map(|c| player_ray_distance(start, ndir, c.feet, wall))
            .min_by(f32::total_cmp);
        let hit_corpse_first = match (bot_dist, corpse_dist) {
            (Some(bd), Some(cd)) => cd < bd,
            (None, Some(_)) => true,
            _ => false,
        };
        if hit_corpse_first {
            let (hit, is_robot, gibbed) = self.damage_player_corpses_ray_ex(start, dir, max, damage)?;
            let blood = gibbed && !is_robot;
            let oil = gibbed && is_robot;
            Some((hit, blood, oil))
        } else {
            self.damage_bot_ray_tactical(start, dir, max, damage, knockback, rules)
                .map(|(hit, robotic)| (hit, !robotic, robotic))
        }
    }

    fn damage_bot_ray_tactical_ignoring(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
        ignore_bot: Option<usize>,
    ) -> Option<([f32; 3], bool)> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 || damage <= 0 { return None; }
        let dir = dir.map(|x| x / length);
        let wall = self.trace_ray(start, dir, max).map(|p| {
            (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt()
        }).unwrap_or(max);
        let hit = self.bots.iter().enumerate()
            .filter(|(i, b)| (b.health > 0 || !b.gibbed) && Some(*i) != ignore_bot)
            .filter_map(|(i, b)| player_ray_distance(start, dir, b.feet, wall).map(|d| (i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let (index, distance) = hit?;
        let hit_pos = std::array::from_fn(|i| start[i] + dir[i] * distance);
        let robotic = self.apply_bot_ray_damage(index, hit_pos, dir, damage, knockback, rules);
        Some((hit_pos, robotic))
    }

    /// HyperBlaster's Arcade-sized box against approximate standing bot bounds.
    /// The caller supplies the first world hit fraction; ties favor the world.
    pub fn damage_bot_blaster(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32) -> Option<[f32; 3]>
    {
        self.damage_bot_blaster_kind(start, end, wall_fraction, damage).map(|(p, _)| p)
    }

    pub fn damage_bot_blaster_kind(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32) -> Option<([f32; 3], bool)>
    {
        self.damage_bot_blaster_kind_ignoring(start, end, wall_fraction, damage, None)
    }

    /// Mirrors `SpawnOwnedProjectileEntity` (`0x1011c3c0`): skip `ignore_bot` (`pOwner`).
    pub fn damage_bot_blaster_kind_ignoring(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32, ignore_bot: Option<usize>) -> Option<([f32; 3], bool)>
    {
        if damage <= 0 { return None; }
        let (index, fraction) = nearest_projectile_actor(start, end, wall_fraction,
            self.bots.iter().enumerate().filter(|(i, b)| (b.health > 0 || !b.gibbed) && Some(*i) != ignore_bot).map(|(i, b)| (i, b.feet)))?;
        let robotic = self.bots[index].is_robotic();
        let bot = &mut self.bots[index];
        let was_alive = bot.health > 0;
        bot.apply_combat_damage(damage);
        let hit_pos = std::array::from_fn(|i| start[i] + (end[i] - start[i]) * fraction);
        let dir = std::array::from_fn(|i| end[i] - start[i]);
        let died = was_alive && bot.health == 0;
        if died { bot.respawn_timer = BOT_RESPAWN_DELAY; bot.deaths = bot.deaths.saturating_add(1); }
        if died || (!was_alive && bot.gibbed_now) {
            self.splatter_blood_nearby(hit_pos, dir, robotic);
        }
        Some((hit_pos, robotic))
    }

    /// Approximate explosive falloff; walls block damage to bot centers.
    pub fn damage_bots_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        self.damage_bots_splash_with_rules(origin, radius, damage, None, &WeaponRulesOverrides::default());
    }

    /// Explosive splash damage and knockback matching `ApplyRadiusDamageToEntities` (`0x10113e50`).
    /// Returns `(attacker_bot, victim_bot)` pairs for bot-vs-bot kills.
    /// Compute explosion radius damage and knockback for the local player matching
    /// `ApplyRadiusDamageToEntities` (`0x10113e50`), `CheckDamageTraceToEntity` (`0x101129d0`),
    /// and `ApplyEntityDamageAndKnockback` (`0x101131e0`).
    /// Returns `(truncated_damage, velocity_delta)` if the player is in range with clear LOS.
    pub fn player_splash_damage_and_knockback(
        &self,
        origin: [f32; 3],
        radius: f32,
        damage: i32,
        player_feet: [f32; 3],
        is_self: bool,
        player_boomer: bool,
        rules: &WeaponRulesOverrides,
    ) -> Option<(i32, [f32; 3], f32)> {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 {
            return None;
        }
        let rad_sq = radius * radius;
        let mins = [player_feet[0] - 16.0, player_feet[1] - 16.0, player_feet[2]];
        let maxs = [player_feet[0] + 16.0, player_feet[1] + 16.0, player_feet[2] + PLAYER_HEIGHT];
        let (_, dist_sq) = aabb_closest_point_dist_sq(origin, mins, maxs);
        if !dist_sq.is_finite() || dist_sq >= rad_sq {
            return None;
        }
        let mut raw = (rad_sq - dist_sq) / rad_sq * damage as f32;
        if is_self {
            raw *= rules.tct_self_radius_damage_factor;
        }
        if player_boomer && !is_self {
            raw *= 2.0;
        }
        if raw <= 0.0 {
            return None;
        }
        if !self.check_damage_trace_to_actor(origin, mins, maxs) {
            return None;
        }
        // 10114041 forms the impulse from the explosion to the entity
        // origin (feet). The bounds are used only for falloff and sight.
        let delta: [f32; 3] = std::array::from_fn(|i| player_feet[i] - origin[i]);
        let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
        let dir = if distance > 1e-4 {
            delta.map(|v| v / distance)
        } else {
            [0.0; 3]
        };
        let push_scale = if is_self && !rules.tactical_mode { 1600.0 } else { 500.0 };
        // 1011407a truncates the impulse independently from the damage.
        // RespawnClientEntity initializes mass to 100.
        let kick = (raw * rules.tct_buhhh_kick_factor).trunc();
        let accel = (rules.tct_knockback_factor * kick * push_scale) / 100.0;
        let duration = if kick > 0. { (kick * 2.).clamp(50., 200.) * 0.001 } else { 0. };
        Some((raw as i32, dir.map(|v| v * accel), duration))
    }

    pub fn damage_bots_splash_with_rules(
        &mut self,
        origin: [f32; 3],
        radius: f32,
        damage: i32,
        attacker_bot: Option<usize>,
        rules: &WeaponRulesOverrides,
    ) -> Vec<(usize, usize)> {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 { return Vec::new(); }
        let hits: Vec<_> = self.bots.iter().enumerate().filter(|(_, b)| b.health > 0 || !b.gibbed)
            .filter_map(|(index, bot)| {
                let (amount, impulse, duration) = self.player_splash_damage_and_knockback(
                    origin, radius, damage, bot.feet, attacker_bot == Some(index),
                    bot.boomer_timer > 0.0, rules,
                )?;
                Some((index, amount, impulse, duration))
            }).collect();
        let mut splatters = Vec::new();
        let mut bot_kills = Vec::new();
        for (index, amount, impulse, duration) in hits {
            let robotic = self.bots[index].is_robotic();
            let bot = &mut self.bots[index];
            if bot.knockback_time == 0. { bot.knockback_time = duration; }
            for (v, dv) in bot.velocity.iter_mut().zip(impulse) { *v += dv; }
            if impulse[2] > 50.0 {
                bot.on_ground = false;
            }
            let was_alive = bot.health > 0;
            let absorbed = apply_armor_absorption(amount, &mut bot.armor, rules.tactical_mode, 0);
            let take = (amount - absorbed).max(0);
            bot.add_body_damage(take as f32, None);
            bot.apply_raw_health_damage(take);
            if was_alive && bot.health == 0 {
                bot.respawn_timer = BOT_RESPAWN_DELAY;
                bot.deaths = bot.deaths.saturating_add(1);
                if let Some(att) = attacker_bot {
                    if att == index {
                        bot.frags = bot.frags.saturating_sub(1);
                    }
                    bot_kills.push((att, index));
                }
                splatters.push((bot.feet, normalize3_or(impulse, [0., 0., 1.]), robotic));
            } else if !was_alive && bot.gibbed_now {
                splatters.push((bot.feet, normalize3_or(impulse, [0., 0., 1.]), robotic));
            }
        }
        for &(att, victim) in &bot_kills {
            if att != victim {
                self.bots[att].frags = self.bots[att].frags.saturating_add(1);
            }
        }
        for (feet, dir, robotic) in splatters {
            self.splatter_blood_nearby([feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5], dir, robotic);
        }
        bot_kills
    }

    /// Domination control-point capture & scoring (`TeamControlPointHandleTouch` `0x1006bc80`,
    /// `TeamControlPointThink` `0x10007910`).
    /// Returns `true` if any point changed team ownership this step.
    /// Result of a multi-player closest-hit hitscan trace.
    pub fn apply_hitscan_ray_weapon_multi(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        base_damage: i32,
        base_kick: i32,
        weapon_idx: usize,
        rules: &WeaponRulesOverrides,
        shooter: Option<crate::engine::sim::PlayerId>,
        players: &[(crate::engine::sim::PlayerId, [f32; 3])],
    ) -> Option<MultiHitscanHit> {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !len.is_finite() || len < 1e-6 || !max_dist.is_finite() || max_dist <= 0.0 || base_damage < 0 {
            return None;
        }
        let ndir = [dir[0] / len, dir[1] / len, dir[2] / len];
        let wall_pos = self.trace_ray(start, ndir, max_dist);
        let wall_dist = wall_pos
            .map(|p| ((p[0] - start[0]).powi(2) + (p[1] - start[1]).powi(2) + (p[2] - start[2]).powi(2)).sqrt())
            .unwrap_or(max_dist);

        enum HitTarget {
            World([f32; 3]),
            Player(crate::engine::sim::PlayerId),
            Bot(usize),
            Corpse(usize),
            Breakable(usize, [f32; 3]),
            Button(usize, [f32; 3]),
        }

        let mut best: Option<(f32, HitTarget)> = wall_pos.map(|p| (wall_dist, HitTarget::World(p)));
        let update_best = |best: &mut Option<(f32, HitTarget)>, dist: f32, target: HitTarget| {
            if best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
                *best = Some((dist, target));
            }
        };

        for &(pid, feet) in players {
            if Some(pid) == shooter {
                continue;
            }
            if let Some(d) = player_ray_distance(start, ndir, feet, wall_dist) {
                update_best(&mut best, d, HitTarget::Player(pid));
            }
        }
        for (i, bot) in self.bots.iter().enumerate() {
            if bot.health > 0 || !bot.gibbed {
                if let Some(d) = player_ray_distance(start, ndir, bot.feet, wall_dist) {
                    update_best(&mut best, d, HitTarget::Bot(i));
                }
            }
        }
        for (i, corpse) in self.player_corpses.iter().enumerate() {
            if corpse.health > 0 {
                if let Some(d) = player_ray_distance(start, ndir, corpse.feet, wall_dist) {
                    update_best(&mut best, d, HitTarget::Corpse(i));
                }
            }
        }
        if let Some((idx, d, pos)) = self.trace_breakable_ray(start, ndir, wall_dist) {
            update_best(&mut best, d, HitTarget::Breakable(idx, pos));
        }
        if let Some((idx, d, pos)) = self.trace_button_ray(start, ndir, wall_dist) {
            update_best(&mut best, d, HitTarget::Button(idx, pos));
        }

        let (dist, target) = best?;
        let (dmg, kick) = hitscan_damage_and_knockback(weapon_idx, dist, base_damage, base_kick, rules);
        let eff_dmg = if dmg == 0 { 0.1 } else { dmg as f32 };
        let hit_pos = [start[0] + ndir[0] * dist, start[1] + ndir[1] * dist, start[2] + ndir[2] * dist];
        Some(match target {
            HitTarget::World(p) => MultiHitscanHit::World(HitscanHit {
                pos: p,
                blood: false,
                oil: false,
                hit_actor: false,
                broke_now: false,
                hit_unbroken_breakable: false,
            }),
            HitTarget::Player(target_id) => MultiHitscanHit::Player {
                target: target_id,
                damage: dmg,
                kick,
                hit_pos,
                hit_normal: [-ndir[0], -ndir[1], -ndir[2]],
            },
            HitTarget::Bot(index) => {
                let robotic = self.apply_bot_ray_damage(index, hit_pos, ndir, dmg, kick, Some(rules));
                MultiHitscanHit::World(HitscanHit {
                    pos: hit_pos,
                    blood: !robotic,
                    oil: robotic,
                    hit_actor: true,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
            HitTarget::Corpse(index) => {
                let (is_robot, gibbed) = self.apply_corpse_ray_damage(index, hit_pos, ndir, dmg.max(1));
                MultiHitscanHit::World(HitscanHit {
                    pos: hit_pos,
                    blood: gibbed && !is_robot,
                    oil: gibbed && is_robot,
                    hit_actor: true,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
            HitTarget::Breakable(idx, pos) => {
                let broke_now = self.apply_breakable_damage(idx, pos, ndir, eff_dmg);
                MultiHitscanHit::World(HitscanHit {
                    pos,
                    blood: false,
                    oil: false,
                    hit_actor: false,
                    broke_now,
                    hit_unbroken_breakable: !broke_now,
                })
            }
            HitTarget::Button(idx, pos) => {
                self.apply_button_damage(idx, eff_dmg);
                MultiHitscanHit::World(HitscanHit {
                    pos,
                    blood: false,
                    oil: false,
                    hit_actor: false,
                    broke_now: false,
                    hit_unbroken_breakable: false,
                })
            }
        })
    }

    pub fn step_domination(&mut self, player_feet: [f32; 3], player_alive: bool, dt: f32) -> bool {
        let players = if player_alive { vec![(player_feet, 1u8)] } else { Vec::new() };
        self.step_domination_multi(&players, dt)
    }

    /// Multi-player Domination control-point capture & scoring across living `(feet, team)` humans
    /// (team `1` = Blue, `2` = Red) and living bots.
    pub fn step_domination_multi(&mut self, players: &[([f32; 3], u8)], dt: f32) -> bool {
        let mut captured_now = false;
        for i in 0..self.dom_points.len() {
            let pt = self.dom_points[i];
            let (mins, maxs) = self.dom_mark_models.get(pt.owner_team as usize)
                .and_then(Option::as_ref).or(self.dom_mark_models[0].as_ref())
                .map(|model| model.mesh.render_bounds())
                .unwrap_or(([-16.0; 3], [16.0; 3]));
            let min = std::array::from_fn(|axis| pt.origin[axis] + mins[axis]);
            let max = std::array::from_fn(|axis| pt.origin[axis] + maxs[axis]);
            let toucher_team = players
                .iter()
                .find(|(feet, _)| self.player_overlaps(*feet, min, max))
                .map(|&(_, team)| team)
                .or_else(|| {
                    self.bots
                        .iter()
                        .find(|bot| bot.health > 0 && self.player_overlaps(bot.feet, min, max))
                        .map(|bot| if bot.roster.option(b"t") == Some(b"2") { 2 } else { 1 })
                });
            if let Some(team) = toucher_team && pt.owner_team != team {
                self.dom_points[i].owner_team = team;
                captured_now = true;
            }
        }
        self.dom_clock.step(dt, &self.dom_points, &mut self.dom_scores);
        captured_now
    }

    /// Raycast against living bots for `ClientDrawTargetPlayerNames` (`0x10022140`).
    pub fn aimed_bot_index(&self, cam_pos: [f32; 3], cam_forward: [f32; 3]) -> Option<(usize, &[u8], u8, i32)> {
        let max_dist = self.trace_ray(cam_pos, cam_forward, 8192.0)
            .map(|hit| ((hit[0] - cam_pos[0]).powi(2) + (hit[1] - cam_pos[1]).powi(2) + (hit[2] - cam_pos[2]).powi(2)).sqrt())
            .unwrap_or(8192.0);
        let mut best: Option<(f32, usize, &[u8], u8, i32)> = None;
        for (idx, bot) in self.bots.iter().enumerate() {
            if bot.health <= 0 { continue; }
            let bmin = [bot.feet[0] - 16.0, bot.feet[1] - 16.0, bot.feet[2]];
            let bmax = [bot.feet[0] + 16.0, bot.feet[1] + 16.0, bot.feet[2] + PLAYER_HEIGHT];
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                let d = cam_forward[axis];
                if d.abs() < 1e-6 {
                    if cam_pos[axis] < bmin[axis] || cam_pos[axis] > bmax[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / d;
                    let mut t1 = (bmin[axis] - cam_pos[axis]) * inv;
                    let mut t2 = (bmax[axis] - cam_pos[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax { hit = false; break; }
                }
            }
            if hit && tmin > 0.0 && best.is_none_or(|(bt, _, _, _, _)| tmin < bt) {
                let team = if bot.roster.option(b"t") == Some(b"2") { 2 } else { 1 };
                best = Some((tmin, idx, bot.roster.logic.as_slice(), team, bot.health));
            }
        }
        best.map(|(_, idx, name, team, health)| (idx, name, team, health))
    }
}
