//! Teleporter spray and scripted multi-stage particle spray simulation.

use crate::renderer::formats::effector::parse_ui_effector_body;
use crate::renderer::formats::resource::{ShaderWave, parse_shader_wave};
use super::gl::{GL_ONE_MINUS_SRC_ALPHA, GL_SRC_ALPHA};
use super::types::dot3;

/// Maximum number of `Move` stages per particle stage (`MAX_PART_MOVE_STAGES` in `RendOGL.dll`).
pub(super) const MAX_PART_MOVE_STAGES: usize = 4;

/// Movement stage kind matching `ParseParticleMovementStage` (`0x2002ea70`) and
/// `ApplyParticleMovementStages` (`0x2002d380`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ParticleMovementKind {
    /// `0`: global-time waveform displacement along `movement_axis`.
    Wave,
    /// `1`: global-time waveform rotation (degrees) around `movement_axis`.
    Whirl,
    /// `2`: remaining/initial-life waveform scaling of `position.x` and `position.y` (z unchanged).
    Squeeze,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ParticleMovementStage {
    pub(super) kind: ParticleMovementKind,
    pub(super) waveform: ShaderWave,
}

/// Rotate `vec` around `axis` by `angle_deg` degrees (Rodrigues formula).
/// Normalizes `axis` so unnormalized `VarDir` vectors (e.g. `Energy_Cloud_Yellow`)
/// rotate cleanly without the OG `SubtractScaledAxisComponent` (`0x20001cf0`) scale bug.
fn rotate_vector_around_axis(axis: [f32; 3], vec: [f32; 3], angle_deg: f32) -> [f32; 3] {
    if axis == [0., 0., 1.] {
        // 20001bf9 uses double constants for radians. The rotation matrix
        // stores f32 coefficients, then 20001cba rounds each dot product once.
        let (s, c) = super::render_surfaces::axis_sin_cos(angle_deg);
        let (s, c) = (f64::from(s), f64::from(c));
        let [x, y, z] = vec.map(f64::from);
        return [(x * c - y * s) as f32, (x * s + y * c) as f32, z as f32];
    }
    let len_sq = axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2];
    if len_sq < 1e-12 || !len_sq.is_finite() {
        return vec;
    }
    let inv_len = 1.0 / len_sq.sqrt();
    let k = [axis[0] * inv_len, axis[1] * inv_len, axis[2] * inv_len];
    let (s, c) = angle_deg.to_radians().sin_cos();
    let cross = [
        k[1] * vec[2] - k[2] * vec[1],
        k[2] * vec[0] - k[0] * vec[2],
        k[0] * vec[1] - k[1] * vec[0],
    ];
    let k_dot_v = k[0] * vec[0] + k[1] * vec[1] + k[2] * vec[2];
    let one_minus_c = 1.0 - c;
    [
        vec[0] * c + cross[0] * s + k[0] * k_dot_v * one_minus_c,
        vec[1] * c + cross[1] * s + k[1] * k_dot_v * one_minus_c,
        vec[2] * c + cross[2] * s + k[2] * k_dot_v * one_minus_c,
    ]
}

fn apply_movement_stages(
    position: &mut [f32; 3],
    movement_axis: [f32; 3],
    life_remaining: i32,
    life_initial: i32,
    stages: &[ParticleMovementStage],
    squeeze_scale: f32,
    time_sec: f32,
) {
    for stage in stages {
        // Wave and Whirl both use EvaluateEffectorWaveformAtGlobalTime.
        let global_wave = || {
            let wave = stage.waveform;
            if matches!(wave.kind, crate::renderer::formats::resource::ShaderWaveKind::Sin) {
                let phase = f64::from(time_sec) * f64::from(wave.freq) + f64::from(wave.phase);
                let index = (phase * 1024.).round_ties_even() as i64 & 1023;
                super::WAVE_SINE[index as usize].mul_add(wave.amp, wave.base)
            } else {
                wave.eval(time_sec)
            }
        };
        match stage.kind {
            ParticleMovementKind::Wave => {
                let s = global_wave();
                for i in 0..3 {
                    position[i] = s.mul_add(movement_axis[i], position[i]);
                }
            }
            ParticleMovementKind::Whirl => {
                let angle_deg = global_wave();
                *position = rotate_vector_around_axis(movement_axis, *position, angle_deg);
            }
            ParticleMovementKind::Squeeze => {
                // OG EvaluateEffectorWaveformAtInput (0x20042050) with life_remaining / life_initial.
                // OG x87 store at 0x2002d472 restores original z, so only x and y scale.
                let life_ratio = if life_initial > 0 {
                    life_remaining as f32 / life_initial as f32
                } else {
                    0.0
                };
                let s = stage.waveform.eval(life_ratio);
                position[0] *= s;
                position[1] *= s;
            }
        }
    }
    if squeeze_scale != 0.0 && life_initial > 0 {
        let s = (life_remaining as f32 / life_initial as f32) * squeeze_scale;
        position[0] *= s;
        position[1] *= s;
    }
}

#[derive(Clone, Debug)]
pub(super) struct TeleporterParticle {
    pub(super) origin: [f32; 3],
    pub(super) position: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) color: [f32; 4],
    pub(super) color_delta: [f32; 4],
    pub(super) size: f32,
    pub(super) size_delta: f32,
    pub(super) life_remaining: i32,
}

#[derive(Clone, Debug)]
pub(super) struct TeleporterSpray {
    pub(super) emitter_origin: [f32; 3],
    pub(super) particles: Vec<TeleporterParticle>,
    pub(super) rng: u32,
    pub(super) accum_dt: f32,
}

impl TeleporterSpray {
    pub(super) fn new(emitter_origin: [f32; 3], seed: u32) -> Self {
        Self {
            emitter_origin,
            particles: Vec::with_capacity(22),
            rng: seed.max(1),
            accum_dt: 0.0,
        }
    }

    pub(super) fn next_signed(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x & 0x7fff) as f32 / 16383.5) - 1.0
    }

    pub(super) fn spawn_one(&mut self) {
        if self.particles.len() >= 22 {
            return;
        }
        let origin = [
            self.next_signed() * 14.0,
            self.next_signed() * 14.0,
            self.next_signed() * 16.0,
        ];
        let life = (200.0 + self.next_signed() * 200.0).round().max(1.0) as i32;
        let inv_life = 1.0 / life as f32;
        let start_color = [0.6, 0.6, 1.0, 1.0];
        let end_color = [0.6, 0.6, 1.0, 0.7];
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let size = (5.0 + self.next_signed() * 1.5).max(0.5);
        let end_size = (5.0 + self.next_signed() * 1.5).max(0.5);
        self.particles.push(TeleporterParticle {
            origin,
            position: origin,
            velocity: [0.0; 3],
            color: start_color,
            color_delta,
            size,
            size_delta: (end_size - size) * inv_life,
            life_remaining: life,
        });
    }

    /// Exact RendOGL `AdvanceParticleMotion` + `ApplyParticleMovementStages` (`Whirl`)
    /// for `teleporter.ses`: `Force (0 0 0.001)`, `Sin(Amp=1500, Freq=0.1)` around `(0 0 1)`.
    pub(super) fn step(&mut self, dt: f32, time_sec: f32) {
        const TICK_SEC: f32 = 1.0 / 60.0;
        self.accum_dt = (self.accum_dt + dt).min(0.25);
        while self.accum_dt >= TICK_SEC {
            self.accum_dt -= TICK_SEC;
            let angle_rad = (1500.0 * (time_sec * 0.1 * std::f32::consts::TAU).sin()).to_radians();
            let (sin_a, cos_a) = angle_rad.sin_cos();
            let mut idx = 0;
            while idx < self.particles.len() {
                let p = &mut self.particles[idx];
                if p.life_remaining <= 0 {
                    self.particles.swap_remove(idx);
                    continue;
                }
                for axis in 0..3 {
                    p.origin[axis] += p.velocity[axis];
                }
                p.position = [
                    p.origin[0] * cos_a - p.origin[1] * sin_a,
                    p.origin[0] * sin_a + p.origin[1] * cos_a,
                    p.origin[2],
                ];
                p.velocity[2] += 0.001;
                for c in 0..4 {
                    p.color[c] += p.color_delta[c];
                }
                p.size += p.size_delta;
                p.life_remaining -= 1;
                idx += 1;
            }
            let emits = (12.0 + self.next_signed() * 10.0).round().max(0.0) as usize;
            for _ in 0..emits {
                if self.particles.len() >= 22 {
                    break;
                }
                self.spawn_one();
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ParticleSprayMode {
    Points,
    Lines,
    PolySegs,
    Polygons,
    Beam,
}

#[derive(Clone, Debug)]
pub(super) struct ParticleStageConfig {
    pub(super) mode: ParticleSprayMode,
    pub(super) smooth: bool,
    pub(super) yaw: f32,
    pub(super) var_yaw: f32,
    pub(super) pitch: f32,
    pub(super) var_pitch: f32,
    pub(super) speed: f32,
    pub(super) var_speed: f32,
    pub(super) life: i32,
    pub(super) var_life: i32,
    pub(super) start_color: [f32; 4],
    pub(super) var_start_color: [f32; 4],
    pub(super) end_color: [f32; 4],
    pub(super) var_end_color: [f32; 4],
    pub(super) force: [f32; 3],
    pub(super) size: f32,
    pub(super) start_size: f32,
    pub(super) var_start_size: f32,
    pub(super) end_size: f32,
    pub(super) var_end_size: f32,
    pub(super) segm_offs: f32,
    pub(super) segms_max: usize,
    pub(super) stack_size: i32,
    pub(super) squeeze_scale: f32,
    pub(super) movement_axis_base: [f32; 3],
    pub(super) movement_axis_variation: [f32; 3],
    pub(super) movement_stages: Vec<ParticleMovementStage>,
}

impl Default for ParticleStageConfig {
    fn default() -> Self {
        Self {
            mode: ParticleSprayMode::Points,
            smooth: false,
            yaw: 0.0,
            var_yaw: 0.0,
            pitch: 0.0,
            var_pitch: 0.0,
            speed: 0.0,
            var_speed: 0.0,
            life: 60,
            var_life: 0,
            start_color: [1.0; 4],
            var_start_color: [0.0; 4],
            end_color: [1.0, 1.0, 1.0, 0.0],
            var_end_color: [0.0; 4],
            force: [0.0; 3],
            size: 1.0,
            start_size: 1.0,
            var_start_size: 0.0,
            end_size: 1.0,
            var_end_size: 0.0,
            segm_offs: 0.25,
            segms_max: 1,
            stack_size: 1,
            squeeze_scale: 0.0,
            movement_axis_base: [0.0; 3],
            movement_axis_variation: [0.0; 3],
            movement_stages: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ParticleCollidePlane {
    pub(super) plane_axis: [f32; 3],
    pub(super) plane_offset: [f32; 3],
    pub(super) num_sparks: usize,
    pub(super) sparks: ParticleStageConfig,
}

#[derive(Clone, Debug)]
pub(super) struct ParticleSprayConfig {
    pub(super) mode: ParticleSprayMode,
    pub(super) sort_order: i32,
    pub(super) smooth: bool,
    pub(super) no_mipmaps: bool,
    pub(super) fixed_rgba: Option<[f32; 4]>,
    pub(super) start_pos: [f32; 3],
    pub(super) var_start_pos: [f32; 3],
    pub(super) total_particles: usize,
    pub(super) emits: i32,
    pub(super) var_emits: i32,
    pub(super) yaw: f32,
    pub(super) var_yaw: f32,
    pub(super) pitch: f32,
    pub(super) var_pitch: f32,
    pub(super) speed: f32,
    pub(super) var_speed: f32,
    pub(super) life: i32,
    pub(super) var_life: i32,
    pub(super) start_color: [f32; 4],
    pub(super) var_start_color: [f32; 4],
    pub(super) end_color: [f32; 4],
    pub(super) var_end_color: [f32; 4],
    pub(super) force: [f32; 3],
    pub(super) size: f32,
    pub(super) start_size: f32,
    pub(super) var_start_size: f32,
    pub(super) end_size: f32,
    pub(super) var_end_size: f32,
    pub(super) segm_offs: f32,
    pub(super) segms_max: usize,
    pub(super) stack_size: i32,
    pub(super) squeeze_scale: f32,
    pub(super) movement_axis_base: [f32; 3],
    pub(super) movement_axis_variation: [f32; 3],
    pub(super) movement_stages: Vec<ParticleMovementStage>,
    pub(super) collide_plane: Option<ParticleCollidePlane>,
    pub(super) emitter_life: Option<f32>,
    pub(super) texture_name: Option<Vec<u8>>,
    pub(super) sequence: Option<crate::renderer::formats::effector::TextureSequence>,
    pub(super) blend_src: u32,
    pub(super) blend_dst: u32,
}

use crate::engine::runtime::MsvcrtRandom;

// RendOGL 2002d4a0, scale at 2009028c. Vector arguments are drawn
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
        self.size = (self.size + self.size_delta).max(0.0);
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
                pad = pad.max(p.size);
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
        let yaw_deg = base_yaw + self.config.yaw + if beam { 0. } else { signed(rng) * self.config.var_yaw };
        let pitch_deg = -(self.config.pitch + if beam { 0. } else { signed(rng) * self.config.var_pitch });
        let axis = variation::<3>(rng);
        let (sp, cp) = pitch_deg.to_radians().sin_cos();
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        // 0x2002d965 keeps speed on the x87 stack for all three products.
        let speed = f64::from(self.config.speed) + signed_wide(rng) * f64::from(self.config.var_speed);
        let local = [cp * cy, cp * sy, -sp].map(|v| (f64::from(v) * speed) as f32);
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
        let start_size = (self.config.start_size + signed(rng) * self.config.var_start_size).max(0.0);
        let end_size = (self.config.end_size + signed(rng) * self.config.var_end_size).max(0.0);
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

pub(super) fn parse_particle_spray_config(tokens: &[String]) -> Option<ParticleSprayConfig> {
    let effector = parse_ui_effector_body(tokens).ok()?;
    let spray = effector
        .client_effects
        .iter()
        .find(|ce| ce.name.eq_ignore_ascii_case("ParticleSpray"))?;
    let (blend_src, blend_dst) = if effector.blend_enabled {
        (effector.blend_src, effector.blend_dst)
    } else {
        (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)
    };
    // The UI parser rounds fixed colors. World batches truncate all four
    // channels, including the alpha supplied by a four-component RgbGen.
    let fixed_rgba = tokens.windows(8).find_map(|w| {
        if w[0] != "rgbgen" || w[1] != "fixed" || w[2] != "(" || w[7] != ")" { return None; }
        let mut rgba = [0.; 4];
        for (dst, token) in rgba.iter_mut().zip(&w[3..7]) {
            *dst = f32::from((token.parse::<f32>().ok()? * 255.) as u8) / 255.;
        }
        Some(rgba)
    });
    let mut cfg = ParticleSprayConfig {
        fixed_rgba,
        mode: ParticleSprayMode::Points,
        sort_order: effector.sort_order,
        smooth: false,
        no_mipmaps: effector.no_mipmaps,
        start_pos: [0.0; 3],
        var_start_pos: [0.0; 3],
        total_particles: 30,
        emits: 1,
        var_emits: 0,
        yaw: 0.0,
        var_yaw: 0.0,
        pitch: 0.0,
        var_pitch: 0.0,
        speed: 0.0,
        var_speed: 0.0,
        life: 60,
        var_life: 0,
        start_color: [1.0; 4],
        var_start_color: [0.0; 4],
        end_color: [1.0, 1.0, 1.0, 0.0],
        var_end_color: [0.0; 4],
        force: [0.0; 3],
        size: 1.0,
        start_size: 1.0,
        var_start_size: 0.0,
        end_size: 1.0,
        var_end_size: 0.0,
        segm_offs: 0.25,
        segms_max: 1,
        stack_size: 1,
        squeeze_scale: 0.0,
        movement_axis_base: [0.0; 3],
        movement_axis_variation: [0.0; 3],
        movement_stages: Vec::new(),
        collide_plane: None,
        emitter_life: None,
        texture_name: effector.texture_name.clone(),
        sequence: effector.sequence.clone(),
        blend_src,
        blend_dst,
    };

    pub(super) fn read_scalar(tokens: &[String], i: &mut usize) -> Option<f32> {
        if tokens.get(*i + 1).map(String::as_str) == Some("=") {
            *i += 2;
        } else {
            *i += 1;
        }
        tokens.get(*i)?.parse::<f32>().ok().filter(|v| v.is_finite())
    }
    pub(super) fn read_vec3(tokens: &[String], i: &mut usize) -> Option<[f32; 3]> {
        if tokens.get(*i + 1).map(String::as_str) != Some("(") {
            return None;
        }
        let x = tokens.get(*i + 2)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let y = tokens.get(*i + 3)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let z = tokens.get(*i + 4)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        *i += 5;
        Some([x, y, z])
    }
    pub(super) fn read_vec4(tokens: &[String], i: &mut usize) -> Option<[f32; 4]> {
        if tokens.get(*i + 1).map(String::as_str) != Some("(") {
            return None;
        }
        let r = tokens.get(*i + 2)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let g = tokens.get(*i + 3)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let b = tokens.get(*i + 4)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let a = tokens.get(*i + 5)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        *i += 6;
        Some([r, g, b, a])
    }

    pub(super) fn parse_stage_block(st: &[String], open_idx: usize) -> (ParticleStageConfig, bool, usize) {
        let mut stage = ParticleStageConfig::default();
        if st[open_idx - 1].eq_ignore_ascii_case("particle") {
            // RendOGL 0x2002c9c0 initializes the primary stage before parsing.
            stage.var_yaw = 360.;
            stage.pitch = 90.;
            stage.var_pitch = 40.;
            stage.speed = 0.05;
            stage.var_speed = 0.01;
            stage.var_life = 15;
            stage.start_color = [0.6, 0.6, 0.8, 1.0];
            stage.end_color = [0.0, 0.0, 0.8, 0.1];
            stage.var_start_color = [0.1; 4];
            stage.var_end_color = [0.1, 0.1, 0.2, 0.1];
            stage.force[2] = -0.001;
        }
        let mut has_mode = false;
        let mut j = open_idx + 1;
        let mut depth = 1usize;
        while j < st.len() && depth > 0 {
            let pt = st[j].as_str();
            if pt == "(" { depth += 1; }
            else if pt == ")" { depth -= 1; }
            else if depth == 1 {
                if pt.eq_ignore_ascii_case("points") {
                    stage.mode = ParticleSprayMode::Points;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("lines") {
                    stage.mode = ParticleSprayMode::Lines;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("polysegs") {
                    stage.mode = ParticleSprayMode::PolySegs;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("polygons") {
                    stage.mode = ParticleSprayMode::Polygons;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("beam") {
                    stage.mode = ParticleSprayMode::Beam;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("smooth") {
                    stage.smooth = true;
                } else if pt.eq_ignore_ascii_case("yaw") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.yaw = v; }
                } else if pt.eq_ignore_ascii_case("varyaw") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_yaw = v; }
                } else if pt.eq_ignore_ascii_case("pitch") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.pitch = v; }
                } else if pt.eq_ignore_ascii_case("varpitch") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_pitch = v; }
                } else if pt.eq_ignore_ascii_case("speed") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.speed = v; }
                } else if pt.eq_ignore_ascii_case("varspeed") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_speed = v; }
                } else if pt.eq_ignore_ascii_case("life") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.life = v.round().max(1.0) as i32; }
                } else if pt.eq_ignore_ascii_case("varlife") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_life = v.round().max(0.0) as i32; }
                } else if pt.eq_ignore_ascii_case("startcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.start_color = v; }
                } else if pt.eq_ignore_ascii_case("varstartcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.var_start_color = v; }
                } else if pt.eq_ignore_ascii_case("endcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.end_color = v; }
                } else if pt.eq_ignore_ascii_case("varendcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.var_end_color = v; }
                } else if pt.eq_ignore_ascii_case("force") {
                    if let Some(v) = read_vec3(st, &mut j) { stage.force = v; }
                } else if pt.eq_ignore_ascii_case("size") {
                    if let Some(v) = read_scalar(st, &mut j) {
                        stage.size = v.max(0.5);
                        stage.start_size = v.max(0.0);
                        stage.end_size = v.max(0.0);
                    }
                } else if pt.eq_ignore_ascii_case("startsize") {
                    if let Some(v) = read_scalar(st, &mut j) {
                        stage.size = v.max(0.5);
                        stage.start_size = v.max(0.0);
                    }
                } else if pt.eq_ignore_ascii_case("varstartsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_start_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("endsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.end_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("varendsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_end_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("segmoffs") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.segm_offs = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("segmsmax") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.segms_max = v.round().max(1.0) as usize; }
                } else if pt.eq_ignore_ascii_case("stacksize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.stack_size = v.round() as i32; }
                } else if pt.eq_ignore_ascii_case("squeeze") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.squeeze_scale = v; }
                } else if pt.eq_ignore_ascii_case("dir") {
                    if let Some(v) = read_vec3(st, &mut j) { stage.movement_axis_base = v; }
                } else if pt.eq_ignore_ascii_case("vardir") {
                    if let Some(v) = read_vec3(st, &mut j) { stage.movement_axis_variation = v; }
                } else if pt.eq_ignore_ascii_case("move") && st.get(j + 1).map(String::as_str) == Some("(") {
                    let mut m = j + 2;
                    let mut mdepth = 1usize;
                    let mut parsed_stage: Option<ParticleMovementStage> = None;
                    while m < st.len() && mdepth > 0 {
                        let mt = st[m].as_str();
                        if mt == "(" {
                            mdepth += 1;
                        } else if mt == ")" {
                            mdepth -= 1;
                        } else if mdepth == 1 {
                            if mt.eq_ignore_ascii_case("dir") {
                                if let Some(v) = read_vec3(st, &mut m) {
                                    stage.movement_axis_base = v;
                                }
                            } else if mt.eq_ignore_ascii_case("vardir") {
                                if let Some(v) = read_vec3(st, &mut m) {
                                    stage.movement_axis_variation = v;
                                }
                            } else if mt.eq_ignore_ascii_case("type") {
                                if st.get(m + 1).map(String::as_str) == Some("=") {
                                    m += 1;
                                }
                                let kind = st.get(m + 1).and_then(|s| {
                                    if s.eq_ignore_ascii_case("wave") {
                                        Some(ParticleMovementKind::Wave)
                                    } else if s.eq_ignore_ascii_case("whirl") {
                                        Some(ParticleMovementKind::Whirl)
                                    } else if s.eq_ignore_ascii_case("squeeze") {
                                        Some(ParticleMovementKind::Squeeze)
                                    } else {
                                        None
                                    }
                                });
                                m += 1;
                                if let Some(k) = kind
                                    && st.get(m + 1).map(String::as_str) == Some("(")
                                {
                                    let mut w = m + 2;
                                    let mut wdepth = 1usize;
                                    let mut wf: Option<ShaderWave> = None;
                                    while w < st.len() && wdepth > 0 {
                                        let wt = st[w].as_str();
                                        if wt == "(" {
                                            wdepth += 1;
                                        } else if wt == ")" {
                                            wdepth -= 1;
                                        } else if wdepth == 1
                                            && wt.eq_ignore_ascii_case("waveform")
                                            && st.get(w + 1).map(String::as_str) == Some("(")
                                        {
                                            let body_start = w + 2;
                                            let mut body_end = body_start;
                                            let mut fdepth = 1usize;
                                            while body_end < st.len() && fdepth > 0 {
                                                if st[body_end] == "(" {
                                                    fdepth += 1;
                                                } else if st[body_end] == ")" {
                                                    fdepth -= 1;
                                                }
                                                body_end += 1;
                                            }
                                            if fdepth == 0 {
                                                wf = parse_shader_wave(&st[body_start..body_end - 1]);
                                            }
                                            w = body_end;
                                            continue;
                                        }
                                        w += 1;
                                    }
                                    if let Some(waveform) = wf {
                                        parsed_stage = Some(ParticleMovementStage { kind: k, waveform });
                                    }
                                    m = w;
                                    continue;
                                }
                            }
                        }
                        m += 1;
                    }
                    if let Some(ms) = parsed_stage
                        && stage.movement_stages.len() < MAX_PART_MOVE_STAGES
                    {
                        stage.movement_stages.push(ms);
                    }
                    j = m;
                    continue;
                }
            }
            j += 1;
        }
        (stage, has_mode, j)
    }

    let mut has_supported_mode = false;
    let st = &spray.tokens;
    let mut i = 0;
    while i < st.len() {
        let tok = st[i].as_str();
        if tok.eq_ignore_ascii_case("startpos") {
            if let Some(v) = read_vec3(st, &mut i) { cfg.start_pos = v; }
        } else if tok.eq_ignore_ascii_case("varstartpos") {
            if let Some(v) = read_vec3(st, &mut i) { cfg.var_start_pos = v; }
        } else if tok.eq_ignore_ascii_case("totalparticles") {
            if let Some(v) = read_scalar(st, &mut i) {
                cfg.total_particles = (v.round().max(1.0) as usize).min(2048);
            }
        } else if tok.eq_ignore_ascii_case("emits") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.emits = v.round().max(0.0) as i32; }
        } else if tok.eq_ignore_ascii_case("varemits") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.var_emits = v.round().max(0.0) as i32; }
        } else if tok.eq_ignore_ascii_case("life") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.emitter_life = Some(v); }
        } else if tok.eq_ignore_ascii_case("particle") && st.get(i + 1).map(String::as_str) == Some("(") {
            let (stage, has_mode, next_i) = parse_stage_block(st, i + 1);
            if has_mode {
                has_supported_mode = true;
            }
            cfg.mode = stage.mode;
            cfg.smooth = stage.smooth;
            cfg.yaw = stage.yaw;
            cfg.var_yaw = stage.var_yaw;
            cfg.pitch = stage.pitch;
            cfg.var_pitch = stage.var_pitch;
            cfg.speed = stage.speed;
            cfg.var_speed = stage.var_speed;
            cfg.life = stage.life;
            cfg.var_life = stage.var_life;
            cfg.start_color = stage.start_color;
            cfg.var_start_color = stage.var_start_color;
            cfg.end_color = stage.end_color;
            cfg.var_end_color = stage.var_end_color;
            cfg.force = stage.force;
            cfg.size = stage.size;
            cfg.start_size = stage.start_size;
            cfg.var_start_size = stage.var_start_size;
            cfg.end_size = stage.end_size;
            cfg.var_end_size = stage.var_end_size;
            cfg.segm_offs = stage.segm_offs;
            cfg.segms_max = stage.segms_max;
            cfg.stack_size = stage.stack_size;
            cfg.squeeze_scale = stage.squeeze_scale;
            cfg.movement_axis_base = stage.movement_axis_base;
            cfg.movement_axis_variation = stage.movement_axis_variation;
            cfg.movement_stages = stage.movement_stages;
            i = next_i;
            continue;
        } else if tok.eq_ignore_ascii_case("collide")
            && st.get(i + 1).is_some_and(|s| s.eq_ignore_ascii_case("plane"))
            && st.get(i + 2).map(String::as_str) == Some("(")
        {
            let mut plane = ParticleCollidePlane {
                plane_axis: [0.0, 0.0, -1.0],
                plane_offset: [0.0, 0.0, 0.0],
                num_sparks: 4,
                sparks: ParticleStageConfig::default(),
            };
            let mut j = i + 3;
            let mut depth = 1usize;
            while j < st.len() && depth > 0 {
                let ct = st[j].as_str();
                if ct == "(" { depth += 1; }
                else if ct == ")" { depth -= 1; }
                else if depth == 1 {
                    if ct.eq_ignore_ascii_case("planeaxis") {
                        if let Some(v) = read_vec3(st, &mut j) { plane.plane_axis = v; }
                    } else if ct.eq_ignore_ascii_case("planeoffs") {
                        if let Some(v) = read_vec3(st, &mut j) { plane.plane_offset = v; }
                    } else if ct.eq_ignore_ascii_case("numsparks") {
                        if let Some(v) = read_scalar(st, &mut j) { plane.num_sparks = v.round().max(0.0) as usize; }
                    } else if ct.eq_ignore_ascii_case("sparks") && st.get(j + 1).map(String::as_str) == Some("(") {
                        let (sparks_stage, _, next_j) = parse_stage_block(st, j + 1);
                        plane.sparks = sparks_stage;
                        j = next_j;
                        continue;
                    }
                }
                j += 1;
            }
            cfg.collide_plane = Some(plane);
            i = j;
            continue;
        }
        i += 1;
    }

    has_supported_mode.then_some(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::formats::effector::tokenize_effector_script;
    use crate::renderer::formats::resource::ShaderWaveKind;

    #[test]
    fn zero_roll_keeps_extended_precision_until_lifetime_truncation() {
        assert_eq!(MsvcrtRandom::seeded(20057).next_value(), 0);
        assert_eq!(signed_count(&mut MsvcrtRandom::seeded(20057), 5), -4);
    }

    #[test]
    fn effectlab_lines_hit_the_pedestal_and_emit_three_points_each() {
        let script = include_str!("../../../effectlab/LabSprays.ses");
        let mut effects = script.split(".Effector").skip(1);
        let parse = |body: &str| {
            let body = body.split_once('(').unwrap().1.rsplit_once(')').unwrap().0;
            let tokens = tokenize_effector_script(body.as_bytes()).unwrap();
            parse_particle_spray_config(&tokens).unwrap()
        };
        let mut cfg = parse(effects.next().unwrap());
        assert_eq!(cfg.mode, ParticleSprayMode::Lines);
        assert_eq!((cfg.var_yaw, cfg.var_pitch, cfg.var_speed), (360., 40., 0.01));
        // Isolate plane clipping with a pair of straight, constant-speed lines.
        cfg.var_pitch = 0.;
        cfg.var_speed = 0.;
        cfg.var_life = 0;
        cfg.force = [0.; 3];
        assert_eq!(cfg.collide_plane.as_ref().unwrap().sparks.mode, ParticleSprayMode::Points);
        let mut spray = ParticleSprayInstance::new([0., 0., 120.], 270., cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        for frame in 0..24 {
            spray.step_with_time(0.05, frame as f32 * 0.05, &mut rng);
            let sparks: Vec<_> = spray.particles.iter().filter(|p| p.is_spark).collect();
            if !sparks.is_empty() {
                assert_eq!(sparks.len(), 6);
                // The collision routine places sparks 0.1 below the previous
                // sample (z=60) on this four-unit step ending at z=56.
                assert!(sparks.iter().all(|p|
                    (p.position[2] + spray.emitter_origin[2] - 59.9).abs() < 0.001));
                assert_eq!(parse(effects.next().unwrap()).mode, ParticleSprayMode::Beam);
                return;
            }
        }
        panic!("no impacts in the first 24 frames");
    }

    #[test]
    fn spray_culling_keeps_billboard_edges_and_old_trail_endpoints() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' ( TotalParticles = 2 Emits = 2
            Particle ( PolySegs StackSize = 3 Life = 10 StartSize = 4 ) )
          Layer '0' ( Map = Lens/31 )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([-20., 0., 0.], 0., cfg);
        let planes = |lo, hi| super::super::render::aabb_outside_frustum(&[[1., 0., 0., 0.]; 4], lo, hi);
        let mut rng = MsvcrtRandom::seeded(1);
        spray.step_with_time(0.05, 0.05, &mut rng);
        assert!(spray.outside_view(&planes));
        spray.particles[1].history[2][0] = 25.;
        assert!(!spray.outside_view(&planes));
        spray.config.mode = ParticleSprayMode::Lines;
        assert!(spray.outside_view(&planes));
        spray.particles[1].history[0][0] = 25.;
        assert!(!spray.outside_view(&planes));
        spray.config.mode = ParticleSprayMode::Polygons;
        assert!(spray.outside_view(&planes));
        spray.particles[1].position[0] = 19.;
        assert!(!spray.outside_view(&planes));
        spray.emitter_origin[0] = 10.;
        assert!(!spray.outside_view(&planes));
    }

    #[test]
    fn simple_spray_matches_general_update_through_expiry_and_refill() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' ( TotalParticles = 50 Emits = 9 VarEmits = 7
            Particle ( Lines Pitch = -90 Speed = 4 Life = 8 VarLife = 5
                       StartSize = 2 EndSize = 1 Force (0 0 -2) ) )
          Layer '0' ( Map = $whiteimage )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut simple = ParticleSprayInstance::new([0.; 3], 0., cfg);
        let mut general = simple.clone();
        general.config.stack_size = 2;
        let mut a = MsvcrtRandom::seeded(1);
        let mut b = MsvcrtRandom::seeded(1);
        for frame in 0..50 {
            simple.step_with_time(0.05, frame as f32 * 0.05, &mut a);
            general.step_with_time(0.05, frame as f32 * 0.05, &mut b);
            assert_eq!(a, b);
            assert_eq!(simple.particles.len(), general.particles.len());
            for (p, q) in simple.particles.iter().zip(&general.particles) {
                assert_eq!(p.position, q.position);
                assert_eq!(p.history[0], q.history[0]);
                assert_eq!(p.color, q.color);
                assert_eq!(p.size, q.size);
                assert_eq!(p.life_remaining, q.life_remaining);
            }
        }
    }

    #[test]
    fn spray_expiry_keeps_survivors_in_spawn_order() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' ( TotalParticles = 4 Emits = 4
            Particle ( Lines Life = 10 Speed = 0 ) )
          Layer '0' ( Map = $whiteimage )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([0.; 3], 0., cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        spray.step_with_time(0.05, 0.05, &mut rng);
        for (i, p) in spray.particles.iter_mut().enumerate() {
            p.position[0] = i as f32 + 1.;
        }
        spray.particles[0].life_remaining = 0;
        spray.step_with_time(0.05, 0.1, &mut rng);
        let draw_order: Vec<_> = spray.particles.iter().rev().map(|p| p.history[0][0]).collect();
        assert_eq!(draw_order, [0., 4., 3., 2.]);
    }

    #[test]
    fn spray_capacity_counts_live_sparks_separately_and_preserves_rng() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 2 Emits = 5 VarEmits = 0 StartPos (0 0 1)
            Particle ( Lines Pitch = -90 Speed = 2 Life = 10 )
            Collide Plane ( PlaneAxis (0 0 1) PlaneOffs (0 0 0) NumSparks = 2
                            Sparks ( Points Life = 20 ) )
          )
          Layer '0' ( Map = $whiteimage )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        for (frame, sparks) in [0, 4, 4, 4].into_iter().enumerate() {
            spray.step_with_time(0.05, frame as f32 * 0.05, &mut rng);
            assert_eq!(spray.particles.iter().filter(|p| p.is_spark).count(), sparks);
            assert_eq!(spray.particles.len(), 2 + sparks);
        }
        // One VarEmits draw per frame, 20 per primary and 17 per spark.
        // Rejected bursts must not advance the random stream.
        let mut expected = MsvcrtRandom::seeded(1);
        for _ in 0..4 + 4 * 20 + 4 * 17 {
            expected.next_value();
        }
        assert_eq!(rng, expected);
    }

    #[test]
    fn traced_spray_uses_fixed_layer_bytes_and_consumes_seed_once() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 4 Emits = 1 VarStartPos (256 256 0)
            Particle ( PolySegs Life = 30 StartSize = 2 EndSize = 2 )
          )
          Layer '0' ( Map = basic/particle04 RgbGen 'Fixed' (0 0.7 0.2 0.5) )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        assert_eq!(cfg.fixed_rgba, Some([0., 178./255., 51./255., 127./255.]));
        let mut spray = ParticleSprayInstance::new([0.; 3], 270., cfg);
        let mut fallback = MsvcrtRandom::seeded(1);
        spray.replay_seed = Some(42);
        spray.step_with_time(0.05, 0.05, &mut fallback);
        assert_eq!(fallback, MsvcrtRandom::seeded(1));
        assert!(spray.replay_seed.is_none());
        spray.step_with_time(0.05, 0.1, &mut fallback);
        assert_ne!(fallback, MsvcrtRandom::seeded(1));
    }

    #[test]
    fn polysegs_use_render_frames_and_oldest_stack_position() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 1 Emits = 1 VarStartPos (2 2 1)
            Particle ( PolySegs Speed = 2 Life = 12 VarLife = 3
                       StartSize = 10 EndSize = 10 StackSize = 2 SegmOffs = 0.125 SegmsMax = 20 )
          )
          Layer '0' ( Map = Lens/31 Blend 'ONE ONE' )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut spray = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
        let mut rng = MsvcrtRandom::seeded(1);
        spray.step_with_time(0.05, 0.05, &mut rng);
        let p = &spray.particles[0];
        let start = p.position;
        // Draw 1 is VarEmits, 2..4 are Z/Y/X, 19 is lifetime.
        let scale = f32::from_bits(0x3880_0200);
        assert_eq!(start, [10117.0 * scale * 2.0, -10049.0 * scale * 2.0, 2084.0 * scale]);
        assert_eq!(p.life_remaining, 10);
        assert_eq!(rng.next_value(), 14604);
        spray.step_with_time(0.001, 0.051, &mut rng);
        spray.step_with_time(0.1, 0.151, &mut rng);
        let p = &spray.particles[0];
        assert_eq!(p.life_remaining, 8);
        let (origin, _, count) = p.segments(2, 0.125, 20);
        assert_eq!(origin, start);
        assert_eq!(count, 3);
        assert_eq!(p.segments(1, 0.125, 20).2, 2);
    }

    #[test]
    fn spawn_spray_is_seeded_and_expires() {
        let tokens = tokenize_effector_script(br#"
          ClientEffect 'ParticleSpray' (
            TotalParticles = 8 Emits = 8 Life = -1 VarStartPos (8 8 8)
            Particle ( Polygons Life = 18 VarLife = 0 StartColor (0 1 0 1) VarStartColor (0 0 0 0) EndColor (0 1 0.5 1) )
          )
          Layer '0' ( Map = Lens/a03 Blend 'ONE ONE' RgbGen = FromClient )
        "#).unwrap();
        let cfg = parse_particle_spray_config(&tokens).unwrap();
        let mut a = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
        let mut b = a.clone();
        let mut rng = MsvcrtRandom::seeded(7);
        a.step_with_time(0.05, 0.0, &mut rng);
        b.step_with_time(0.05, 0.0, &mut MsvcrtRandom::seeded(7));
        assert_eq!(a.particles.len(), 8);
        assert_ne!(a.particles[0].position, a.particles[1].position);
        assert_eq!(a.particles[0].position, b.particles[0].position);
        assert_eq!(a.particles[0].color[1], 1.0);
        for _ in 0..19 { a.step_with_time(0.05, 0.0, &mut rng); }
        assert!(a.finished());
    }

    #[test]
    fn parses_energy_cloud_yellow_whirl_move_stage() {
        let script = br#"
          Params ( Sort = Additive Nomipmaps Cull = TwoSided )
          ClientEffect 'ParticleSpray' (
            TotalParticles = 12
            Emits = 1
            VarEmits = 1
            StartPos (0 0 0)
            VarStartPos (30 30 30)
            Particle (
              Polygons
              Yaw = 0 VarYaw = 360 Pitch = 0 VarPitch = 360
              Speed = 0 VarSpeed = 0 Life = 500 VarLife = 200
              StartColor (1 1 1 1) EndColor (0.5 0.5 0.5 0)
              Force (0 0 0)
              StartSize = 3.5 VarStartSize = 3 EndSize = 3.5 VarEndSize = 3
              Move (
                Dir (0 0 0)
                varDir (1 1 1)
                Type 'Whirl' (
                  WaveForm (
                    Type = Sin Level = 0 Amp = 1000 Phase = 0 Freq = 0.1
                  )
                )
              )
            )
          )
          Layer '0' ( Map = Lens/flare5 Blend 'ONE ONE' RgbGen = FromClient )
        "#;
        let tokens = tokenize_effector_script(script).unwrap();
        let cfg = parse_particle_spray_config(&tokens).expect("Energy_Cloud_Yellow config");
        assert_eq!(cfg.mode, ParticleSprayMode::Polygons);
        assert_eq!(cfg.movement_axis_base, [0.0, 0.0, 0.0]);
        assert_eq!(cfg.movement_axis_variation, [1.0, 1.0, 1.0]);
        assert_eq!(cfg.movement_stages.len(), 1);
        let stage = cfg.movement_stages[0];
        assert_eq!(stage.kind, ParticleMovementKind::Whirl);
        assert_eq!(stage.waveform.kind, ShaderWaveKind::Sin);
        assert_eq!(stage.waveform.base, 0.0);
        assert_eq!(stage.waveform.amp, 1000.0);
        assert_eq!(stage.waveform.phase, 0.0);
        assert_eq!(stage.waveform.freq, 0.1);

        let mut inst = ParticleSprayInstance::new([0.0, -3032.0, -372.0], 0.0, cfg);
        let mut rng = MsvcrtRandom::seeded(42);
        inst.spawn_one(&mut rng);
        assert_eq!(inst.particles.len(), 1);
        let origin_before = inst.particles[0].origin;
        inst.step_with_time(1.0 / 60.0, 0.0, &mut rng);
        let pos_t0 = inst.particles[0].position;
        inst.step_with_time(1.0 / 60.0, 0.25, &mut rng);
        let pos_t1 = inst.particles[0].position;
        assert_eq!(inst.particles[0].origin, origin_before);
        let delta = ((pos_t1[0] - pos_t0[0]).powi(2)
            + (pos_t1[1] - pos_t0[1]).powi(2)
            + (pos_t1[2] - pos_t0[2]).powi(2))
        .sqrt();
        assert!(delta > 1e-2, "Whirl particle should animate position over time, got delta={delta}");
        let r0 = (pos_t0[0].powi(2) + pos_t0[1].powi(2) + pos_t0[2].powi(2)).sqrt();
        let r1 = (pos_t1[0].powi(2) + pos_t1[1].powi(2) + pos_t1[2].powi(2)).sqrt();
        assert!((r0 - r1).abs() < 1e-3, "normalized Whirl should preserve orbit radius: {r0} vs {r1}");
    }

    #[test]
    fn rotate_vector_around_z_and_zero_axis() {
        let r = rotate_vector_around_axis([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 90.0);
        assert!(r[0].abs() < 1e-5 && (r[1] - 1.0).abs() < 1e-5 && r[2].abs() < 1e-5);
        let z = rotate_vector_around_axis([0.0, 0.0, 0.0], [3.0, 4.0, 5.0], 90.0);
        assert_eq!(z, [3.0, 4.0, 5.0]);
    }

    #[test]
    fn wave_squeeze_stage_and_life_squeeze_match_og() {
        let wave_stage = ParticleMovementStage {
            kind: ParticleMovementKind::Wave,
            waveform: ShaderWave {
                kind: ShaderWaveKind::Square,
                base: 2.0,
                amp: 0.0,
                phase: 0.0,
                freq: 1.0,
            },
        };
        let mut pos = [1.0, 2.0, 3.0];
        apply_movement_stages(&mut pos, [0.0, 0.0, 1.0], 50, 100, &[wave_stage], 0.0, 0.0);
        assert_eq!(pos, [1.0, 2.0, 5.0]);

        let squeeze_stage = ParticleMovementStage {
            kind: ParticleMovementKind::Squeeze,
            waveform: ShaderWave {
                kind: ShaderWaveKind::SawTooth,
                base: 0.0,
                amp: 2.0,
                phase: 0.0,
                freq: 1.0,
            },
        };
        let mut pos2 = [4.0, 6.0, 10.0];
        apply_movement_stages(&mut pos2, [0.0, 0.0, 1.0], 25, 100, &[squeeze_stage], 0.0, 0.0);
        assert!((pos2[0] - 2.0).abs() < 1e-5);
        assert!((pos2[1] - 3.0).abs() < 1e-5);
        assert_eq!(pos2[2], 10.0, "OG Squeeze movement stage leaves z unchanged");

        let mut pos3 = [4.0, 6.0, 10.0];
        apply_movement_stages(&mut pos3, [0.0, 0.0, 1.0], 50, 100, &[], 0.5, 0.0);
        assert!((pos3[0] - 1.0).abs() < 1e-5);
        assert!((pos3[1] - 1.5).abs() < 1e-5);
        assert_eq!(pos3[2], 10.0, "OG stage Squeeze scales x/y only");
    }
}

