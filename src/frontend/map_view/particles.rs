//! Teleporter spray and scripted multi-stage particle spray simulation.

mod config;
mod teleporter;
#[cfg(test)]
mod tests;

pub(super) use config::*;
pub(super) use teleporter::*;

use crate::engine::runtime::MsvcrtRandom;
use super::types::dot3;
use teleporter::apply_movement_stages;
// right-to-left, even for components whose variation is zero.
fn signed_wide(rng: &mut MsvcrtRandom) -> f64 {
    f64::from(rng.next_value() as i32 - 0x3fff) * f64::from(f32::from_bits(0x3880_0200))
}

fn signed(rng: &mut MsvcrtRandom) -> f32 {
    signed_wide(rng) as f32
}

// 0x2002dba0 and 0x2002dcea keep the scaled roll on the x87 stack
// through integer truncation. A zero roll is just above -1, even though
// the intermediate rounds to exactly -1 in single precision.
fn signed_count(rng: &mut MsvcrtRandom, range: i32) -> i32 {
    (signed_wide(rng) * f64::from(range)) as i32
}

fn variation<const N: usize>(rng: &mut MsvcrtRandom) -> [f32; N] {
    let mut values = std::array::from_fn(|_| signed(rng));
    values.reverse();
    values
}

#[derive(Clone, Debug)]
pub(super) struct SprayParticle {
    pub(super) origin: [f32; 3],
    pub(super) position: [f32; 3],
    pub(super) history: [[f32; 3]; 8],
    pub(super) velocity: [f32; 3],
    pub(super) movement_axis: [f32; 3],
    pub(super) color: [f32; 4],
    pub(super) prev_color: [f32; 4],
    pub(super) color_delta: [f32; 4],
    pub(super) size: f32,
    pub(super) size_delta: f32,
    pub(super) life_remaining: i32,
    pub(super) life_initial: i32,
    pub(super) is_spark: bool,
}

impl SprayParticle {
    #[inline]
    fn advance(&mut self, force: [f32; 3]) {
        self.history[0] = self.position;
        for axis in 0..3 {
            self.origin[axis] += self.velocity[axis];
            self.velocity[axis] += force[axis];
        }
        self.position = self.origin;
        self.prev_color = self.color;
        for c in 0..4 {
            self.color[c] += self.color_delta[c];
        }
        // Signed sizes reverse both billboard axes. A negative start can
        // cross zero several ticks into a SonicCloud particle's lifetime.
        self.size += self.size_delta;
        self.life_remaining -= 1;
    }

    /// RenderParticleSpray (2002dd70): start at the oldest configured
    /// history entry and cap the count without stretching the step.
    pub(super) fn segments(&self, stack: i32, spacing: f32, limit: usize) -> ([f32; 3], [f32; 3], usize) {
        let start = self.history[stack.clamp(1, 8) as usize - 1];
        let delta: [f32; 3] = std::array::from_fn(|i| self.position[i] - start[i]);
        let squared = dot3(delta, delta);
        if squared <= 0.0 || spacing * self.size <= 0.0 {
            return (start, delta, 1);
        }
        // 2007c570 builds the sqrt table with the low eight mantissa
        // bits discarded. Evaluate just the selected entry.
        let distance = f32::from_bits(squared.to_bits() & !0xff).sqrt();
        let ratio = distance / (spacing * self.size);
        if ratio <= 1.0 {
            return (start, delta, 1);
        }
        let count = (ratio.round() as usize).min(limit.max(1));
        (start, delta.map(|d| d * ratio.recip()), count)
    }
}

#[derive(Clone, Debug)]
pub(super) struct ParticleSprayInstance {
    pub(super) client_effect: Option<Vec<u8>>,
    pub(super) replay_seed: Option<u32>,
    pub(super) replay_draws: Option<u32>,
    pub(super) demo_object: Option<(u16, u8, u8)>,
    /// Player spawn remains visible with NoParticles enabled in the original.
    pub(super) player_spawn: bool,
    pub(super) follows_demo_player: bool,
    pub(super) emitter_origin: [f32; 3],
    pub(super) entity_yaw_deg: f32,
    pub(super) config: ParticleSprayConfig,
    pub(super) texture_id: u32,
    pub(super) sequence_ids: Vec<u32>,
    pub(super) particles: Vec<SprayParticle>,
    /// Seconds of emission left for one-shot bursts (`None` = emit forever).
    pub(super) emit_remaining: Option<f32>,
    /// Total lifetime particle emission cap (`Some(total_particles)` when `Life < 0`).
    pub(super) max_total_emits: Option<usize>,
    pub(super) emitted_total: usize,
    /// Orientation frame (forward, right, up) for sprays aimed along a surface normal.
    pub(super) basis: Option<[[f32; 3]; 3]>,
    /// Start time of an attached dynamic light (`dwEffects & 0x100` in `ClientUpdateAndQueueSnapshotObject`).
    pub(super) dlight_start_time: Option<f32>,
    pub(super) base_origin: [f32; 3],
    pub(super) attached_lift: Option<usize>,
    pub(super) attached_rotator: Option<usize>,
    pub(super) targetname: Option<String>,
    pub(super) enabled: bool,
}

impl ParticleSprayInstance {
    // RendOGL 2002caa0 tests the whole spray after simulation. Include
    // displaced positions, billboard extents and the actual trail start
    // so a visible edge cannot disappear with the emitter off screen.
    pub(super) fn outside_view(&self, outside: impl Fn([f32; 3], [f32; 3]) -> bool) -> bool {
        use ParticleSprayMode::*;

        let Some(first) = self.particles.first() else { return true };
        let world = |p: [f32; 3]| std::array::from_fn(|k| p[k] + self.emitter_origin[k]);
        let sample = world(first.position);
        if !outside(sample, sample) {
            return false;
        }
        let mut lo = first.position;
        let mut hi = lo;
        let mut pad = 1.0_f32;
        for p in &self.particles {
            let mut mode = self.config.mode;
            let mut stack = self.config.stack_size;
            if p.is_spark && !matches!(mode, Lines | Points)
                && let Some(c) = &self.config.collide_plane
            {
                mode = c.sparks.mode;
                stack = c.sparks.stack_size;
            }
            // A square of side `size` fits within this radius at any roll.
            if !matches!(mode, Lines | Points) {
                pad = pad.max(p.size.abs());
            }
            let start = match mode {
                Lines => p.history[0],
                PolySegs | Beam => p.history[stack.clamp(1, 8) as usize - 1],
                _ => p.position,
            };
            for k in 0..3 {
                lo[k] = lo[k].min(p.position[k]).min(start[k]);
                hi[k] = hi[k].max(p.position[k]).max(start[k]);
            }
        }
        outside(world(lo).map(|v| v - pad), world(hi).map(|v| v + pad))
    }

    pub(super) fn new(emitter_origin: [f32; 3], entity_yaw_deg: f32, config: ParticleSprayConfig) -> Self {
        let cap = config.total_particles.min(2048);
        let max_total_emits = config
            .emitter_life
            .is_some_and(|l| l < 0.0)
            .then_some(config.total_particles);
        Self {
            client_effect: None,
            replay_seed: None,
            replay_draws: None,
            demo_object: None,
            player_spawn: false,
            follows_demo_player: false,
            emitter_origin,
            entity_yaw_deg,
            config,
            texture_id: 0,
            sequence_ids: Vec::new(),
            particles: Vec::with_capacity(cap),
            emit_remaining: None,
            max_total_emits,
            emitted_total: 0,
            basis: None,
            dlight_start_time: None,
            base_origin: emitter_origin,
            attached_lift: None,
            attached_rotator: None,
            targetname: None,
            enabled: true,
        }
    }

    pub(super) fn finished(&self) -> bool {
        let done_emitting = self.emit_remaining.is_some_and(|r| r <= 0.0)
            || self.max_total_emits.is_some_and(|m| self.emitted_total >= m);
        done_emitting && self.particles.is_empty()
    }

    // The caller reserves a free slot before consuming any random numbers.
    fn spawn_one(&mut self, rng: &mut MsvcrtRandom) {
        // RendOGL 0x2002d52c: beams take their endpoints from the entity,
        // skipping the three position and two direction rolls.
        let beam = self.config.mode == ParticleSprayMode::Beam;
        let mut local_origin = self.config.start_pos;
        if !beam {
            // RendOGL 0x2002d58f rounds after multiplying by VarStartPos.
            for i in (0..3).rev() {
                local_origin[i] += (signed_wide(rng) * f64::from(self.config.var_start_pos[i])) as f32;
            }
        }
        let origin = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| {
                f[i] * local_origin[0] + r[i] * local_origin[1] + u[i] * local_origin[2]
            }),
            None => {
                let (sy, cy) = super::render_surfaces::axis_sin_cos(self.entity_yaw_deg);
                [
                    local_origin[0] * cy - local_origin[1] * sy,
                    local_origin[0] * sy + local_origin[1] * cy,
                    local_origin[2],
                ]
            }
        };
        let base_yaw = if self.basis.is_some() { 0.0 } else { self.entity_yaw_deg };
        let direction = if self.client_effect.as_deref().is_some_and(|name| name.starts_with(b"partExplGren") || name == b"SonicCloud") {
            // 0x2002d651 stores each randomized angle as float; 0x20002850
            // rounds the direction after multiplying the trig terms.
            let mut angle = |base: f32, variation: f32| {
                let degrees = (f64::from(base) + signed_wide(rng) * f64::from(variation)) as f32;
                f64::from(degrees).to_radians()
            };
            let (sy, cy) = angle(base_yaw + self.config.yaw, self.config.var_yaw).sin_cos();
            let (sp, cp) = angle(self.config.pitch, self.config.var_pitch).sin_cos();
            [(cp * cy) as f32, (cp * sy) as f32, sp as f32]
        } else {
            let yaw_deg = base_yaw + self.config.yaw + if beam { 0. } else { signed(rng) * self.config.var_yaw };
            let pitch_deg = -(self.config.pitch + if beam { 0. } else { signed(rng) * self.config.var_pitch });
            let (sp, cp) = pitch_deg.to_radians().sin_cos();
            let (sy, cy) = yaw_deg.to_radians().sin_cos();
            [cp * cy, cp * sy, -sp]
        };
        let axis = variation::<3>(rng);
        // 0x2002d965 keeps speed on the x87 stack for all three products.
        let speed = f64::from(self.config.speed) + signed_wide(rng) * f64::from(self.config.var_speed);
        let local = direction.map(|v| (f64::from(v) * speed) as f32);
        let velocity = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| f[i] * local[0] + r[i] * local[1] + u[i] * local[2]),
            None => local,
        };
        let initial = variation::<4>(rng);
        let target = variation::<4>(rng);
        let life = self.config.life.saturating_add(signed_count(rng, self.config.var_life)).max(1);
        let inv_life = 1.0 / life as f32;
        let start_color = std::array::from_fn(|i| {
            (self.config.start_color[i] + initial[i] * self.config.var_start_color[i])
                .clamp(0.0, 1.0)
        });
        let end_color: [f32; 4] = std::array::from_fn(|i| {
            (self.config.end_color[i] + target[i] * self.config.var_end_color[i])
                .clamp(0.0, 1.0)
        });
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let mut size = |base: f32, range: f32| {
            if self.player_spawn || self.client_effect.as_deref() == Some(b"SonicCloud") {
                (f64::from(base) + signed_wide(rng) * f64::from(range)) as f32
            } else {
                (base + signed(rng) * range).max(0.)
            }
        };
        let start_size = size(self.config.start_size, self.config.var_start_size);
        let end_size = size(self.config.end_size, self.config.var_end_size);
        let size_delta = (end_size - start_size) * inv_life;
        let movement_axis: [f32; 3] = std::array::from_fn(|i| {
            self.config.movement_axis_base[i]
                + axis[i] * self.config.movement_axis_variation[i]
        });
        let movement_axis = if self.basis.is_none() && self.entity_yaw_deg != 0. {
            let (s, c) = super::render_surfaces::axis_sin_cos(self.entity_yaw_deg);
            let [x, y, z] = movement_axis;
            [x*c - y*s, x*s + y*c, z]
        } else { movement_axis };
        self.particles.push(SprayParticle {
            origin,
            position: origin,
            history: [origin; 8],
            velocity,
            movement_axis,
            color: start_color,
            prev_color: start_color,
            color_delta,
            size: start_size,
            size_delta,
            life_remaining: life,
            life_initial: life,
            is_spark: false,
        });
    }

    fn spawn_spark(&mut self, hit_pos: [f32; 3], stage: &ParticleStageConfig, rng: &mut MsvcrtRandom) {
        let base_yaw = if self.basis.is_some() { 0.0 } else { self.entity_yaw_deg };
        let yaw_deg = base_yaw + stage.yaw + signed(rng) * stage.var_yaw;
        let pitch_deg = -(stage.pitch + signed(rng) * stage.var_pitch);
        let axis = variation::<3>(rng);
        let (sp, cp) = pitch_deg.to_radians().sin_cos();
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        let speed = stage.speed + signed(rng) * stage.var_speed;
        let local = [cp * cy * speed, cp * sy * speed, -sp * speed];
        let velocity = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| f[i] * local[0] + r[i] * local[1] + u[i] * local[2]),
            None => local,
        };
        let initial = variation::<4>(rng);
        let target = variation::<4>(rng);
        let life = stage.life.saturating_add(signed_count(rng, stage.var_life)).max(1);
        let inv_life = 1.0 / life as f32;
        let start_color = std::array::from_fn(|i| {
            (stage.start_color[i] + initial[i] * stage.var_start_color[i])
                .clamp(0.0, 1.0)
        });
        let end_color: [f32; 4] = std::array::from_fn(|i| {
            (stage.end_color[i] + target[i] * stage.var_end_color[i])
                .clamp(0.0, 1.0)
        });
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let start_size = (stage.start_size + signed(rng) * stage.var_start_size).max(0.0);
        let end_size = (stage.end_size + signed(rng) * stage.var_end_size).max(0.0);
        let size_delta = (end_size - start_size) * inv_life;
        let movement_axis: [f32; 3] = std::array::from_fn(|i| {
            stage.movement_axis_base[i] + axis[i] * stage.movement_axis_variation[i]
        });
        self.particles.push(SprayParticle {
            origin: hit_pos,
            position: hit_pos,
            history: [hit_pos; 8],
            velocity,
            movement_axis,
            color: start_color,
            prev_color: start_color,
            color_delta,
            size: start_size,
            size_delta,
            life_remaining: life,
            life_initial: life,
            is_spark: true,
        });
    }

    /// 2002dc90 advances the pool once per rendered frame, independent of dt.
    pub(super) fn step_with_time(&mut self, dt: f32, time_sec: f32, rng: &mut MsvcrtRandom) {
        // Count occupied slots while advancing the pool, once per frame.
        // Particles expiring during this step stay allocated until the next.
        let mut spark_count = 0;
        // 2002d4a0 prepends new particles to the active list. Store oldest
        // first and preserve survivor order for newest-first rendering.
        let pending_sparks = if self.config.collide_plane.is_none()
            && self.config.stack_size <= 1
            && self.config.movement_stages.is_empty()
            && self.config.squeeze_scale == 0.0
        {
            // Write the updated particle directly into its surviving slot.
            // Avoid updating the source and then moving it again on expiry.
            let mut write = 0;
            for read in 0..self.particles.len() {
                if self.particles[read].life_remaining <= 0 { continue; }
                let mut next = self.particles[read].clone();
                next.advance(self.config.force);
                self.particles[write] = next;
                write += 1;
            }
            self.particles.truncate(write);
            Vec::new()
        } else {
            let mut pending_sparks: Vec<[f32; 3]> = Vec::new();
            self.particles.retain_mut(|p| {
                if p.life_remaining <= 0 {
                    return false;
                }
                spark_count += usize::from(p.is_spark);
                let (force, movement_stages, squeeze_scale, stack) = if p.is_spark
                    && let Some(ref c) = self.config.collide_plane
                {
                    (c.sparks.force, c.sparks.movement_stages.as_slice(), c.sparks.squeeze_scale, c.sparks.stack_size)
                } else {
                    (self.config.force, self.config.movement_stages.as_slice(), self.config.squeeze_scale, self.config.stack_size)
                };
                // 2002d060: ordinary points and lines need just the last position.
                if stack > 1 {
                    p.history.copy_within(..stack.min(8) as usize - 1, 1);
                }
                let life_before_step = p.life_remaining;
                p.advance(force);
                if !movement_stages.is_empty() || squeeze_scale != 0.0 {
                    apply_movement_stages(
                        &mut p.position,
                        p.movement_axis,
                        life_before_step,
                        p.life_initial,
                        movement_stages,
                        squeeze_scale,
                        time_sec,
                    );
                }
                if !p.is_spark
                    && let Some(ref collide) = self.config.collide_plane
                {
                    let plane_d = dot3(collide.plane_offset, collide.plane_axis);
                    let prev_dist = dot3(p.history[0], collide.plane_axis) - plane_d;
                    let curr_dist = dot3(p.position, collide.plane_axis) - plane_d;
                    if prev_dist >= 0.0 && curr_dist <= 0.0 {
                        let denom = prev_dist - curr_dist;
                        let hit_pos = if denom != 0.0 {
                            let t = (prev_dist - 0.1) / denom;
                            std::array::from_fn(|k| {
                                (p.history[0][k] - p.position[k]) * t + p.position[k]
                            })
                        } else {
                            p.position
                        };
                        p.position = hit_pos;
                        p.life_remaining = 0;
                        if collide.num_sparks != 0 {
                            pending_sparks.push(hit_pos);
                        }
                    }
                }
                true
            });
            pending_sparks
        };
        let primary_count = self.particles.len() - spark_count;
        // The trace locates the primary emission. Collision sparks are
        // generated immediately before it, consuming 17 rolls apiece.
        if let Some(draws) = self.replay_draws.take() {
            let sparks = self.config.collide_plane.as_ref().map_or(0, |c| {
                (pending_sparks.len() * c.num_sparks)
                    .min((self.config.total_particles * c.num_sparks).saturating_sub(spark_count))
            });
            *rng = MsvcrtRandom::seeded(1);
            for _ in 0..(draws as usize).saturating_sub(17 * sparks) { rng.next_value(); }
        }
        if !pending_sparks.is_empty() && let Some(collide) = self.config.collide_plane.clone() {
            let max_sparks = self.config.total_particles.saturating_mul(collide.num_sparks);
            let mut available = max_sparks.saturating_sub(spark_count);
            for hit_pos in pending_sparks.into_iter().rev() {
                let count = available.min(collide.num_sparks);
                for _ in 0..count {
                    self.spawn_spark(hit_pos, &collide.sparks, rng);
                }
                available -= count;
                if available == 0 { break; }
            }
        }
        if let Some(rem) = &mut self.emit_remaining {
            *rem -= dt;
            if *rem <= 0.0 { return; }
        }
        let mut replay = self.replay_seed.take().map(MsvcrtRandom::seeded);
        let rng = replay.as_mut().unwrap_or(rng);
        let extra = signed_count(rng, self.config.var_emits);
        let mut emits = self.config.emits.saturating_add(extra).max(0) as usize;
        if let Some(max_total) = self.max_total_emits {
            emits = emits.min(max_total.saturating_sub(self.emitted_total));
            self.emitted_total += emits;
        }
        let room = self.config.total_particles.saturating_sub(primary_count);
        for _ in 0..emits.min(room) {
            self.spawn_one(rng);
        }
    }
}

