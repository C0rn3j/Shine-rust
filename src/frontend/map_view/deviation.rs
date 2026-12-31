//! Bot movement overrides. Keep the underlying objective and aim intact.
use super::MapWorld;
use super::types::*;
use std::array::from_fn;

const TICK: f32 = 0.1;
const STEPS: usize = 20;
type Point = [f32; 3];
type Dir = [f32; 2];

#[derive(Default)]
pub(super) struct DeviationState {
    remaining: f32,
    elapsed: f32,
    last_choice: usize,
    consecutive_stop_count: u32,
    rng: u32,
    pub(super) held: Option<Dir>,
    prefer_left: bool,
    /// Per-attacker timestamps mirroring `C_EnemyState` slots `8` (target) and `0xd` (last attack time).
    attacked_by: Vec<(usize, f32)>,
}

impl DeviationState {
    /// Reactive wake-up mirroring `GL/RL/OTHER_Deviation_EventEntry` (`0x100a8f20`/`0x100abfd0`/`0x100add90`).
    pub(super) fn notify_threat_event(&mut self) {
        self.remaining = self.remaining.min(0.05);
    }

    pub(super) fn record_attacked_by(&mut self, attacker: usize, now_sec: f32) {
        if let Some((_, ts)) = self.attacked_by.iter_mut().find(|(id, _)| *id == attacker) {
            *ts = now_sec;
        } else {
            self.attacked_by.push((attacker, now_sec));
        }
    }

    pub(super) fn is_attacked_by(&self, attacker: usize, now_sec: f32) -> bool {
        self.attacked_by
            .iter()
            .any(|&(id, t)| id == attacker && now_sec >= t && now_sec - t <= 5.0)
    }

    pub(super) fn clear_attacker(&mut self, attacker: usize) {
        self.attacked_by.retain(|&(id, _)| id != attacker);
    }

    pub(super) fn clear_all_attackers(&mut self) {
        self.attacked_by.clear();
    }

    pub(super) fn prune_expired_attackers(&mut self, now_sec: f32) {
        self.attacked_by
            .retain(|&(_, t)| now_sec >= t && now_sec - t <= 5.0);
    }
}

fn direction(x: f32, y: f32) -> Option<Dir> {
    let length = x.hypot(y);
    (length > 0.001).then(|| [x / length, y / length])
}

fn advance(p: Point, v: Point, t: f32) -> Point {
    from_fn(|i| p[i] + v[i] * t)
}

fn distance(a: Point, b: Point) -> f32 {
    len3(from_fn(|i| a[i] - b[i]))
}

// 0x100a6bf0: the first term really does cut off at 100, not 160.
fn danger(path: f32, blast: f32) -> f32 {
    let mut score = 0.0;
    if path < 100.0 {
        score += ((160.0 - path) * 0.06).powi(2);
    }
    if path < 48.0 {
        score += ((48.0 - path) * 0.5).powi(2);
    }
    if blast < 200.0 {
        score += ((200.0 - blast) * 0.07).powi(2);
    }
    score
}

pub(super) struct Threat {
    grenade: bool,
    path: [Point; STEPS + 1],
    end: f32,
    blast: Option<Point>,
    vel0: Point,
    age: f32,
}

impl MapWorld {
    // Predict once per simulation tick, shared by every bot and candidate.
    // Rockets stop at first impact; grenades can settle before their fuse expires.
    pub(super) fn predict_threats(&self, shots: &[Projectile], now_sec: f32) -> Vec<Threat> {
        shots
            .iter()
            .filter(|p| matches!(p.weapon_idx, 3 | 5) && p.ttl > 0.0)
            .filter(|p| {
                let age = (now_sec - p.spawn_time).max(0.0);
                // Unseen projectile expiry (`GL_Deviation_Think` / `RL_Deviation_Think`).
                if p.weapon_idx == 5 {
                    age < 10.0
                } else {
                    age < 3.1
                }
            })
            .map(|p| {
                let grenade = p.weapon_idx == 3;
                let age = (now_sec - p.spawn_time).max(0.0);
                let vel0 = p.vel;
                let mut path = [p.pos; STEPS + 1];
                let mut pos = p.pos;
                let mut vel = p.vel;
                let mut end = p.ttl;
                let mut blast = None;
                let mut settled = grenade
                    && vel == [0.0; 3]
                    && matches!(
                        self.trace_world_box(pos, [pos[0], pos[1], pos[2] - 1.0], [-4.0; 3], [4.0; 3]),
                        Ok(hit) if hit.start_solid || hit.fraction < 1.0
                    );
                let half = 4.0;
                for step in 1..=STEPS {
                    let time = (step - 1) as f32 * TICK;
                    let dt = (end - time).min(TICK);
                    if !settled {
                        let mut next = advance(pos, vel, dt);
                        if grenade {
                            next[2] -= 0.5 * p.gravity * dt * dt;
                            vel[2] -= p.gravity * dt;
                        }
                        if let Ok(hit) = self.trace_world_box(pos, next, [-half; 3], [half; 3])
                            && if grenade { hit.fraction < 1.0 } else { hit.start_solid || hit.fraction < 1.0 }
                        {
                            let f = if hit.start_solid { 0.0 } else { hit.fraction };
                            pos = from_fn(|i| pos[i] + (next[i] - pos[i]) * f);
                            if !grenade {
                                end = time + f * dt;
                                if !self.trace_world_sky_hit(path[step - 1], next) {
                                    blast = Some(pos);
                                }
                                path[step] = pos;
                                break;
                            }
                            vel[2] += p.gravity * dt * (1.0 - f);
                            settled = Projectile::bounce_grenade(&mut vel, hit.normal);
                            if !settled {
                                pos = advance(pos, hit.normal, 1.0);
                            }
                        } else {
                            pos = next;
                        }
                    }
                    path[step] = pos;
                    if end <= step as f32 * TICK {
                        if grenade {
                            blast = Some(pos);
                        }
                        break;
                    }
                }
                Threat {
                    grenade,
                    path,
                    end,
                    blast,
                    vel0,
                    age,
                }
            })
            .collect()
    }

    // EvaluateBotDeviationStepCost (0x100ac560). Project the raised hull and
    // check the descent separately so an open ledge cannot count as a landing.
    fn safe_deviation(&self, feet: Point, velocity: Point) -> bool {
        let raised = advance(feet, [0.0, 0.0, 18.0], 1.0);
        let arc = |t: f32| {
            let mut pos = advance(raised, velocity, t);
            pos[2] -= self.gravity * t * t * 0.5;
            pos
        };
        // Native feet start at floor level. Trace via the apex: a straight
        // chord to t=1 would cut through flat ground at normal gravity.
        let flight = (2.0 * velocity[2] / self.gravity.max(1.0)).clamp(0.1, 2.0);
        let mid = arc(flight * 0.5);
        let end = arc(flight);
        let trace = |a, b| self.trace_world_box(a, b, [-16.0, -16.0, 0.0], [16.0, 16.0, 64.0]);
        let Ok(step) = trace(raised, mid) else { return false };
        if step.start_solid || step.fraction < 1.0 {
            return false;
        }
        let Ok(descent) = trace(mid, end) else { return false };
        if descent.start_solid || descent.fraction < 0.75 {
            return false;
        }
        let below = advance(end, [0.0, 0.0, -300.0], 1.0);
        let Ok(floor) = trace(end, below) else { return false };
        if floor.start_solid || floor.fraction >= 1.0 || floor.normal[2] < 0.7 {
            return false;
        }
        let landing = from_fn(|i| end[i] + floor.fraction * (below[i] - end[i]));
        // `EvaluateBotDeviationStepCost` (`ideal_actor_callbacks.cpp:1150`): reject
        // deviation jumps whose landing drops more than 160u below takeoff origin.
        if landing[2] < feet[2] - 160.0 {
            return false;
        }
        self.safe_landing(landing)
    }

    fn safe_landing(&self, landing: Point) -> bool {
        let probe = advance(landing, [0.0, 0.0, 1.0], 1.0);
        self.check_hurt(landing).is_none()
            && self.point_contents(probe) & CONTENTS_LIQUID_MASK == 0
            && !self.bot_patrol_graph.iter().any(|wp| {
                (wp.has_trigger_hurt || wp.has_water)
                    && distance(wp.origin, landing) < wp.radius.max(32.0)
            })
    }
}

fn weighted_choice(weights: [f32; 11], sample: f32) -> usize {
    let total: f32 = weights.iter().sum();
    let mut draw = sample.min(1.0 - f32::EPSILON) * total;
    for (i, weight) in weights.into_iter().enumerate() {
        if draw < weight {
            return i;
        }
        draw -= weight;
    }
    0
}

impl MapWorld {
    pub(super) fn bot_deviation<'a>(
        &self,
        bot: &mut BotActor,
        index: usize,
        wish: Dir,
        danger: f32,
        dt: f32,
        fast_rand_idx: &mut u8,
        threats: impl FnOnce() -> &'a [Threat],
    ) -> Option<(Dir, bool)> {
        bot.deviation.elapsed += dt;
        bot.deviation.remaining -= dt;
        if bot.deviation.remaining > 0.0001 {
            // `OTHER_Deviation_Think` (`ai_other_deviation_wip.cpp:350-485`) and
            // `GL/RL_Deviation_Think` (`ideal_evasion.cpp:270-335`) only nudge
            // `velocity` and raise `actionButtons |= 0x800` on the decision tick;
            // they do not hijack `wish` during the cooldown window.
            return None;
        }
        // Keep fractional time on high-refresh displays; never catch up by
        // rolling multiple decisions on one slow frame.
        bot.deviation.remaining = (bot.deviation.remaining + TICK).clamp(0.0, TICK);
        if bot.deviation.remaining < 0.0001 {
            bot.deviation.remaining = TICK;
        }
        bot.deviation.held = None;
        let shots = threats();
        if !shots.is_empty()
            && let Some((dir, jump)) = self.projectile_dodge(bot, shots, wish)
        {
            bot.deviation.held = None;
            // `GL/RL_Deviation_Think`: invalidate stale nav path on dodge override.
            bot.active_nav_path.clear();
            bot.nav_path_cursor = 0;
            return Some((dir, jump));
        }
        if danger <= 0.0 {
            bot.deviation.remaining = 0.2;
            return None;
        }
        // `OTHER_Deviation_Think` (`0x100ac8a0`): suppress non-projectile dodge when
        // close (`<= 256u`) to the bot's active pickup item (`0.2s` sleep).
        if let Some(item_pos) = bot.active_pickup_target
            && distance(item_pos, bot.feet) <= 256.0
        {
            bot.deviation.remaining = 0.2;
            return None;
        }
        let profile = &bot.ideal_profile;
        let skill = bot
            .roster
            .option(b"s")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(0)
            .min(9) as f32;
        let nav_stuck = bot.stuck_time > 0.5;
        let state = &mut bot.deviation;
        if state.rng == 0 {
            state.rng = (index as u32 + 1).wrapping_mul(0x9e37_79b9) ^ bot.deaths;
        }
        if lcg_unit_f32(&mut state.rng) < 0.1 {
            state.prefer_left = !state.prefer_left;
        }
        let mut scale = self.gravity * 0.00125;
        if scale < 1.0 {
            scale *= scale;
        }
        let urgency = (danger * 7.0 + state.elapsed * 15.0) * scale;
        if danger <= 1.0 - skill * 0.095
            || lcg_unit_f32(&mut state.rng) * urgency
                < profile.base_skill_override.unwrap_or(9) as f32 - skill * 0.95
        {
            state.remaining = 0.2;
            return None;
        }
        if !bot.on_ground {
            state.remaining = 0.1;
            return None;
        }

        // 0x100ac8a0 switch order differs from the profile descriptor order.
        let (s, c) = bot.yaw.to_radians().sin_cos();
        let mut dirs = [[0.0; 2]; 11];
        dirs[2] = if nav_stuck {
            direction(bot.velocity[0], bot.velocity[1]).unwrap_or(wish)
        } else {
            direction(wish[0], wish[1])
                .or_else(|| direction(bot.velocity[0], bot.velocity[1]))
                .unwrap_or([0.0; 2])
        };
        dirs[7..].copy_from_slice(&[[c, s], [-c, -s], [-s, c], [s, -c]]);
        let mut weights = [
            profile.no_change_weight,
            profile.stop_weight,
            profile.trace_jump_weights[0],
            profile.stop_jump_weight,
            0.0,
            0.0,
            0.0,
            profile.jump_forward_weight * scale,
            profile.jump_backward_weight * scale,
            profile.jump_left_weight * scale,
            profile.jump_right_weight * scale,
        ];
        for (i, offset) in [-1, 1, -2].into_iter().enumerate() {
            if let Some(cursor) = bot.nav_path_cursor.checked_add_signed(offset)
                && let Some(wp) = bot.active_nav_path.get(cursor)
            {
                let x = wp[0] - bot.feet[0];
                let y = wp[1] - bot.feet[1];
                if x.hypot(y) <= 256.0
                    && let Some(dir) = direction(x, y)
                {
                    dirs[4 + i] = dir;
                    weights[4 + i] = profile.trace_jump_weights[i + 1] * if i == 0 { 1.0 } else { scale };
                }
            }
        }
        weights[9] *= if state.prefer_left { 2.0 } else { 0.5 };
        weights[10] *= if state.prefer_left { 0.5 } else { 2.0 };
        if state.last_choice != 0 {
            weights[state.last_choice] *= 0.15;
        }
        if state.last_choice == 1 {
            weights[1] *= 0.5;
        }
        if self
            .bot_patrol_graph
            .iter()
            .min_by(|a, b| {
                let da = (a.origin[0] - bot.feet[0]).powi(2)
                    + (a.origin[1] - bot.feet[1]).powi(2)
                    + (a.origin[2] - bot.feet[2]).powi(2);
                let db = (b.origin[0] - bot.feet[0]).powi(2)
                    + (b.origin[1] - bot.feet[1]).powi(2)
                    + (b.origin[2] - bot.feet[2]).powi(2);
                da.total_cmp(&db)
            })
            .is_some_and(|wp| wp.has_breakaway)
        {
            let factor = profile.breakaway_factor;
            weights[0] *= 8.0 / factor;
            weights[2] *= factor * 0.5;
            for w in &mut weights[4..7] {
                *w *= factor * 0.25;
            }
            for w in &mut weights[7..] {
                *w *= factor * 0.2;
            }
        }
        let sample = super::sim::OG_FAST_RAND_TABLE_256[*fast_rand_idx as usize];
        *fast_rand_idx = fast_rand_idx.wrapping_add(1);
        let choice = weighted_choice(weights, sample);
        state.last_choice = choice;
        state.elapsed = 0.0;
        if choice == 0 {
            return None;
        }
        let dir = dirs[choice];
        if choice == 1 || choice == 3 {
            let speed = len3(bot.velocity);
            let brake = if choice == 1 { 240.0 } else { 270.0 };
            let slowed = if speed > 0.0 {
                bot.velocity.map(|v| v * (speed - brake).max(0.0) / speed)
            } else {
                bot.velocity
            };
            // `OTHER_Deviation_Think` (`0x100ac8a0:476-502`): `choice == 3` skips
            // `safe_deviation` and keeps `0.1s` cooldown.
            bot.velocity = slowed;
            state.remaining = 0.1;
        } else {
            let speed = 300.0 * scale;
            let velocity = [dir[0] * speed, dir[1] * speed, self.movement.jump_speed];
            if dir == [0.0; 2] || !self.safe_deviation(bot.feet, velocity) {
                state.remaining = 2.0;
                return None;
            }
            bot.velocity = [velocity[0], velocity[1], 0.0];
            state.remaining = 0.3;
        }
        let jump = choice >= 2;
        state.held = None;
        Some((dir, jump))
    }
}

// Compare the closest path and explosion distances separately for each
// weapon chain (`0x100a6cc0`, `0x100a7500`, `0x100a9590`, `0x100aa230`).
// Includes `t = 0` sample and `0.025s` rocket sub-samples.
fn exposure_minima(
    threats: &[&Threat],
    feet: Point,
    velocity: Point,
    gravity: f32,
    apply_gravity: bool,
) -> [(f32, f32); 2] {
    let mut minima = [(f32::INFINITY, f32::INFINITY); 2];
    let center = |t: f32| {
        let mut p = advance(feet, velocity, t);
        if apply_gravity {
            p[2] = (p[2] - 0.5 * gravity * t * t).max(feet[2]) + 40.0;
        } else {
            p[2] += 40.0;
        }
        p
    };
    for threat in threats {
        let (path, blast) = &mut minima[threat.grenade as usize];
        // Sample `t = 0`.
        let p0 = center(0.0);
        *path = path.min(distance(p0, threat.path[0]));
        if let Some(impact) = threat.blast
            && threat.end < 0.4
        {
            *blast = blast.min(distance(p0, impact));
        }
        for i in 1..=STEPS {
            let t = (i as f32 * TICK).min(threat.end);
            let p = center(t);
            if !threat.grenade && t < threat.end {
                for sub in [0.0f32, 0.025, 0.05, 0.075] {
                    let t_sub = (t + sub).min(threat.end);
                    let rpos = advance(threat.path[i], threat.vel0, t_sub - t);
                    *path = path.min(distance(center(t_sub), rpos));
                }
            } else {
                *path = path.min(distance(p, threat.path[i]));
            }
            if let Some(impact) = threat.blast
                && (threat.end - t).abs() < 0.4
            {
                *blast = blast.min(distance(p, impact));
            }
            if t >= threat.end {
                break;
            }
        }
    }
    minima
}

#[cfg(test)]
fn exposure(threats: &[&Threat], feet: Point, velocity: Point, gravity: f32) -> f32 {
    exposure_minima(threats, feet, velocity, gravity, true)
        .into_iter()
        .map(|(path, blast)| danger(path, blast))
        .sum()
}

fn eval_minima(minima: [(f32, f32); 2]) -> (f32, f32, f32) {
    let min_path = minima[0].0.min(minima[1].0);
    let min_blast = minima[0].1.min(minima[1].1);
    let total = minima.into_iter().map(|(path, blast)| danger(path, blast)).sum();
    (total, min_path, min_blast)
}

impl MapWorld {
    fn projectile_dodge(&self, bot: &mut BotActor, threats: &[Threat], wish: Dir) -> Option<(Dir, bool)> {
        if !bot.on_ground {
            bot.deviation.remaining = TICK;
            return None;
        }
        let eye = advance(bot.feet, [0.0, 0.0, PLAYER_EYE_HEIGHT], 1.0);
        let reach_speed = 300.0_f32.max(len3(bot.velocity));
        let active_threats: Vec<_> = threats
            .iter()
            .filter(|shot| {
                let reach = 200.0 + reach_speed * shot.end.min(STEPS as f32 * TICK);
                if !shot.path.iter().any(|&p| (p[0] - eye[0]).hypot(p[1] - eye[1]) <= reach) {
                    return false;
                }
                let los = self
                    .trace_world_box(eye, shot.path[0], [0.0; 3], [0.0; 3])
                    .is_ok_and(|hit| {
                        !hit.start_solid && (1.0 - hit.fraction) * distance(eye, shot.path[0]) <= 0.125
                    });
                if !los {
                    if !shot.grenade {
                        // Unseen rocket (`0x100a6290`): reject if age >= 5.0s or moving away > 256u.
                        if shot.age >= 5.0 {
                            return false;
                        }
                        let dx = shot.path[0][0] - eye[0];
                        let dy = shot.path[0][1] - eye[1];
                        let dz = shot.path[0][2] - eye[2];
                        let d = (dx * dx + dy * dy + dz * dz).sqrt();
                        let vl = len3(shot.vel0);
                        if vl > 1e-3 && d > 256.0 {
                            let dot = (dx * shot.vel0[0] + dy * shot.vel0[1] + dz * shot.vel0[2]) / (d * vl);
                            if dot > 0.1 {
                                return false;
                            }
                        }
                    } else if shot.age >= 2.5 {
                        // Unseen grenade (`0x100a6a40`): reject after 2.5s fuse window.
                        return false;
                    }
                }
                true
            })
            .collect();
        if active_threats.is_empty() {
            bot.deviation.consecutive_stop_count = 0;
            bot.deviation.remaining = TICK;
            return None;
        }
        let has_grenade = active_threats.iter().any(|t| t.grenade);
        let nav_stuck = bot.stuck_time > 0.5;
        let wish_dir = if nav_stuck {
            direction(bot.velocity[0], bot.velocity[1]).unwrap_or(wish)
        } else {
            direction(wish[0], wish[1])
                .or_else(|| direction(bot.velocity[0], bot.velocity[1]))
                .unwrap_or([0.0; 2])
        };
        let cur_speed = len3(bot.velocity);
        let jump_speed = self.movement.jump_speed;

        // Baseline (choice 0): move along wish_dir at cur_speed (no gravity).
        let base_vel = [wish_dir[0] * cur_speed, wish_dir[1] * cur_speed, 0.0];
        let (mut best, base_path, base_blast) =
            eval_minima(exposure_minima(&active_threats, bot.feet, base_vel, self.gravity, false));
        if base_blast > 200.0 && base_path > 64.0 {
            bot.deviation.consecutive_stop_count = 0;
            bot.deviation.remaining = TICK;
            return None;
        }

        let mut choice = 0usize;
        let mut chosen_dir = [0.0; 2];

        // Move 1 (STOP): only when consecutive_stop_count < 3.
        if bot.deviation.consecutive_stop_count < 3 {
            let (s_score, s_path, s_blast) =
                eval_minima(exposure_minima(&active_threats, bot.feet, [0.0; 3], self.gravity, false));
            if s_blast > 200.0 && s_path > 64.0 {
                choice = 1;
                best = s_score;
            } else if s_score < best {
                choice = 1;
                best = s_score;
            }
        }

        // Exact OG `1.1x` jump threshold (`0x100a8380:155`, `0x100ab380:161`).
        best *= 1.1;

        if choice != 1 || best > 0.0 {
            // Move 2: jump along wish_dir at cur_speed.
            let v2 = [wish_dir[0] * cur_speed, wish_dir[1] * cur_speed, jump_speed];
            if (!has_grenade || self.safe_deviation(bot.feet, v2)) && wish_dir != [0.0; 2] {
                let (s2, p2, b2) =
                    eval_minima(exposure_minima(&active_threats, bot.feet, v2, self.gravity, true));
                if (b2 > 200.0 && p2 > 64.0) || s2 < best {
                    best = s2;
                    choice = 2;
                    chosen_dir = wish_dir;
                }
            }

            // Move 3: stop and jump in place (no `safe_deviation`).
            if best > 0.0 {
                let v3 = [0.0, 0.0, jump_speed];
                let (s3, p3, b3) =
                    eval_minima(exposure_minima(&active_threats, bot.feet, v3, self.gravity, true));
                if (b3 > 200.0 && p3 > 64.0) || s3 < best {
                    best = s3;
                    choice = 3;
                    chosen_dir = [0.0; 2];
                }
            }

            // Moves 4-7: cardinal jumps at 300.0 u/s in exact OG order (10=Right, 9=Left, 7=Fwd, 8=Back).
            if best > 0.0 {
                let (s, c) = bot.yaw.to_radians().sin_cos();
                for (cid, dir) in [
                    (10usize, [s, -c]),
                    (9usize, [-s, c]),
                    (7usize, [c, s]),
                    (8usize, [-c, -s]),
                ] {
                    let vj = [dir[0] * 300.0, dir[1] * 300.0, jump_speed];
                    if !self.safe_deviation(bot.feet, vj) {
                        continue;
                    }
                    let (sj, pj, bj) =
                        eval_minima(exposure_minima(&active_threats, bot.feet, vj, self.gravity, true));
                    if sj < best || (bj > 200.0 && pj > 64.0) {
                        best = sj;
                        choice = cid;
                        chosen_dir = dir;
                        if best == 0.0 || (bj > 200.0 && pj > 64.0) {
                            break;
                        }
                    }
                }
            }
        }

        match choice {
            0 => {
                bot.deviation.consecutive_stop_count = 0;
                bot.deviation.remaining = TICK;
                None
            }
            1 => {
                bot.deviation.consecutive_stop_count =
                    bot.deviation.consecutive_stop_count.saturating_add(1);
                let spd = len3(bot.velocity);
                if spd > 0.0 {
                    let scale = (spd - 240.0).max(0.0) / spd;
                    bot.velocity = bot.velocity.map(|v| v * scale);
                }
                bot.deviation.remaining = TICK;
                Some(([0.0; 2], false))
            }
            3 => {
                bot.deviation.consecutive_stop_count = 0;
                let spd = len3(bot.velocity);
                if spd > 0.0 {
                    let scale = (spd - 240.0).max(0.0) / spd;
                    bot.velocity = bot.velocity.map(|v| v * scale);
                }
                bot.deviation.remaining = TICK;
                Some(([0.0; 2], true))
            }
            2 => {
                bot.deviation.consecutive_stop_count = 0;
                bot.deviation.remaining = if has_grenade { 0.3 } else { 0.2 };
                Some((chosen_dir, true))
            }
            7..=10 => {
                bot.deviation.consecutive_stop_count = 0;
                bot.velocity = [chosen_dir[0] * 300.0, chosen_dir[1] * 300.0, 0.0];
                bot.deviation.remaining = if has_grenade { 0.3 } else { 0.2 };
                Some((chosen_dir, true))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn danger_thresholds_and_weighted_selection() {
        assert_eq!(danger(100.0, 200.0), 0.0);
        assert!((danger(50.0, 100.0) - 92.56).abs() < 0.001);
        assert!((danger(0.0, 200.0) - 668.16).abs() < 0.001);
        let mut weights = [0.0; 11];
        weights[2] = 1.0;
        weights[10] = 3.0;
        assert_eq!(weighted_choice(weights, 0.249), 2);
        assert_eq!(weighted_choice(weights, 0.25), 10);
        assert_eq!(weighted_choice(weights, 1.0), 10);
        assert_eq!(weighted_choice([0.0; 11], 0.5), 0);
        let p = crate::engine::bot_logic::BotIdealProfile::default();
        assert_eq!(p.deviation_danger(512.0, true, Some(5)), 2.2);
        assert_eq!(p.deviation_danger(513.0, true, Some(6)), 2.2 * 1.5);
    }

    #[test]
    fn simultaneous_grenade_and_rocket_score_independently() {
        let rocket = Threat {
            grenade: false,
            end: 1.0,
            blast: None,
            path: from_fn(|i| [500.0 - 100.0 * i as f32, 0.0, 40.0]),
            vel0: [-1000.0, 0.0, 0.0],
            age: 0.0,
        };
        let grenade = Threat {
            grenade: true,
            end: 1.0,
            blast: Some([0.0, 120.0, 40.0]),
            path: [[0.0, 120.0, 40.0]; STEPS + 1],
            vel0: [0.0; 3],
            age: 0.0,
        };
        let shots = [&grenade, &rocket];
        let risk = |v| exposure(&shots, [0.0; 3], v, 800.0);
        assert!((risk([0.0; 3]) - danger(0.0, 120.0)).abs() < 0.001);
        assert!(risk([0.0, -300.0, 0.0]) < risk([0.0, 300.0, 0.0]));
        assert!(risk([0.0, 0.0, 300.0]) < risk([0.0; 3]));
    }

    #[test]
    fn shipped_map_deviation_checks_impacts_fuse_and_hazards() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let data = std::path::Path::new(&dir);
        let mut map = super::super::load_headless_map("enter", &data.join("Maps"), Some(data)).unwrap();
        let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario s=9").unwrap()];
        map.spawn_bots_headless(data, &roster, false);
        let mut bot = map.bots.remove(0);
        bot.on_ground = true;
        let feet = bot.feet;
        let pos = advance(feet, [0.0, 0.0, 40.0], 1.0);
        let mut shot = Projectile {
            id: Default::default(),
            clock: Default::default(),
            weapon_idx: 5,
            pos,
            vel: [0.0, 0.0, -600.0],
            gravity: 0.0,
            bounce: false,
            color: [0.0; 3],
            ttl: 3.0,
            in_water: false,
            spawn_time: 0.0,
            next_trail_time: 0.0,
            owner_actor: None,
            owner_bot: None,
            launch_angles: None,
        };
        let predict = |p: &Projectile| map.predict_threats(std::slice::from_ref(p), 0.0);
        let rocket = predict(&shot);
        assert!(rocket[0].end < 0.2 && rocket[0].blast.is_some());
        shot.weapon_idx = 6;
        assert!(predict(&shot).is_empty());
        shot.weapon_idx = 3;
        shot.bounce = true;
        shot.gravity = 800.0;
        shot.ttl = 1.5;
        shot.vel = [0.0; 3];
        let grenade = predict(&shot);
        assert_eq!(grenade[0].end, 1.5);
        assert!(grenade[0].path[1][2] < pos[2]);
        assert!(grenade[0].blast.unwrap()[2] < pos[2]);
        shot.pos = grenade[0].blast.unwrap();
        let settled = predict(&shot);
        assert!(map.projectile_dodge(&mut bot, &settled, [0.0; 2]).is_some());

        // Force one directional jump, then verify the held move never reissues jump.
        let (feet, dir) = map
            .bot_spawns
            .iter()
            .find_map(|&(origin, _)| {
                let feet = map.resolve_spawn_feet(origin);
                [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]]
                    .into_iter()
                    .find(|d| map.safe_deviation(feet, [d[0] * 300.0, d[1] * 300.0, map.movement.jump_speed]))
                    .map(|dir| (feet, dir))
            })
            .expect("enter has an open jump from a spawn");
        bot.feet = feet;
        bot.yaw = dir[1].atan2(dir[0]).to_degrees();
        let p = &mut bot.ideal_profile;
        p.base_skill_override = Some(0);
        p.stop_weight = 0.0;
        p.no_change_weight = 0.0;
        p.stop_jump_weight = 0.0;
        p.trace_jump_weights = [0.0; 4];
        p.jump_left_weight = 0.0;
        p.jump_right_weight = 0.0;
        p.jump_backward_weight = 0.0;
        p.jump_forward_weight = 1.0;
        let mut fast_rand_idx = 0u8;
        let (_jump_dir, jump) = map
            .bot_deviation(&mut bot, 0, dir, 5.0, 0.1, &mut fast_rand_idx, || &[])
            .unwrap();
        assert_eq!(fast_rand_idx, 1, "weighted choice must advance g_byFastRandIndex");
        assert!(jump);
        assert_eq!(
            map.bot_deviation(&mut bot, 0, dir, 5.0, 0.05, &mut fast_rand_idx, || &[]),
            None
        );
        map.hurts.push(HurtTrigger {
            bypass_armor: false,
            next_touch: Default::default(),
            bounds_min: feet.map(|v| v - 500.0),
            bounds_max: feet.map(|v| v + 500.0),
            active: true,
            damage: 10,
            interval: 1.0,
            toggleable: false,
            targetname: None,
        });
        assert!(
            map.bot_deviation(&mut bot, 0, dir, 5.0, 0.3, &mut fast_rand_idx, || &[])
                .is_none()
        );
    }

    #[test]
    fn deviation_attacked_by_tracks_5s_expiry_and_clear() {
        let mut st = DeviationState::default();
        assert!(!st.is_attacked_by(1, 10.0));

        st.record_attacked_by(1, 10.0);
        st.record_attacked_by(2, 12.0);
        assert!(st.is_attacked_by(1, 10.0));
        assert!(st.is_attacked_by(1, 15.0));
        assert!(!st.is_attacked_by(1, 15.01));

        // Refreshing updates timestamp in place.
        st.record_attacked_by(1, 14.0);
        assert!(st.is_attacked_by(1, 18.5));
        st.prune_expired_attackers(18.5);
        assert!(st.is_attacked_by(1, 18.5));
        assert!(!st.is_attacked_by(2, 18.5));

        st.clear_attacker(1);
        assert!(!st.is_attacked_by(1, 18.5));
        st.record_attacked_by(3, 18.5);
        st.clear_all_attackers();
        assert!(!st.is_attacked_by(3, 18.5));
    }
}
