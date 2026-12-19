//! Teleporter spray and scripted multi-stage particle spray simulation.

use crate::renderer::formats::effector::parse_ui_effector_body;
use super::gl::{GL_ONE_MINUS_SRC_ALPHA, GL_SRC_ALPHA};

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
    pub(super) smooth: bool,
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
    pub(super) collide_plane: Option<ParticleCollidePlane>,
    pub(super) emitter_life: Option<f32>,
    pub(super) texture_name: Option<Vec<u8>>,
    pub(super) blend_src: u32,
    pub(super) blend_dst: u32,
}

#[derive(Clone, Debug)]
pub(super) struct SprayParticle {
    pub(super) origin: [f32; 3],
    pub(super) position: [f32; 3],
    pub(super) prev_position: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) color: [f32; 4],
    pub(super) prev_color: [f32; 4],
    pub(super) color_delta: [f32; 4],
    pub(super) size: f32,
    pub(super) size_delta: f32,
    pub(super) life_remaining: i32,
    pub(super) is_spark: bool,
}

#[derive(Clone, Debug)]
pub(super) struct ParticleSprayInstance {
    pub(super) emitter_origin: [f32; 3],
    pub(super) entity_yaw_deg: f32,
    pub(super) config: ParticleSprayConfig,
    pub(super) texture_id: u32,
    pub(super) particles: Vec<SprayParticle>,
    pub(super) rng: u32,
    pub(super) accum_dt: f32,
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
    pub(super) fn new(emitter_origin: [f32; 3], entity_yaw_deg: f32, config: ParticleSprayConfig, seed: u32) -> Self {
        let cap = config.total_particles.min(2048);
        let max_total_emits = config
            .emitter_life
            .is_some_and(|l| l < 0.0)
            .then_some(config.total_particles);
        Self {
            emitter_origin,
            entity_yaw_deg,
            config,
            texture_id: 0,
            particles: Vec::with_capacity(cap),
            rng: seed.max(1),
            accum_dt: 0.0,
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

    pub(super) fn next_signed(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x & 0x7fff) as f32 / 16383.5) - 1.0
    }

    pub(super) fn spawn_one(&mut self) {
        let primary_count = self.particles.iter().filter(|p| !p.is_spark).count();
        if primary_count >= self.config.total_particles {
            return;
        }
        let local_origin: [f32; 3] = std::array::from_fn(|i| {
            self.config.start_pos[i] + self.next_signed() * self.config.var_start_pos[i]
        });
        let origin = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| {
                f[i] * local_origin[0] + r[i] * local_origin[1] + u[i] * local_origin[2]
            }),
            None => {
                let (sy, cy) = self.entity_yaw_deg.to_radians().sin_cos();
                [
                    local_origin[0] * cy - local_origin[1] * sy,
                    local_origin[0] * sy + local_origin[1] * cy,
                    local_origin[2],
                ]
            }
        };
        let pitch_deg = -(self.config.pitch + self.next_signed() * self.config.var_pitch);
        let base_yaw = if self.basis.is_some() { 0.0 } else { self.entity_yaw_deg };
        let yaw_deg = base_yaw + self.config.yaw + self.next_signed() * self.config.var_yaw;
        let (sp, cp) = pitch_deg.to_radians().sin_cos();
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        let speed = self.config.speed + self.next_signed() * self.config.var_speed;
        let local = [cp * cy * speed, cp * sy * speed, -sp * speed];
        let velocity = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| f[i] * local[0] + r[i] * local[1] + u[i] * local[2]),
            None => local,
        };
        let life = (self.config.life as f32 + self.next_signed() * self.config.var_life as f32)
            .round()
            .max(1.0) as i32;
        let inv_life = 1.0 / life as f32;
        let start_color = std::array::from_fn(|i| {
            (self.config.start_color[i] + self.next_signed() * self.config.var_start_color[i])
                .clamp(0.0, 1.0)
        });
        let end_color: [f32; 4] = std::array::from_fn(|i| {
            (self.config.end_color[i] + self.next_signed() * self.config.var_end_color[i])
                .clamp(0.0, 1.0)
        });
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let start_size = (self.config.start_size + self.next_signed() * self.config.var_start_size).max(0.0);
        let end_size = (self.config.end_size + self.next_signed() * self.config.var_end_size).max(0.0);
        let size_delta = (end_size - start_size) * inv_life;
        self.particles.push(SprayParticle {
            origin,
            position: origin,
            prev_position: origin,
            velocity,
            color: start_color,
            prev_color: start_color,
            color_delta,
            size: start_size,
            size_delta,
            life_remaining: life,
            is_spark: false,
        });
    }

    fn spawn_spark(&mut self, hit_pos: [f32; 3], stage: &ParticleStageConfig, max_sparks: usize) {
        let spark_count = self.particles.iter().filter(|p| p.is_spark).count();
        if spark_count >= max_sparks {
            return;
        }
        let pitch_deg = -(stage.pitch + self.next_signed() * stage.var_pitch);
        let base_yaw = if self.basis.is_some() { 0.0 } else { self.entity_yaw_deg };
        let yaw_deg = base_yaw + stage.yaw + self.next_signed() * stage.var_yaw;
        let (sp, cp) = pitch_deg.to_radians().sin_cos();
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        let speed = stage.speed + self.next_signed() * stage.var_speed;
        let local = [cp * cy * speed, cp * sy * speed, -sp * speed];
        let velocity = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| f[i] * local[0] + r[i] * local[1] + u[i] * local[2]),
            None => local,
        };
        let life = (stage.life as f32 + self.next_signed() * stage.var_life as f32)
            .round()
            .max(1.0) as i32;
        let inv_life = 1.0 / life as f32;
        let start_color = std::array::from_fn(|i| {
            (stage.start_color[i] + self.next_signed() * stage.var_start_color[i])
                .clamp(0.0, 1.0)
        });
        let end_color: [f32; 4] = std::array::from_fn(|i| {
            (stage.end_color[i] + self.next_signed() * stage.var_end_color[i])
                .clamp(0.0, 1.0)
        });
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let start_size = (stage.start_size + self.next_signed() * stage.var_start_size).max(0.0);
        let end_size = (stage.end_size + self.next_signed() * stage.var_end_size).max(0.0);
        let size_delta = (end_size - start_size) * inv_life;
        self.particles.push(SprayParticle {
            origin: hit_pos,
            position: hit_pos,
            prev_position: hit_pos,
            velocity,
            color: start_color,
            prev_color: start_color,
            color_delta,
            size: start_size,
            size_delta,
            life_remaining: life,
            is_spark: true,
        });
    }

    /// Fixed 60 Hz step matching `RendOGL` `SpawnParticleFromPool` + `UpdateParticleAndHandleCollision`.
    pub(super) fn step(&mut self, dt: f32) {
        const TICK_SEC: f32 = 1.0 / 60.0;
        self.accum_dt = (self.accum_dt + dt).min(0.25);
        while self.accum_dt >= TICK_SEC {
            self.accum_dt -= TICK_SEC;
            let mut pending_sparks: Vec<[f32; 3]> = Vec::new();
            let mut idx = 0;
            while idx < self.particles.len() {
                let p = &mut self.particles[idx];
                if p.life_remaining <= 0 {
                    self.particles.swap_remove(idx);
                    continue;
                }
                let force = if p.is_spark {
                    self.config
                        .collide_plane
                        .as_ref()
                        .map_or(self.config.force, |c| c.sparks.force)
                } else {
                    self.config.force
                };
                p.prev_position = p.position;
                for axis in 0..3 {
                    p.origin[axis] += p.velocity[axis];
                    p.velocity[axis] += force[axis];
                }
                p.position = p.origin;
                p.prev_color = p.color;
                for c in 0..4 {
                    p.color[c] += p.color_delta[c];
                }
                p.size = (p.size + p.size_delta).max(0.0);
                p.life_remaining -= 1;

                if !p.is_spark
                    && let Some(ref collide) = self.config.collide_plane
                {
                    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                    let plane_d = dot(collide.plane_offset, collide.plane_axis);
                    let prev_dist = dot(p.prev_position, collide.plane_axis) - plane_d;
                    let curr_dist = dot(p.position, collide.plane_axis) - plane_d;
                    if prev_dist >= 0.0 && curr_dist <= 0.0 {
                        let denom = prev_dist - curr_dist;
                        let hit_pos = if denom != 0.0 {
                            let t = (prev_dist - 0.1) / denom;
                            std::array::from_fn(|k| {
                                (p.prev_position[k] - p.position[k]) * t + p.position[k]
                            })
                        } else {
                            p.position
                        };
                        p.position = hit_pos;
                        p.life_remaining = 0;
                        for _ in 0..collide.num_sparks {
                            pending_sparks.push(hit_pos);
                        }
                    }
                }
                idx += 1;
            }
            if let Some(collide) = self.config.collide_plane.clone() {
                let max_sparks = self.config.total_particles * collide.num_sparks.max(1);
                for hit_pos in pending_sparks {
                    self.spawn_spark(hit_pos, &collide.sparks, max_sparks);
                }
            }
            let emitting = match &mut self.emit_remaining {
                Some(rem) => {
                    *rem -= TICK_SEC;
                    *rem > 0.0
                }
                None => true,
            };
            let mut emits = if !emitting { 0 } else {
                (self.config.emits as f32
                    + self.next_signed() * self.config.var_emits as f32)
                    .round()
                    .max(0.0) as usize
            };
            if let Some(max_total) = self.max_total_emits {
                emits = emits.min(max_total.saturating_sub(self.emitted_total));
                self.emitted_total += emits;
            }
            let primary_count = self.particles.iter().filter(|p| !p.is_spark).count();
            let room = self.config.total_particles.saturating_sub(primary_count);
            for _ in 0..emits.min(room) {
                self.spawn_one();
            }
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
    let mut cfg = ParticleSprayConfig {
        mode: ParticleSprayMode::Points,
        smooth: false,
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
        collide_plane: None,
        emitter_life: None,
        texture_name: effector.texture_name.clone(),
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

