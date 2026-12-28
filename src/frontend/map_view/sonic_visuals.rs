//! Client events 0x52 (spray) and 0x49 (directional radial objects).

use super::super::{LoadedMap, gl::*, types::*};
use crate::renderer::formats::{resource::apply_texcoord_mods, slv::BrushTrace};

type Vec3 = [f32; 3];

// ShineEng 1016e3d8 uses rounded coordinates for both radial effects.
pub(in super::super) const RING: [[f32; 2]; 14] = [
    [0.0, 1.0],
    [0.43388, 0.901],
    [0.78183, 0.6235],
    [0.97493, 0.2225],
    [0.97493, -0.2225],
    [0.78183, -0.6235],
    [0.43388, -0.901],
    [0.0, -1.0],
    [-0.43388, -0.901],
    [-0.78183, -0.6235],
    [-0.97493, -0.2225],
    [-0.97493, 0.2225],
    [-0.78183, 0.6235],
    [-0.43388, 0.901],
];

impl LoadedMap {
    // Live snapshots begin after the spawn burst was submitted. Seed the
    // separate alpha buffer from its script without spawning a second burst.
    pub(crate) fn prime_spawn_alpha(&self) {
        if let Some((cfg, _)) = &self.impact_anims.player_spawn {
            self.spray_alpha
                .borrow_mut()
                .resize(cfg.total_particles, cfg.start_color[3]);
        }
    }

    pub fn spawn_sonic_cloud(&self, pos: Vec3, life: f32) {
        let Some((cfg, texture)) = &self.impact_anims.sonic_cloud else {
            return;
        };
        let mut sprays = self.particle_sprays.borrow_mut();
        if *texture == 0 || sprays.len() >= 512 || life <= 0.0 {
            return;
        }
        let mut spray = ParticleSprayInstance::new(pos, 0.0, cfg.clone());
        spray.client_effect = Some(b"SonicCloud".to_vec());
        spray.texture_id = *texture;
        spray.emit_remaining = Some(life);
        sprays.push(spray);
    }

    pub(in super::super) fn advance_world_effects(&self, now: f32) {
        self.world_effects
            .borrow_mut()
            .retain_mut(|effect| match effect {
                MovingWorldEffect::BloodTrail(trail) => now < trail.start + BloodTrail::LIFE,
                MovingWorldEffect::ShockWave(wave) => wave.advance(now, |from, to, half| {
                    self.trace_box_mask(from, to, [-half; 3], [half; 3], 0x103)
                        .ok()
                        .map(|(hit, _)| hit)
                }),
            });
    }
}

impl ShockWave {
    pub(super) fn new(pos: Vec3, dir: Vec3, start: f32) -> Option<Self> {
        let len = dir.map(f64::from).iter().map(|x| x * x).sum::<f64>().sqrt();
        if len < 0.0001 {
            return None;
        }
        let unit = dir.map(|x| (f64::from(x) / len) as f32);
        Some(Self {
            pos,
            traj_base: pos,
            traj_start: start,
            prev_origin: pos,
            velocity: unit.map(|x| x * 1250.0),
            // VectorToPitchYawAngles (10149030) maps zero travel to pitch=-270, yaw=0 => forward=[0,0,-1].
            orient_dir: [0.0, 0.0, -1.0],
            start,
            age: 0.0,
            bounces: 0,
            last_step_time: None,
        })
    }

    // ClientUpdateBouncingRadialEffectObject (10018790). Perform one sweep per
    // frame from render_origin to the evaluated trajectory position; on hit,
    // reset the trajectory at hit_pos and stop for this frame.
    fn advance(
        &mut self,
        now: f32,
        mut sweep: impl FnMut(Vec3, Vec3, f32) -> Option<BrushTrace>,
    ) -> bool {
        let age = now - self.start;
        if age >= 1.0 {
            return false;
        }
        if self.last_step_time == Some(now) {
            return true;
        }
        self.last_step_time = Some(now);
        self.age = age.max(0.0);
        let half = (age * 8.0).clamp(0.0, 8.0);
        let dt = now - self.traj_start;
        let next_origin: Vec3 =
            std::array::from_fn(|i| self.velocity[i].mul_add(dt, self.traj_base[i]));
        let Some(hit) = sweep(self.pos, next_origin, half) else {
            return false;
        };
        if hit.fraction >= 1.0 {
            let travel: Vec3 = std::array::from_fn(|i| next_origin[i] - self.prev_origin[i]);
            self.pos = next_origin;
            self.orient_dir = travel;
            return true;
        }
        if hit.all_solid {
            return false;
        }
        let hit_pos: Vec3 = std::array::from_fn(|i| {
            (next_origin[i] - self.pos[i]).mul_add(hit.fraction, self.pos[i])
        });
        let Some((new_velocity, head_on)) = bounce(self.velocity, hit.normal) else {
            return false;
        };
        self.traj_start = now;
        self.traj_base = hit_pos;
        self.pos = hit_pos;
        self.velocity = new_velocity;
        if head_on {
            self.prev_origin = hit_pos;
        }
        self.bounces += 1;
        if self.bounces > 5 || now > self.start + 1.0 {
            return false;
        }
        let travel: Vec3 = std::array::from_fn(|i| self.traj_base[i] - self.prev_origin[i]);
        // VectorToPitchYawAngles (10149030) returns pitch=-270, yaw=0 for [0,0,0] on head-on bounce.
        self.orient_dir = travel;
        true
    }

    // ClientDrawObjectRadialEffect (100184e0). The center leads the ring.
    pub(in super::super) fn fan(&self) -> [Vec3; 16] {
        let t = f64::from(self.age);
        let radius = if t <= 1.0 {
            1000.0 * (0.25 - (t * (t + 1.0) * 0.5 - 0.5).powi(2))
        } else {
            0.0
        };
        let offset = radius * (0.05 * (self.bounces + 1) as f64).min(0.25);
        // 10149030 stores wrapped Euler angles as floats before 10148e70
        // computes the basis. Preserve the unnormalized displacement.
        let [x, y, z] = self.orient_dir.map(f64::from);
        let (forward, right, up) = if x != 0. || y != 0. {
            let radians = |a: f64| {
                let degrees = a * 57.29577791868204;
                f64::from(
                    (if degrees < 0. {
                        degrees + 360.
                    } else {
                        degrees
                    }) as f32,
                )
                .to_radians()
            };
            let (sy, cy) = radians(y.atan2(x)).sin_cos();
            let (sp, cp) = (-radians(z.atan2(x.hypot(y)))).sin_cos();
            (
                [(cp * cy) as f32, (cp * sy) as f32, -sp as f32],
                [sy as f32, -cy as f32, 0.],
                [(sp * cy) as f32, (sp * sy) as f32, cp as f32],
            )
        } else {
            let sign = if z > 0. { 1. } else { -1. };
            ([0., 0., sign], [0., -1., 0.], [-sign, 0., 0.])
        };
        let mut vertices = [[0.0; 3]; 16];
        // 10018601 keeps the scaled Z component on the x87 stack until
        // after adding the origin. X and Y have already been stored.
        vertices[0] = std::array::from_fn(|i| {
            let delta = f64::from(forward[i]) * offset;
            if i == 2 { (f64::from(self.pos[i]) + delta) as f32 }
            else { self.pos[i] + delta as f32 }
        });
        for (k, [rx, ry]) in RING.into_iter().enumerate() {
            vertices[k + 1] = std::array::from_fn(|i| {
                self.pos[i] + (radius * f64::from(up[i].mul_add(ry, right[i] * rx))) as f32
            });
        }
        vertices[15] = vertices[1];
        vertices
    }

    pub(in super::super) unsafe fn draw(
        &self,
        material: &ShockWaveMaterial,
        eye: Vec3,
        time: f32,
        normals: &[Vec3],
        alpha: &[f32],
    ) {
        if self.age <= 0.0 {
            return;
        }
        unsafe {
            glDisable(GL_CULL_FACE);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, material.texture);
            glBlendFunc(material.blend.0, material.blend.1);
            glBegin(GL_TRIANGLE_FAN);
            for (index, pos) in self.fan().into_iter().enumerate() {
                // AppendQueued3DFanToRenderBatch (20028f60) strips normals before
                // ComputeEnvironmentMapTexcoords (20043bc0).
                let normal = normals.get(index).copied().unwrap_or_default();
                let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                    pos, normal, eye, [1.; 2],
                )
                .unwrap_or([0.5; 2]);
                let [u, v] = apply_texcoord_mods(uv, pos, time, &material.mods);
                // ClientDrawObjectRadialEffect (100184e0) writes ring_alpha to fan[0] by typo,
                // and AppendQueued3DFanToRenderBatch (20028f60) + 2004a2d0 read stale
                // g_batch_separate_color_array alpha, four vertices per spray quad.
                glColor4f(
                    1.0,
                    1.0,
                    1.0,
                    alpha.get(index / 4).copied().unwrap_or_default(),
                );
                glTexCoord2f(u, v);
                glVertex3f(pos[0], pos[1], pos[2]);
            }
            glEnd();
            glDisable(GL_TEXTURE_2D);
        }
    }
}

// ClientAdjustObjectTrajectoryForCollision (1000dbe0).
// Returns (new_velocity, head_on).
fn bounce(velocity: Vec3, normal: Vec3) -> Option<(Vec3, bool)> {
    let length = |v: Vec3| v.map(f64::from).iter().map(|x| x * x).sum::<f64>().sqrt();
    let speed = length(velocity) as f32;
    if speed == 0. {
        return None;
    }
    let unit = velocity.map(|v| v / speed);
    let cosine = dot3(unit, normal);
    if cosine > -0.9 && cosine < -0.6 {
        return None;
    }
    let dot = dot3(velocity, normal);
    if cosine < -0.9 {
        return Some((
            std::array::from_fn(|i| (-2.0 * dot).mul_add(normal[i], velocity[i])),
            true,
        ));
    }
    // 1000dda8 projects the velocity before normalizing. The tangential
    // component is stored separately before adding the normal impulse.
    let tangent = std::array::from_fn(|i| (-dot).mul_add(normal[i], velocity[i]));
    let len = length(tangent);
    let speed = f64::from(speed);
    Some((
        std::array::from_fn(|i| {
            let unit = if len > 0. {
                (f64::from(tangent[i]) / len) as f32
            } else {
                0.
            };
            let slide = (speed * 0.98 * f64::from(unit)) as f32;
            (f64::from(slide) + speed * 0.2 * f64::from(normal[i])) as f32
        }),
        false,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    const X: Vec3 = [1.0, 0.0, 0.0];

    fn trace(fraction: f32, normal: Vec3) -> BrushTrace {
        BrushTrace {
            fraction,
            normal,
            start_solid: false,
            all_solid: false,
        }
    }

    #[test]
    fn sonic_wave_diagonal_preserves_original_fan_coordinates() {
        let mut wave = ShockWave::new([29040., 251.9875, 96.], [1., 0., 1.], 1.9902344).unwrap();
        assert!(wave.advance(2.03833, |_, _, _| Some(trace(1., X))));
        // Original Projectiles08 frame 20, first sorted fan.
        let fan = wave.fan();
        assert_eq!(fan[0], [29083.38, 251.9875, 139.37964]);
        assert_eq!(fan[2], [29066.86, 241.32742, 154.16425]);
    }

    #[test]
    fn sonic_wave_incidence_and_collision_limit() {
        let surface = |c: f32| [c, (1.0 - c * c).sqrt(), 0.0];
        assert!(bounce(X, surface(-0.75)).is_none());
        assert!(bounce(X, surface(-0.9)).is_some_and(|(_, head_on)| !head_on));
        assert!(bounce(X, surface(-0.6)).is_some_and(|(_, head_on)| !head_on));
        assert!(bounce(X, [-1.0, 0.0, 0.0]).is_some_and(|(_, head_on)| head_on));
        assert_eq!(bounce(X, [0.0, 1.0, 0.0]), Some(([0.98, 0.2, 0.0], false)));
        let mut wave = ShockWave::new([0.0; 3], X, 0.0).unwrap();
        assert!(!wave.advance(0.1, |_, _, _| Some(BrushTrace {
            all_solid: true,
            ..trace(0.5, X)
        })));
        let mut wave = ShockWave::new([0.0; 3], X, 0.0).unwrap();
        for step in 1..=5 {
            assert!(wave.advance(step as f32 * 0.1, |from, to, _| {
                Some(trace(
                    0.0,
                    [if to[0] > from[0] { -1.0 } else { 1.0 }, 0.0, 0.0],
                ))
            }));
        }
        assert!(!wave.advance(0.6, |from, to, _| {
            Some(trace(
                0.0,
                [if to[0] > from[0] { -1.0 } else { 1.0 }, 0.0, 0.0],
            ))
        }));
        assert_eq!(wave.bounces, 6);
    }

    #[test]
    fn sonic_wave_reflects_and_closes_fan() {
        let mut wave = ShockWave::new([0.0; 3], X, 1.0).unwrap();
        // Single sweep per frame: stops at hit_pos (312.5) and reverses velocity.
        assert!(wave.advance(1.5, |_, _, half| {
            assert_eq!(half, 4.0);
            Some(trace(0.5, [-1.0, 0.0, 0.0]))
        }));
        assert_eq!(wave.pos, [312.5, 0.0, 0.0]);
        assert_eq!(wave.prev_origin, [312.5, 0.0, 0.0]);
        assert_eq!(wave.velocity[0], -1250.0);
        // Duplicate advance at same timestamp does not re-sweep.
        assert!(wave.advance(1.5, |_, _, _| panic!("duplicate sweep")));
        let fan = wave.fan();
        assert_eq!(fan[1], fan[15]);
        // Head-on bounce sets prev_origin = hit_pos => travel = [0, 0, 0].
        // VectorToPitchYawAngles (10149030) maps [0, 0, 0] to pitch=-270, yaw=0 =>
        // forward=[0, 0, -1], right=[0, -1, 0], up=[1, 0, 0].
        // At age 0.5: radius = 234.375, bounces = 1 => offset = 234.375 * 0.10.
        assert_eq!(fan[0], [312.5, 0.0, -23.4375]);
        // The shipped coordinates are rounded, so their lengths vary slightly.
        assert_eq!(fan[2], [312.5 + 0.901 * 234.375, -0.43388 * 234.375, 0.0]);
        for (&p, [x, y]) in fan[1..15].iter().zip(RING) {
            assert_eq!(p, [312.5 + y * 234.375, -x * 234.375, 0.0]);
        }
        // Next frame sweeps backward from hit_pos.
        assert!(wave.advance(1.6, |from, to, half| {
            assert_eq!(from, [312.5, 0.0, 0.0]);
            assert!((to[0] - 187.5).abs() < 0.001);
            assert!((half - 4.8).abs() < 0.001);
            Some(trace(1.0, X))
        }));
        assert!((wave.pos[0] - 187.5).abs() < 0.001);
        assert_eq!(normalize3_or(wave.orient_dir, X), [-1.0, 0.0, 0.0]);
        assert!(!wave.advance(2.0, |_, _, _| panic!("expired")));
    }

    #[test]
    fn sonic_shipped_spray_and_wave_material() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let data = std::path::Path::new(&data);
        let map = crate::frontend::map_view::load_slv_map(
            "Enter",
            &data.join("Maps"),
            Some(data),
            |_| Some(1),
        )
        .unwrap();
        let material = map.impact_anims.shock_wave.as_ref().unwrap();
        map.prime_spawn_alpha();
        assert_eq!(map.spray_alpha.borrow().len(), 80);
        let view = map.hand_models[0].as_ref().unwrap().view.as_ref().unwrap();
        let normals = view.fan_normals();
        // Captured at ComputeEnvironmentMapTexcoords before the wave batch.
        assert_eq!(normals[0], [0.36595923, -0.3832137, 0.848069]);
        assert_eq!(normals[10..16], [2, 0, 3, 0, 3, 1].map(|i| normals[i]));
        assert_eq!(material.blend, (GL_SRC_ALPHA, GL_ONE));
        assert_eq!(material.mods.len(), 2);
        map.spawn_world_effect(WorldEffectKind::ShockWave, X, None, 1.0);
        let effects = map.world_effects.borrow();
        assert_eq!(effects.len(), 50);
        for effect in effects.iter() {
            let MovingWorldEffect::ShockWave(wave) = effect else {
                panic!()
            };
            assert!((len3(wave.velocity) - 1250.0).abs() < 0.001);
        }
        map.spawn_sonic_cloud(X, 0.5);
        let mut sprays = map.particle_sprays.borrow_mut();
        let spray = sprays.last_mut().unwrap();
        assert_eq!(spray.max_total_emits, Some(500));
        assert_eq!(
            spray.config.movement_stages[0].kind,
            ParticleMovementKind::Whirl
        );
        assert_eq!(
            (spray.config.blend_src, spray.config.blend_dst),
            (GL_ONE, GL_ONE)
        );
        let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(42);
        spray.step_with_time(0.1, 0.1, &mut rng);
        assert!(!spray.particles.is_empty());
        for frame in 2..25 {
            spray.step_with_time(0.1, frame as f32 * 0.1, &mut rng);
        }
        assert!(spray.finished());
    }
}
