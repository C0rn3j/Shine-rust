//! Client events 0x52 (spray) and 0x49 (directional radial objects).

use super::super::{LoadedMap, gl::*, render_surfaces::build_perp_basis, types::*};
use crate::renderer::formats::{
    resource::apply_texcoord_mods, slv::BrushTrace, slv_geometry::environment_texture_uv,
};

type Vec3 = [f32; 3];

impl LoadedMap {
    pub fn spawn_sonic_cloud(&self, pos: Vec3, life: f32) {
        let Some((cfg, texture)) = &self.impact_anims.sonic_cloud else {
            return;
        };
        let mut sprays = self.particle_sprays.borrow_mut();
        if *texture == 0 || sprays.len() >= 512 || life <= 0.0 {
            return;
        }
        let mut spray = ParticleSprayInstance::new(pos, 0.0, cfg.clone());
        spray.texture_id = *texture;
        spray.emit_remaining = Some(life);
        sprays.push(spray);
    }

    pub(in super::super) fn advance_world_effects(&self, now: f32) {
        self.world_effects
            .borrow_mut()
            .retain_mut(|effect| match effect {
                MovingWorldEffect::Sprite { inst, vel } => {
                    let life = if vel.is_some() {
                        1.0
                    } else {
                        (inst.spec.frame_seconds * inst.frames.len().max(1) as f32).max(0.45)
                    };
                    now < inst.start_time + life
                }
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
        let len = len3(dir);
        if len < 0.0001 {
            return None;
        }
        Some(Self {
            pos,
            velocity: dir.map(|x| x / len * 1250.0),
            start,
            age: 0.0,
            bounces: 0,
        })
    }

    // ClientUpdateBouncingRadialEffectObject (10018790). Spend the remaining
    // frame time after contact so long frames can't skip a second wall.
    fn advance(
        &mut self,
        now: f32,
        mut sweep: impl FnMut(Vec3, Vec3, f32) -> Option<BrushTrace>,
    ) -> bool {
        let age = now - self.start;
        if age >= 1.0 {
            return false;
        }
        while self.age < age {
            let dt = age - self.age;
            let end = std::array::from_fn(|i| self.pos[i] + self.velocity[i] * dt);
            let Some(hit) = sweep(self.pos, end, age * 8.0) else {
                return false;
            };
            if hit.all_solid {
                return false;
            }
            if hit.fraction >= 1.0 {
                self.pos = end;
                self.age = age;
                break;
            }
            self.bounces += 1;
            if self.bounces >= 6 {
                return false;
            }
            self.pos = std::array::from_fn(|i| self.pos[i] + (end[i] - self.pos[i]) * hit.fraction);
            self.age += dt * hit.fraction;
            let Some(velocity) = bounce(self.velocity, hit.normal) else {
                return false;
            };
            self.velocity = velocity;
        }
        true
    }

    // ClientDrawObjectRadialEffect (100184e0). The center leads the ring.
    fn fan(&self) -> [Vec3; 16] {
        let t = self.age;
        let radius = 1000.0 * (0.25 - (t * (t + 1.0) * 0.5 - 0.5).powi(2));
        let offset = radius * (0.05 * (self.bounces + 1) as f32).min(0.25);
        let forward = normalize3_or(self.velocity, [0.0, 0.0, 1.0]);
        let (right, up) = build_perp_basis(forward);
        let mut vertices = [[0.0; 3]; 16];
        vertices[0] = std::array::from_fn(|i| self.pos[i] + forward[i] * offset);
        for (k, vertex) in vertices[1..15].iter_mut().enumerate() {
            let (s, c) = (std::f32::consts::TAU * k as f32 / 14.0).sin_cos();
            *vertex = std::array::from_fn(|i| self.pos[i] + radius * (right[i] * c + up[i] * s));
        }
        vertices[15] = vertices[1];
        vertices
    }

    pub(in super::super) unsafe fn draw(&self, material: &ShockWaveMaterial, eye: Vec3, time: f32) {
        if self.age <= 0.0 {
            return;
        }
        let alpha = (128.0 * (1.0 - self.age)).trunc() / 255.0;
        let normal = normalize3_or(self.velocity, [0.0, 0.0, 1.0]);
        unsafe {
            glDisable(GL_CULL_FACE);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, material.texture);
            glBlendFunc(material.blend.0, material.blend.1);
            glBegin(GL_TRIANGLE_FAN);
            for (index, pos) in self.fan().into_iter().enumerate() {
                let uv = environment_texture_uv(pos, normal, eye, [1.0; 2]).unwrap_or([0.5; 2]);
                let [u, v] = apply_texcoord_mods(uv, pos, time, &material.mods);
                // Ring alpha is ambiguous in the DLL. Fade to a transparent rim.
                glColor4f(1.0, 1.0, 1.0, if index == 0 { alpha } else { 0.0 });
                glTexCoord2f(u, v);
                glVertex3f(pos[0], pos[1], pos[2]);
            }
            glEnd();
            glDisable(GL_TEXTURE_2D);
        }
    }
}

// ClientAdjustObjectTrajectoryForCollision (1000dbe0).
fn bounce(velocity: Vec3, normal: Vec3) -> Option<Vec3> {
    let speed = len3(velocity);
    let unit = velocity.map(|v| v / speed);
    let cosine = dot3(unit, normal);
    if cosine > -0.9 && cosine < -0.6 {
        return None;
    }
    if cosine < -0.9 {
        return Some(std::array::from_fn(|i| {
            speed * (unit[i] - 2.0 * cosine * normal[i])
        }));
    }
    let tangent = normalize3_or(
        std::array::from_fn(|i| unit[i] - cosine * normal[i]),
        [0.0; 3],
    );
    Some(std::array::from_fn(|i| {
        speed * (0.98 * tangent[i] + 0.2 * normal[i])
    }))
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
    fn sonic_wave_incidence_and_collision_limit() {
        let surface = |c: f32| [c, (1.0 - c * c).sqrt(), 0.0];
        assert!(bounce(X, surface(-0.75)).is_none());
        assert!(bounce(X, surface(-0.9)).is_some());
        assert!(bounce(X, surface(-0.6)).is_some());
        assert_eq!(bounce(X, [0.0, 1.0, 0.0]), Some([0.98, 0.2, 0.0]));
        let mut wave = ShockWave::new([0.0; 3], X, 0.0).unwrap();
        assert!(!wave.advance(0.1, |_, _, _| Some(BrushTrace {
            all_solid: true,
            ..trace(1.0, X)
        })));
        assert!(!wave.advance(0.1, |from, to, _| {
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
        let mut hits = [trace(0.5, [-1.0, 0.0, 0.0]), trace(1.0, X)].into_iter();
        assert!(wave.advance(1.5, |_, _, half| {
            assert_eq!(half, 4.0);
            hits.next()
        }));
        assert_eq!(wave.pos, [0.0; 3]);
        assert_eq!(wave.velocity[0], -1250.0);
        assert!(wave.advance(1.5, |_, _, _| panic!("duplicate sweep")));
        let fan = wave.fan();
        assert_eq!(fan[1], fan[15]);
        assert_eq!(fan[0], [-23.4375, 0.0, 0.0]);
        assert!(fan[1..].iter().all(|&p| (len3(p) - 234.375).abs() < 0.001));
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
