//! Bot movement overrides. Keep the underlying objective and aim intact.
use super::LoadedMap;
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
    rng: u32,
    pub(super) held: Option<Dir>,
    prefer_left: bool,
}

impl DeviationState {
    /// Reactive wake-up mirroring `GL/RL/OTHER_Deviation_EventEntry` (`0x100a8f20`/`0x100abfd0`/`0x100add90`).
    pub(super) fn notify_threat_event(&mut self) {
        self.remaining = self.remaining.min(0.05);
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

impl LoadedMap {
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
        self.safe_landing(landing)
    }

    fn safe_landing(&self, landing: Point) -> bool {
        let probe = advance(landing, [0.0, 0.0, 1.0], 1.0);
        self.check_hurt(landing).is_none()
            && self.point_contents(probe) & (CONTENTS_LAVA | CONTENTS_SLIME) == 0
            && !self
                .bot_patrol_graph
                .iter()
                .any(|wp| wp.has_trigger_hurt && distance(wp.origin, landing) < wp.radius.max(32.0))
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

impl LoadedMap {
    pub(super) fn bot_deviation<'a>(
        &self,
        bot: &mut BotActor,
        index: usize,
        wish: Dir,
        danger: f32,
        dt: f32,
        threats: impl FnOnce() -> &'a [Threat],
    ) -> Option<(Dir, bool)> {
        bot.deviation.elapsed += dt;
        bot.deviation.remaining -= dt;
        if bot.deviation.remaining > 0.0001 {
            return bot.deviation.held.map(|dir| (dir, false));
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
            bot.deviation.held = Some(dir);
            // `GL/RL_Deviation_Think`: invalidate stale nav path on dodge override.
            bot.active_nav_path.clear();
            bot.nav_path_cursor = 0;
            if jump {
                let speed = self.movement.player_speed.min(self.movement.max_speed);
                bot.velocity = [dir[0] * speed, dir[1] * speed, 0.0];
            }
            return Some((dir, jump));
        }
        if danger <= 0.0 || !bot.on_ground {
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
            return None;
        }

        // 0x100ac8a0 switch order differs from the profile descriptor order.
        let (s, c) = bot.yaw.to_radians().sin_cos();
        let mut dirs = [[0.0; 2]; 11];
        dirs[2] = direction(bot.velocity[0], bot.velocity[1]).unwrap_or(wish);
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
            .any(|wp| wp.has_breakaway && distance(wp.origin, bot.feet) < wp.radius.max(32.0))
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
        let choice = weighted_choice(weights, lcg_unit_f32(&mut state.rng));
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
            if choice == 3 && !self.safe_deviation(bot.feet, [slowed[0], slowed[1], self.movement.jump_speed]) {
                return None;
            }
            bot.velocity = slowed;
        } else {
            let speed = 300.0 * scale;
            let velocity = [dir[0] * speed, dir[1] * speed, self.movement.jump_speed];
            if dir == [0.0; 2] || !self.safe_deviation(bot.feet, velocity) {
                return None;
            }
            bot.velocity = [velocity[0], velocity[1], 0.0];
        }
        let jump = choice >= 2;
        if jump {
            state.remaining = 0.3;
        }
        state.held = Some(dir);
        Some((dir, jump))
    }
}

// Compare the closest path and explosion distances separately for each
// weapon chain (0x100a6cc0 / 0x100a9590 and their gravity variants).
fn exposure(threats: &[&Threat], feet: Point, velocity: Point, gravity: f32) -> f32 {
    let mut minima = [(f32::INFINITY, f32::INFINITY); 2];
    let center = |t: f32| {
        let mut p = advance(feet, velocity, t);
        p[2] = (p[2] - 0.5 * gravity * t * t).max(feet[2]) + 40.0;
        p
    };
    for threat in threats {
        let (path, blast) = &mut minima[threat.grenade as usize];
        // Compare future samples. Including t=0 would make every direction
        // tie when the bot is already standing on a live grenade.
        for i in 1..=STEPS {
            let t = (i as f32 * TICK).min(threat.end);
            let p = center(t);
            *path = path.min(distance(p, threat.path[i]));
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
    minima.into_iter().map(|(path, blast)| danger(path, blast)).sum()
}

impl LoadedMap {
    fn projectile_dodge(&self, bot: &BotActor, threats: &[Threat], wish: Dir) -> Option<(Dir, bool)> {
        let speed = self.movement.player_speed.min(self.movement.max_speed);
        let eye = advance(bot.feet, [0.0, 0.0, PLAYER_EYE_HEIGHT], 1.0);
        let threats: Vec<_> = threats
            .iter()
            .filter(|shot| {
                // Unseen rocket moving away (`dot > 0.1 && dist > 256`) or idle (`age >= 5.0` settled).
                if !shot.grenade {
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
                    if shot.age >= 5.0 && vl < 1.0 {
                        return false;
                    }
                }
                // Cull only trajectories outside the entire possible movement
                // envelope. A fast rocket can start well beyond 512 units.
                let reach = 200.0 + speed * shot.end.min(STEPS as f32 * TICK);
                shot.path.iter().any(|&p| (p[0] - eye[0]).hypot(p[1] - eye[1]) <= reach)
                    && self
                        .trace_world_box(eye, shot.path[0], [0.0; 3], [0.0; 3])
                        .is_ok_and(|hit| {
                            // A settled grenade lies on the floor plane. Allow
                            // the trace's contact epsilon at the endpoint.
                            !hit.start_solid && (1.0 - hit.fraction) * distance(eye, shot.path[0]) <= 0.125
                        })
            })
            .collect();
        if threats.is_empty() {
            return None;
        }
        let score = |dir: Dir, jump: bool| {
            let vz = if jump {
                self.movement.jump_speed
            } else {
                bot.velocity[2]
            };
            let v = [dir[0] * speed, dir[1] * speed, vz];
            (exposure(&threats, bot.feet, v, self.gravity), v)
        };
        let mut best = score(wish, false).0;
        if best == 0.0 {
            return None;
        }
        let mut choice = None;
        let (s, c) = bot.yaw.to_radians().sin_cos();
        let mut consider = |dir: Dir, jump: bool| {
            let (risk, velocity) = score(dir, jump);
            if risk >= best {
                return;
            }
            if jump {
                if !bot.on_ground || !self.safe_deviation(bot.feet, velocity) {
                    return;
                }
            } else if dir != [0.0; 2]
                && (!self.bot_strafe_clear(bot.feet, dir)
                    || !self.safe_landing(advance(bot.feet, [dir[0], dir[1], 0.0], 64.0)))
            {
                return;
            }
            best = risk;
            choice = Some((dir, jump));
        };
        for jump in [false, true] {
            for dir in [[0.0; 2], [-s, c], [s, -c], [c, s], [-c, -s]] {
                consider(dir, jump);
            }
            for threat in &threats {
                let [x, y, _] = threat.blast.unwrap_or(threat.path[0]);
                if let Some(away) = direction(bot.feet[0] - x, bot.feet[1] - y) {
                    consider(away, jump);
                    consider([-away[1], away[0]], jump);
                    consider([away[1], -away[0]], jump);
                }
            }
        }
        choice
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
        let mut map = super::super::load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario s=9").unwrap()];
        map.spawn_bot_previews(data, &roster, false, |_| None);
        let mut bot = map.bots.remove(0);
        bot.on_ground = true;
        let feet = bot.feet;
        let pos = advance(feet, [0.0, 0.0, 40.0], 1.0);
        let mut shot = Projectile {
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
            owner_bot: None,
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
        assert!(map.projectile_dodge(&bot, &settled, [0.0; 2]).is_some());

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
        let (jump_dir, jump) = map.bot_deviation(&mut bot, 0, dir, 5.0, 0.1, || &[]).unwrap();
        assert!(jump);
        assert_eq!(
            map.bot_deviation(&mut bot, 0, dir, 5.0, 0.05, || &[]),
            Some((jump_dir, false))
        );
        map.hurts.push(HurtTrigger {
            bounds_min: feet.map(|v| v - 500.0),
            bounds_max: feet.map(|v| v + 500.0),
            active: true,
            damage: 10,
            interval: 1.0,
            toggleable: false,
            targetname: None,
        });
        assert!(map.bot_deviation(&mut bot, 0, dir, 5.0, 0.3, || &[]).is_none());
    }
}
