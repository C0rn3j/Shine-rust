//! First-person view offsets (ShineEng 10015030, 10015ae0).
use super::session::{ViewOriginSpring, kick_factor, stride_wave};
use crate::engine::demo::snapshot::{PlaybackFrame, Snapshot};
use crate::frontend::map_view::camera_axes;

#[test]
fn recorded_camera_motion() {
    use crate::engine::demo::{DemoPlayer, PlaybackEvent};
    let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else {
        return;
    };
    let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
    let mut view = DemoView::default();
    let mut current = None;
    for i in 0..=740 {
        for event in player.advance_timedemo(i).unwrap().0 {
            if let PlaybackEvent::Snapshot(s) = event {
                view.transition(current.as_ref(), &s);
                current = Some(s);
            }
        }
        let s = current.as_ref().unwrap();
        let (eye, a) = view.present(&player.frame(s), s, player.presentation_time(s) as f32);
        // Original timedemo captures, including simultaneous damage and landing.
        let expected = match i {
            30 => [86.26144, 0., 0.],
            50 => [114.69867, 14.187272, 0.501778],
            660 => [-170.01819, 10.998878, 1.230494],
            740 => [-194.59007, -24.730054, 0.479067],
            _ => continue,
        };
        for (actual, reference) in [eye[2], a[0], a[2]].into_iter().zip(expected) {
            assert!(
                (actual - reference).abs() < 0.0001,
                "frame {i}: {actual} vs {reference}"
            );
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct ViewAxes {
    forward: [f32; 3],
    right: [f32; 3],
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
fn live_strafe_and_landing() {
    let axes = ViewAxes::new(0., 0., 0.);
    let (bob, run) = axes.motion([200., 100., 0.], 300., -1., false);
    assert_eq!(run, [0.2, 1.]);
    assert_eq!(bob, [0.6, -0.6, 1.5]);
    let mut spring = ViewOriginSpring::default();
    spring.step([0.; 3], [0.; 3], 0.05);
    spring.land(200.);
    let offset = spring.step([0.; 3], [0.; 3], 0.05);
    assert!((offset[2] + 4.160391).abs() < 0.0001);
}

impl ViewAxes {
    pub(super) fn new(yaw: f32, pitch: f32, roll: f32) -> Self {
        let (forward, right, up) = camera_axes(yaw, pitch);
        let (s, c) = roll.to_radians().sin_cos();
        Self {
            forward,
            right: std::array::from_fn(|i| right[i] * c - up[i] * s),
        }
    }

    pub(super) fn motion(
        self,
        velocity: [f32; 3],
        speed: f32,
        stride: f32,
        ducked: bool,
    ) -> ([f32; 3], [f32; 2]) {
        let tilt = 0.002 * stride * speed.max(200.) * if ducked { 3. } else { 1. };
        (
            [tilt.abs(), tilt, (0.005 * stride.abs() * speed).min(6.)],
            [
                0.002 * dot(self.forward, velocity),
                0.005 * dot(self.right, velocity),
            ],
        )
    }
}

#[derive(Default)]
pub(super) struct DemoView {
    axes: ViewAxes,
    speed: f32,
    time: Option<f32>,
    damage: Option<(f32, f32, f32)>,
    spring: ViewOriginSpring,
    pending_fall: Option<f32>,
    pub(super) roll: f32,
}

impl DemoView {
    pub(super) fn transition(&mut self, old: Option<&Snapshot>, new: &Snapshot) {
        let Some(old) = old else { return };
        let p = &new.player;
        if old.player.client_entity_index() != p.client_entity_index()
            || old.player.is_dead() != p.is_dead()
        {
            *self = Self::default();
            return;
        }
        let f = &p.fields;
        let prev = &old.player.fields;
        if f[28] != prev[28] && f[31] != 0 {
            let amount = (f[31] as f32 * (40. / p.health().max(40) as f32)).clamp(5., 10.);
            let (pitch, roll) = if (f[29], f[30]) == (255, 255) {
                (-amount, 0.)
            } else {
                let dir = camera_axes(
                    f[29] as f32 * (360. / 255.) - 90.,
                    f[30] as f32 * (360. / 255.),
                )
                .0;
                (
                    amount * dot(self.axes.forward, dir),
                    amount * dot(self.axes.right, dir),
                )
            };
            self.damage = Some((new.server_time, pitch, roll));
        }
        // The player event ring retains only the two latest events.
        let seq = f[17] as u16;
        for n in (1..=seq.wrapping_sub(prev[17] as u16).min(2)).rev() {
            let slot = (seq.wrapping_sub(n) & 1) as usize;
            if f[18 + slot] == 0x35 {
                self.pending_fall = Some(f[20 + slot] as f32 * 10.);
            }
        }
    }

    pub(super) fn present(
        &mut self,
        frame: &PlaybackFrame<'_>,
        snap: &Snapshot,
        now: f32,
    ) -> ([f32; 3], [f32; 3]) {
        let (mut eye, mut angles) = frame.camera();
        let (v, cycle) = frame.camera_motion();
        let dt = now - self.time.replace(now).unwrap_or(now);
        if snap.player.is_dead() || !v.iter().all(|x| x.is_finite()) {
            self.roll = angles[2];
            return (eye, angles);
        }
        self.speed = (self.speed + v[0].hypot(v[1])) * 0.5;
        let (bob, run) = self.axes.motion(
            v,
            self.speed,
            stride_wave(cycle),
            snap.player.fields[3] & 1 != 0,
        );
        let offset = self.spring.integrate(dt);
        // ClientApplyInputRecoilJitter consumes snapshot events next frame.
        if let Some(speed) = self.pending_fall.take() {
            self.spring.land(speed);
        }
        for i in 0..3 {
            eye[i] += offset[i];
        }
        eye[2] += bob[2];
        if let Some((start, p, r)) = self.damage {
            let factor = kick_factor(now - start);
            angles[0] += p * factor;
            angles[2] += r * factor;
        }
        angles[0] += run[0] + bob[0];
        angles[2] += run[1] + bob[1];
        self.roll = angles[2];
        self.axes = ViewAxes::new(angles[1] - 90., angles[0], angles[2]);
        (eye, angles)
    }
}
