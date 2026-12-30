//! View-weapon and eye-origin springs and zoom FOV; `DeathCamera` and reload
//! crossings are re-exported from `match_sim`.

#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use super::super::audio::SfxPlayer;
#[cfg(test)]
pub(in crate::frontend::sdl3_window) use crate::frontend::match_sim::{
    grenade_reload_event_crossed, shotgun_reload_event_crossed, single_shot_time, DeathCamera,
};

/// Vertical weapon landing spring matching OG `g_clientRuntime.fifth` in
/// `ClientCalculateViewWeaponTransform` (`0x10014650`), `StepDampedSpringVector3`
/// (`0x1001bdc0`), and `ClientApplyInputRecoilJitter` (`0x1001c770`).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::frontend::sdl3_window) struct ViewWeaponSpring {
    pub(in crate::frontend::sdl3_window) z: f32,
    pub(in crate::frontend::sdl3_window) vel_z: f32,
    pub(in crate::frontend::sdl3_window) rendered_z: f32,
}

impl ViewWeaponSpring {
    pub(in crate::frontend::sdl3_window) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(in crate::frontend::sdl3_window) fn land(&mut self, speed: f32, active_weapon: usize) {
        let dip = (-0.01 * speed).max(-7.0);
        let impulse = if dip <= -4.5 {
            (dip - 3.0) * 0.25
        } else if dip < -1.5 {
            (dip - 1.5) * 0.125
        } else {
            0.0
        } * if active_weapon == 5 { 0.25 } else { 1.0 };
        self.vel_z = (self.vel_z + impulse).max(impulse);
    }

    pub(in crate::frontend::sdl3_window) fn advance(&mut self, dt: f32, active_weapon: usize) {
        if dt <= 0.0 {
            return;
        }
        // 10014650 clamps before integration and again for submission only.
        let limit = if active_weapon == 5 { 4.0 } else { 16.0 };
        self.z = self.z.clamp(-limit, limit);
        let damping = if self.z > 0.0 { 11.45 } else { 5.95 };
        let mut remaining = dt.clamp(0.001, 1.0);
        while remaining > 0.0 {
            let step = remaining.min(0.02);
            remaining -= step;
            let old = self.vel_z;
            let d = step * damping;
            let v = (old - self.z * step * 2.5) / (1.0 + d + d * d * d);
            self.vel_z = (v.abs() - 0.00021 * step).max(0.0).copysign(v);
            self.z += step * 25.0 * (old + self.vel_z);
        }
        self.z = (self.z.abs() - 0.02).max(0.0).copysign(self.z);
        self.rendered_z = self.z.clamp(-limit, limit);
    }

    /// Projects the vertical world-Z landing offset onto the rolled camera axes
    /// so gun cvars and FOV adjustment remain in local space (`10014a80`).
    pub(in crate::frontend::sdl3_window) fn local_offset(&self, pitch_deg: f32, roll_deg: f32) -> [f32; 3] {
        let (sp, cp) = pitch_deg.to_radians().sin_cos();
        let (sr, cr) = roll_deg.to_radians().sin_cos();
        [-sp, -sr * cp, cr * cp].map(|v| v * self.rendered_z)
    }
}

pub(in crate::frontend::sdl3_window) fn stride_wave(cycle: u8) -> f32 {
    // ClientBuildCameraView uses float PI promoted before dividing by 127.
    let wave = (f64::from(cycle & 127) * (f64::from(std::f32::consts::PI) / 127.)).sin().abs() as f32;
    if cycle >= 128 { -wave } else { wave }
}

pub(in crate::frontend::sdl3_window) fn kick_factor(elapsed: f32) -> f32 {
    if elapsed < 0.1 { elapsed.max(0.) * 10. } else { ((0.5 - elapsed) * 2.5).max(0.) }
}

#[derive(Clone, Copy, Default)]
pub(in crate::frontend::sdl3_window) struct ViewOriginSpring {
    pub(in crate::frontend::sdl3_window) offset: [f32; 3],
    pub(in crate::frontend::sdl3_window) vel: [f32; 3],
    pub(in crate::frontend::sdl3_window) prev_origin: [f32; 3],
    pub(in crate::frontend::sdl3_window) prev_vel: [f32; 3],
    pub(in crate::frontend::sdl3_window) initialized: bool,
}

impl ViewOriginSpring {
    pub(in crate::frontend::sdl3_window) fn land(&mut self, speed: f32) {
        let dip = (-0.01 * speed).max(-7.);
        self.vel[2] = (self.vel[2] + dip).max(dip);
    }
    pub(in crate::frontend::sdl3_window) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(in crate::frontend::sdl3_window) fn step(&mut self, origin: [f32; 3], vel: [f32; 3], dt: f32) -> [f32; 3] {
        if !self.initialized || dt <= 0.0 {
            self.prev_origin = origin;
            self.prev_vel = vel;
            self.initialized = true;
            return self.offset;
        }
        let mut delta = [
            origin[0] - (self.prev_origin[0] + self.prev_vel[0] * dt),
            origin[1] - (self.prev_origin[1] + self.prev_vel[1] * dt),
            origin[2] - (self.prev_origin[2] + self.prev_vel[2] * dt),
        ];
        self.prev_origin = origin;
        self.prev_vel = vel;

        let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if dist > 0.1 {
            let speed = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
            if speed > 0.0 && dist < speed * dt {
                let inv_d = 1.0 / dist;
                let inv_s = 1.0 / speed;
                let dot = (delta[0] * inv_d) * (vel[0] * inv_s)
                    + (delta[1] * inv_d) * (vel[1] * inv_s)
                    + (delta[2] * inv_d) * (vel[2] * inv_s);
                if dot > 0.0 {
                    let scale = dot - 1.0;
                    delta[0] *= scale;
                    delta[1] *= scale;
                    delta[2] *= scale;
                }
            }
        }
        delta[0] *= 0.2;
        delta[1] *= 0.2;
        for i in 0..3 {
            self.offset[i] = (self.offset[i] - delta[i]).clamp(-32.0, 32.0);
        }
        self.integrate(dt)
    }

    pub(in crate::frontend::sdl3_window) fn integrate(&mut self, dt: f32) -> [f32; 3] {
        if dt <= 0. { return self.offset; }
        self.offset[0] = self.offset[0].clamp(-10.0, 10.0);
        self.offset[1] = self.offset[1].clamp(-10.0, 10.0);
        self.offset[2] = self.offset[2].clamp(-30.0, 30.0);
        if self.offset[2] > 7.0 {
            self.offset[2] = 7.0;
            if self.vel[2] > 0.0 {
                self.vel[2] *= 0.1;
            }
        }

        let damping = [4.95, 4.95, if self.offset[2] > 0. { 10.45 } else { 4.95 }];
        let mut remaining = dt.clamp(0.001, 1.0);
        while remaining > 0.0 {
            let sub = remaining.min(0.02);
            remaining -= sub;
            for i in 0..3 {
                let old = self.vel[i];
                let d = damping[i] * sub;
                let v = (old - self.offset[i] * sub * 4.) / (1. + d + d*d*d);
                self.vel[i] = (v.abs() - 0.00021 * sub).max(0.).copysign(v);
                self.offset[i] += sub * 25. * (old + self.vel[i]);
            }
        }
        for axis in &mut self.offset {
            if *axis > 0.12 {
                *axis -= 0.12;
            } else if *axis < -0.12 {
                *axis += 0.12;
            } else {
                *axis = 0.0;
            }
        }
        [
            self.offset[0].clamp(-10.0, 10.0),
            self.offset[1].clamp(-10.0, 10.0),
            self.offset[2].clamp(-25.0, 25.0),
        ]
    }
}

#[test]
pub(in crate::frontend::sdl3_window) fn view_weapon_spring_matches_og_landing_dip_and_settles() {
    let mut spring = ViewWeaponSpring::default();
    spring.land(700.0, 0);
    assert_eq!(spring.vel_z, -2.5);
    spring.advance(0.05, 0);
    assert!(
        (spring.rendered_z + 5.29314).abs() < 0.0001,
        "unexpected dip after 50ms: {}",
        spring.rendered_z
    );
    let mut prev = spring.rendered_z;
    for _ in 0..120 {
        spring.advance(1.0 / 60.0, 0);
        let cur = spring.rendered_z;
        assert!(
            (cur - prev).abs() < 1.5,
            "unexpected single-frame jump: {prev} -> {cur}"
        );
        prev = cur;
    }
    assert!(spring.rendered_z.abs() < 0.05, "spring did not settle: {}", spring.rendered_z);

    let mut rl = ViewWeaponSpring::default();
    rl.land(700.0, 5);
    assert_eq!(rl.vel_z, -0.625);
    rl.advance(0.05, 5);
    assert!(rl.rendered_z >= -4.0 && rl.rendered_z < 0.0, "unexpected RL dip: {}", rl.rendered_z);
    rl.z = -10.0;
    rl.advance(0.001, 5);
    assert!(rl.rendered_z >= -4.0, "weapon 5 travel must clamp at -4.0, got {}", rl.rendered_z);
}

#[test]
pub(in crate::frontend::sdl3_window) fn view_origin_spring_smooths_step_up_and_decays_to_zero() {
    let mut spring = ViewOriginSpring::default();
    assert_eq!(spring.step([0.0, 0.0, 50.0], [0.0, 0.0, 0.0], 1.0 / 60.0), [0.0; 3]);
    let off = spring.step([0.0, 0.0, 66.0], [0.0, 0.0, 0.0], 1.0 / 60.0);
    assert!(off[2] < -10.0 && off[2] >= -25.0, "unexpected step-up offset: {off:?}");
    let mut settled = off;
    for _ in 0..120 {
        settled = spring.step([0.0, 0.0, 66.0], [0.0, 0.0, 0.0], 1.0 / 60.0);
    }
    assert!(settled[2].abs() < 0.01, "spring did not settle: {settled:?}");
}

#[test]
pub(in crate::frontend::sdl3_window) fn grenade_reload_sound_crosses_boundary_once_even_on_long_frames() {
    let (fire_end, _) = crate::frontend::map_view::grenade_cycle_times(0.033);
    assert!(!grenade_reload_event_crossed(0.0, fire_end - 0.001, 0.033));
    assert!(grenade_reload_event_crossed(fire_end - 0.01, fire_end + 0.5, 0.033));
    assert!(!grenade_reload_event_crossed(fire_end, fire_end + 0.5, 0.033));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), "weapon/gl/reload.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

#[test]
pub(in crate::frontend::sdl3_window) fn shotgun_reload_sound_crosses_boundary_once_even_on_long_frames() {
    let (fire_end, _) = crate::frontend::map_view::shotgun_cycle_times(0.033);
    assert!(!shotgun_reload_event_crossed(0.0, fire_end - 0.001, 0.033));
    assert!(shotgun_reload_event_crossed(fire_end - 0.01, fire_end + 0.1, 0.033));
    assert!(!shotgun_reload_event_crossed(fire_end, fire_end + 0.1, 0.033));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let sounds = Path::new(&data).join("Sounds");
        let wav = SfxPlayer::load_wav(&sounds, "weapon/shotgun/shotgun_reload.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

#[test]
fn death_cooldown_checks_current_attack_and_extra_force_delay() {
    let mut cam = DeathCamera { elapsed: 0.0, yaw: 0.0 };
    assert!(!cam.advance(0.5, true, 0.0));
    assert!(!cam.advance(1.5, true, 0.0));
    let mut forced = cam;
    assert!(!cam.advance(30.0, false, 0.0));
    assert!(cam.advance(0.01, true, 0.0));
    assert!(!forced.advance(1.0, false, 1.0));
    assert!(forced.advance(0.01, false, 1.0));
}

#[derive(Default, Debug)]
pub(in crate::frontend::sdl3_window) struct ViewZoom {
    pub(in crate::frontend::sdl3_window) enabled: bool,
    pub(in crate::frontend::sdl3_window) fraction: f32,
}

impl ViewZoom {
    pub(in crate::frontend::sdl3_window) fn advance(&mut self, dt: f32) {
        let step = dt / 0.15;
        self.fraction = (self.fraction + if self.enabled { step } else { -step }).clamp(0.0, 1.0);
    }

    /// Computes `(fov_x, fov_y)` matching `ShineEng::ClientCalculateViewFieldOfView` (`0x10015940`).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::sdl3_window) fn view_fov(
        &self,
        base_horizontal: f32,
        zoom_horizontal: f32,
        width: i32,
        height: i32,
        submerged: bool,
        intermission: bool,
        time_sec: f64,
    ) -> crate::renderer::projection::ViewFov {
        crate::renderer::projection::calculate_view_fov(
            base_horizontal,
            zoom_horizontal,
            self.fraction,
            width,
            height,
            submerged,
            intermission,
            time_sec,
        )
    }
}
