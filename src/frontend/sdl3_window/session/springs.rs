//! View-weapon and eye-origin springs, reload crossings, death camera, and zoom FOV.

#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use super::super::audio::SfxPlayer;

#[derive(Clone, Copy, Default)]
pub(in crate::frontend::sdl3_window) struct ViewWeaponSpring {
    pub(in crate::frontend::sdl3_window) offset: [f32; 3],
    pub(in crate::frontend::sdl3_window) vel: [f32; 3],
    pub(in crate::frontend::sdl3_window) prev_yaw: f32,
    pub(in crate::frontend::sdl3_window) prev_pitch: f32,
    pub(in crate::frontend::sdl3_window) initialized: bool,
}

impl ViewWeaponSpring {
    /// Damped 3-axis viewmodel lag matching `ClientCalculateViewWeaponTransform` (`0x10014650`)
    /// and `StepDampedSpringVector3` (`0x1001bdc0`) using `v_mViewKolbasa_*` defaults.
    pub(in crate::frontend::sdl3_window) fn step(
        &mut self,
        yaw_deg: f32,
        pitch_deg: f32,
        vel_z: f32,
        dt: f32,
        tactical_mode: bool,
        leg_damage: i16,
        arm_damage: i16,
        time_sec: f32,
    ) -> [f32; 3] {
        if !self.initialized {
            self.prev_yaw = yaw_deg;
            self.prev_pitch = pitch_deg;
            self.initialized = true;
            return [0.0; 3];
        }
        let mut dyaw = yaw_deg - self.prev_yaw;
        if dyaw > 180.0 { dyaw -= 360.0; }
        if dyaw < -180.0 { dyaw += 360.0; }
        let dpitch = pitch_deg - self.prev_pitch;
        self.prev_yaw = yaw_deg;
        self.prev_pitch = pitch_deg;

        self.offset[1] = (self.offset[1] + dyaw * 0.12).clamp(-8.0, 8.0);
        let z_limit = if tactical_mode { 4.0 } else { 16.0 };
        self.offset[2] = (self.offset[2] + dpitch * 0.12 - vel_z * 0.002 * dt).clamp(-z_limit, z_limit);
        self.offset[0] = self.offset[0].clamp(-8.0, 8.0);

        let mut remaining = dt.clamp(0.001, 0.25);
        // `ClientUpdateViewBobAndAngles` (`0x1001cd60`): Tactical leg damage softens view_spring_3.
        // lvl 0: impulse 1.0, damping 0.04, stiffness 5.95
        // lvl 1 (15..49): impulse 0.8, damping 0.015, stiffness 4.2
        // lvl 2 (>=50): impulse 0.6, damping 0.015, stiffness 3.8
        let (impulse_scale, damping, base_stiffness) = if tactical_mode && leg_damage >= 50 {
            (2.5 * 0.6, 0.015f32, 3.8f32)
        } else if tactical_mode && leg_damage >= 15 {
            (2.5 * 0.8, 0.015f32, 4.2f32)
        } else {
            (2.5f32, 0.04f32, 5.95f32)
        };
        while remaining > 0.0 {
            let sub = remaining.min(0.02);
            remaining -= sub;
            let follow_rate = 1.5f32;
            for i in 0..3 {
                let stiffness = if i == 2 && self.offset[2] > 0.0 { base_stiffness + 5.5 } else { base_stiffness };
                let accel = -self.offset[i] * follow_rate - self.vel[i] * impulse_scale;
                self.vel[i] = (self.vel[i] + accel * sub * stiffness) / (1.0 + sub * damping);
                self.offset[i] += self.vel[i] * sub;
            }
        }
        if tactical_mode && arm_damage >= 15 {
            let amp = if arm_damage >= 50 { 0.85 } else { 0.4 };
            self.offset[0] = (self.offset[0] + (time_sec * 4.7).sin() * amp * dt * 8.0).clamp(-8.0, 8.0);
            self.offset[1] = (self.offset[1] + (time_sec * 3.9).cos() * amp * dt * 8.0).clamp(-8.0, 8.0);
        }
        for axis in &mut self.offset {
            if *axis > 0.02 {
                *axis -= 0.02;
            } else if *axis < -0.02 {
                *axis += 0.02;
            } else {
                *axis = 0.0;
            }
        }
        self.offset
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

    /// Damped 3-axis view-origin spring matching `g_Client_view_origin_spring` in
    /// `ClientApplyFirstPersonViewOffsets` (`0x10015030`) and `StepDampedSpringVector3` (`0x1001bdc0`).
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

    // Recorded movement is already interpolated. Only live prediction
    // contributes position corrections before the shared spring step.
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
pub(in crate::frontend::sdl3_window) fn view_origin_spring_smooths_step_up_and_decays_to_zero() {
    let mut spring = ViewOriginSpring::default();
    assert_eq!(spring.step([0.0, 0.0, 50.0], [0.0, 0.0, 0.0], 1.0 / 60.0), [0.0; 3]);
    // Sudden +16 unit step-up produces a negative Z offset that pulls the eye down toward the old height.
    let off = spring.step([0.0, 0.0, 66.0], [0.0, 0.0, 0.0], 1.0 / 60.0);
    assert!(off[2] < -10.0 && off[2] >= -25.0, "unexpected step-up offset: {off:?}");
    let mut settled = off;
    for _ in 0..120 {
        settled = spring.step([0.0, 0.0, 66.0], [0.0, 0.0, 0.0], 1.0 / 60.0);
    }
    assert!(settled[2].abs() < 0.01, "spring did not settle: {settled:?}");
}

pub(in crate::frontend::sdl3_window) fn shotgun_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = crate::frontend::map_view::shotgun_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
}

pub(in crate::frontend::sdl3_window) fn grenade_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = crate::frontend::map_view::grenade_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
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

#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::sdl3_window) struct DeathCamera {
    pub elapsed: f64,
    pub yaw: f32,
}

impl DeathCamera {
    // PlayerDie (10116d40) sets the deadline. ServerProcessClientMoveCommand
    // (1004d940) checks the current attack bit and uses strict comparisons.
    pub(in crate::frontend::sdl3_window) fn advance(&mut self, dt: f32, attack: bool, force_delay: f32) -> bool {
        self.elapsed += f64::from(dt);
        let overdue = self.elapsed as f32 - 2.0;
        overdue > 0.0 && (attack || (force_delay > 0.0 && overdue > force_delay))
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

    // Native display settings use vertical degrees; ShineEng interpolates horizontally.
    pub(in crate::frontend::sdl3_window) fn vertical_fov(&self, base: f32, zoom: f32, width: i32, height: i32) -> f32 {
        if self.fraction == 0.0 {
            return base;
        }
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let normal = 2.0 * ((base * 0.5).to_radians().tan() * aspect).atan().to_degrees();
        let horizontal = normal + (zoom - normal) * self.fraction;
        2.0 * ((horizontal * 0.5).to_radians().tan() / aspect).atan().to_degrees()
    }
}

pub(in crate::frontend::sdl3_window) fn single_shot_time(weapon: usize, ft: f32) -> Option<f32> {
    match weapon {
        0 | 3 | 4 | 5 => Some(ft),
        2 => Some(2.0 * ft),
        8 => Some(crate::frontend::map_view::sonic_cycle_times(ft).0),
        _ => None,
    }
}

