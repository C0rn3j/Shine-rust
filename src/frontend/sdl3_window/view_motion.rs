//! First-person view offsets (ShineEng 10015030, 10015ae0).
use super::session::{ViewOriginSpring, ViewWeaponSpring, kick_factor, stride_wave};
use crate::engine::demo::snapshot::{PlaybackFrame, Snapshot};
use crate::frontend::map_view::camera_axes;

#[test]
fn demo_pickup_hud_consumes_wrapped_events_once() {
    let mut view = DemoView::default();
    let mut old = Snapshot {
        sequence: 1, server_time: 0., delta_base: None, flags: 0,
        player: Default::default(), objects: Default::default(), areas: vec![],
    };
    old.player.fields[17] = 65535;
    let mut new = old.clone();
    // Slot 1 is older than slot 0 across a sequence wrap.
    new.player.fields[17..22].copy_from_slice(&[1, 0x3b, 0x3b, 12, 22]);
    view.transition(Some(&old), &new);
    assert_eq!(view.pickup_hud.sample(0.), None);
    assert_eq!(view.pickup_hud.sample(0.5), Some(("si_ammo_rl", 127./255.)));
    view.transition(Some(&new), &new);
    for now in [2., 2.25, 2.5] {
        assert_eq!(view.pickup_hud.sample(now), None);
    }
}

#[test]
fn recorded_camera_motion() {
    use crate::engine::demo::{DemoPlayer, PlaybackEvent};
    let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else {
        return;
    };
    let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
    let mut view = DemoView::default();
    let mut current = None;
    for i in 0..=3000 {
        for event in player.advance_timedemo(i).unwrap().0 {
            if let PlaybackEvent::Snapshot(s) = event {
                view.transition(current.as_ref(), &s);
                current = Some(s);
            }
        }
        let s = current.as_ref().unwrap();
        let pickup = view.pickup_hud.sample(player.presentation_time(s) as f32);
        if i == 159 { assert_eq!(pickup.map(|(name, _)| name), Some("si_ammo_mg")); }
        if matches!(i, 169 | 304 | 345) { assert_eq!(pickup, None); }
        if i == 305 { assert_eq!(pickup, Some(("si_glauncher", 244./255.))); }
        if i == 326 { assert_eq!(pickup, Some(("si_health_h", 12./255.))); }
        if i == 1526 {
            let brush = &s.objects[&47];
            let (_, angles) = player.frame(s).brush_pose(brush, player.presentation_time(s) as f32).unwrap();
            assert!((angles[1] % 360. - 252.871).abs() < 0.002);
        }
        let (eye, a) = view.present(&player.frame(s), s, player.presentation_time(s) as f32);
        // Raw ShineEng frame input: even a one-ULP roll change can move
        // an interpolated reflection across a texture filtering threshold.
        if i == 149 || i == 237 {
            assert_eq!(a[2], if i == 149 { -0.36784333 } else { -2.7013931 });
        }
        // Original timedemo captures, including simultaneous damage and landing.
        let expected = match i {
            30 => [86.26144, 0., 0.],
            50 => [114.69867, 14.187272, 0.501778],
            149 => [54.971783, 12.287996, -0.36784333],
            237 => [-193.4347, 8.594218, -2.7013931],
            660 => [-170.01819, 10.998878, 1.230494],
            740 => [-194.59007, -24.730054, 0.479067],
            1107 => [-40.258133, -24.17636, 41.93665],
            1208 => [60.716026, 0.349287, -1.791065],
            1242 => [-36.28032, -26.50509, 38.73997],
            2805 => [4.719727, -35.71459, 40.77316],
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
    assert_eq!(run, [0.2, 1.0000001]);
    assert_eq!(bob, [0.6, -0.6, 1.5000001]);
    let mut spring = ViewOriginSpring::default();
    spring.step([0.; 3], [0.; 3], 0.05);
    spring.land(200.);
    let offset = spring.step([0.; 3], [0.; 3], 0.05);
    assert!((offset[2] + 4.160391).abs() < 0.0001);
    let (bob2, run2) = axes.motion_with_cvars([200., 100., 0.], 300., -1., false, 0.004, 0.01, 0.004, 0.006, 0.01);
    assert!((run2[0] - 0.4).abs() < 1e-5);
    assert!((run2[1] - 2.0).abs() < 1e-5);
    assert!((bob2[0] - 1.2).abs() < 1e-5);
    assert!((bob2[1] + 1.8).abs() < 1e-5);
    assert!((bob2[2] - 3.0).abs() < 1e-5);
}

impl ViewAxes {
    pub(super) fn new(yaw: f32, pitch: f32, roll: f32) -> Self {
        Self::from_angles([pitch, yaw + 90., roll])
    }

    fn from_angles([pitch, yaw, roll]: [f32; 3]) -> Self {
        let [right, _, back] = crate::frontend::map_view::view_basis(yaw, pitch, roll);
        Self { forward: back.map(|v| -v), right }
    }

    pub(super) fn motion(
        self,
        velocity: [f32; 3],
        speed: f32,
        stride: f32,
        ducked: bool,
    ) -> ([f32; 3], [f32; 2]) {
        // ShineEng's parsed v_RunRoll and v_BobUp are one float above 0.005.
        self.motion_with_cvars(
            velocity,
            speed,
            stride,
            ducked,
            0.002_f32,
            0.0050000004_f32,
            0.002_f32,
            0.002_f32,
            0.0050000004_f32,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn motion_with_cvars(
        self,
        velocity: [f32; 3],
        speed: f32,
        stride: f32,
        ducked: bool,
        run_pitch: f32,
        run_roll: f32,
        bob_pitch: f32,
        bob_roll: f32,
        bob_up: f32,
    ) -> ([f32; 3], [f32; 2]) {
        let (bob, run) = self.motion_wide_with_cvars(
            velocity, speed, stride, ducked, run_pitch, run_roll, bob_pitch, bob_roll, bob_up,
        );
        (bob.map(|x| x as f32), run.map(|x| x as f32))
    }

    fn motion_wide(self, velocity: [f32; 3], speed: f32, stride: f32, ducked: bool)
        -> ([f64; 3], [f64; 2])
    {
        self.motion_wide_with_cvars(
            velocity, speed, stride, ducked,
            0.002_f32, 0.0050000004_f32, 0.002_f32, 0.002_f32, 0.0050000004_f32,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn motion_wide_with_cvars(
        self,
        velocity: [f32; 3],
        speed: f32,
        stride: f32,
        ducked: bool,
        run_pitch: f32,
        run_roll: f32,
        bob_pitch: f32,
        bob_roll: f32,
        bob_up: f32,
    ) -> ([f64; 3], [f64; 2]) {
        let speed = f64::from(speed);
        let stride = f64::from(stride);
        let bob_p = f64::from(bob_pitch) * stride * speed.max(200.) * if ducked { 3. } else { 1. };
        let bob_r = f64::from(bob_roll) * stride * speed.max(200.) * if ducked { 3. } else { 1. };
        let bob_u = (f64::from(bob_up) * stride.abs() * speed).min(6.);
        let run = |axis: [f32; 3]| (0..3).map(|i| f64::from(axis[i]) * f64::from(velocity[i])).sum::<f64>();
        (
            [bob_p.abs(), bob_r, bob_u],
            [f64::from(run_pitch) * run(self.forward), f64::from(run_roll) * run(self.right)],
        )
    }
}

#[derive(Default)]
pub(super) struct DemoView {
    pub(super) pickup_hud: super::pickup_hud::PickupHud,
    last_angles: Option<[f32; 3]>,
    death: Option<DeathView>,
    axes: ViewAxes,
    pub(super) speed: f32,
    pub(super) stride: f32,
    pub(super) frame_delta: f32,
    weapon: ViewWeaponSpring,
    time: Option<f32>,
    damage: Option<(f32, f32, f32)>,
    spring: ViewOriginSpring,
    pending_fall: Option<f32>,
    pub(super) roll: f32,
    pub(super) mg_fire: Option<(usize, f32)>,
    pub(super) mg_release: Option<f32>,
    pub(super) mg_in_loop: bool,
    pub(super) mg_pending_attack: bool,
    pub(super) mg_dlight_active: bool,
    pub(super) mg_flash_remaining: f32,
}

#[test]
fn weapon_landing_is_vertical_and_weapon_five_limits_travel() {
    let mut view = DemoView::default();
    view.weapon.land(700., 0);
    view.weapon.advance(0.05, 0);
    assert!((view.weapon.rendered_z + 5.29314).abs() < 0.0001);
    view.roll = 30.;
    let [f, r, u] = view.weapon_offset(45.);
    assert!((f - 3.74282).abs() < 0.001);
    assert!((r - f * 0.5).abs() < 0.0001);
    assert!((u + f * 30f32.to_radians().cos()).abs() < 0.0001);
    view.weapon.advance(0.05, 5);
    assert_eq!(view.weapon.rendered_z, -4.);
    let mut light = ViewWeaponSpring::default();
    light.land(700., 5);
    assert_eq!(light.vel_z, -0.625);
}

#[test]
fn demo_machinegun_ignores_mid_stop_shots_and_flashes_three_frames() {
    let mut view = DemoView::default();
    let ft = 0.033;
    // Frame 456: shot starts FireStart (20..23) and 0.132s flash.
    view.mg_pending_attack = true;
    view.step_machinegun(1, 148, 0.05, ft);
    assert_eq!(view.mg_fire, Some((1, 0.0)));
    assert!(view.mg_dlight_active);
    assert!(view.mg_flash_remaining > 0.0);
    // Frame 457: FireStart advancing, flash ON, dlight OFF (past 20ms).
    view.step_machinegun(1, 148, 0.05, ft);
    assert_eq!(view.mg_fire, Some((1, 0.05)));
    assert!(!view.mg_dlight_active);
    assert!(view.mg_flash_remaining > 0.0);
    // Frame 458: FireStart hits 3*ft and enters FireLoop first, flash ON.
    view.step_machinegun(1, 148, 0.05, ft);
    assert!(view.mg_in_loop && view.mg_release.is_none());
    assert!(view.mg_flash_remaining > 0.0);
    // Frame 459: released -> StopMachineGunFireAnim (24..30) starts, flash OFF.
    view.step_machinegun(1, 148, 0.05, ft);
    assert_eq!((view.mg_fire, view.mg_release), (None, Some(0.0)));
    assert_eq!(view.mg_flash_remaining, 0.0);
    // Frames 460-461: Stop progressing.
    view.step_machinegun(1, 148, 0.05, ft);
    view.step_machinegun(1, 148, 0.05, ft);
    // Frame 462: shot arrives while Stop is still BUSY (0.15 < 0.198) -> ignored, no flash,
    // but ClientQueueWeaponModelAndEffect (0x100149b0) still fires the muzzle dlight.
    view.mg_pending_attack = true;
    view.step_machinegun(1, 147, 0.05, ft);
    assert!(view.mg_fire.is_none() && view.mg_release.is_some());
    assert!(view.mg_dlight_active);
    assert_eq!(view.mg_flash_remaining, 0.0);
    // Frame 463: Stop completes back to idle.
    view.step_machinegun(1, 147, 0.05, ft);
    assert_eq!((view.mg_fire, view.mg_release), (None, None));
    assert!(!view.mg_dlight_active);
    // Frame 468: next shot starts cleanly.
    view.mg_pending_attack = true;
    view.step_machinegun(1, 146, 0.05, ft);
    assert_eq!(view.mg_fire, Some((1, 0.0)));
    assert!(view.mg_flash_remaining > 0.0);
}

// ClientStartPlayerDeathAnimation saves the last rendered view. The model
// callback (10011490) changes it once per animation frame, up to 21 times.
struct DeathView {
    angles: [f32; 3],
    start: Option<f32>,
    rate: f32,
    steps: u8,
}

impl DeathView {
    fn advance(&mut self, now: f32, model: u8) -> [f32; 3] {
        let age = now - *self.start.get_or_insert(now);
        if model != 0 {
            let count = (1.0 + age * self.rate + 0.001).clamp(1.0, 21.0) as u8;
            while self.steps < count {
                self.angles[0] -= 1.1;
                self.angles[1] += 1.4;
                self.angles[2] += 2.0;
                self.steps += 1;
            }
        }
        self.angles
    }
}

impl DemoView {
    pub(super) fn step_machinegun(&mut self, active: usize, ammo: i32, dt: f32, frame_time: f32) {
        let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
        let dt = dt.max(0.0);
        let held = std::mem::take(&mut self.mg_pending_attack);
        self.mg_dlight_active = active == 1 && held;
        if active != 1 {
            self.mg_fire = None;
            self.mg_release = None;
            self.mg_in_loop = false;
            self.mg_flash_remaining = 0.0;
            return;
        }
        self.mg_flash_remaining = (self.mg_flash_remaining - dt).max(0.0);
        if let Some(elapsed) = &mut self.mg_release {
            *elapsed += dt;
            if *elapsed >= 6.0 * ft {
                self.mg_release = None;
            }
        } else if let Some((_, elapsed)) = &mut self.mg_fire {
            *elapsed += dt;
            if ammo <= 0 {
                self.mg_fire = None;
                self.mg_in_loop = false;
                self.mg_release = Some(0.0);
            } else if self.mg_in_loop {
                if !held {
                    self.mg_fire = None;
                    self.mg_in_loop = false;
                    self.mg_release = Some(0.0);
                }
            } else if *elapsed >= 3.0 * ft {
                // FireStart (20..23) completes by dispatching FireLoop (31..45) first;
                // StopMachineGunFireAnim (24..30) triggers on the following tick if released.
                self.mg_in_loop = true;
            }
        }
        // BuildTempClientPlayerModelState (0x10016190) + ThinkWeaponMachineGun (0x1011c0e0):
        // in demo playback BUTTON_ATTACK is only set on the exact frame SNAP_EVENT_WEAPON_FIRE
        // arrives, and FireStart is ignored while BUSY (FireStart 20..23 or Stop 24..30).
        if held && ammo > 0 && self.mg_fire.is_none() && self.mg_release.is_none() {
            self.mg_fire = Some((1, 0.0));
            self.mg_flash_remaining = 0.132;
        }
    }

    pub(super) fn weapon_offset(&self, pitch: f32) -> [f32; 3] {
        self.weapon.local_offset(pitch, self.roll)
    }

    pub(super) fn transition(&mut self, old: Option<&Snapshot>, new: &Snapshot) {
        let Some(old) = old else { return };
        let p = &new.player;
        if old.player.client_entity_index() != p.client_entity_index() {
            *self = Self::default();
            return;
        }
        let f = &p.fields;
        let prev = &old.player.fields;
        if !old.player.is_dead() && p.is_dead() && p.external_event() & 255 == 67 {
            self.death = self.last_angles.map(|angles| DeathView {
                angles, start: None, steps: 0,
                rate: if f[23] < 2 { 50.0 } else { 30.0 },
            });
        }
        if old.player.is_dead() && !p.is_dead() {
            if old.player.model_index() != 0 {
                self.death = None;
            }
            self.spring = Default::default();
            self.weapon = Default::default();
            self.pending_fall = None;
        }
        if f[28] != prev[28] && f[31] != 0 {
            // 100118f0 reads predicted health before applying the new snapshot.
            let amount = (f[31] as f32 * (40. / old.player.health().max(40) as f32)).clamp(5., 10.);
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
            } else if f[18 + slot] == 0x3b {
                // g_aItem_defs (10189c08): ammo_health and both flags have no icon.
                let index = match f[20 + slot] {
                    id @ 0..=20 => id,
                    id @ 22..=23 => id - 1,
                    id @ 26..=28 => id - 3,
                    _ => continue,
                };
                self.pickup_hud.notify(crate::frontend::map_view::SIMPLE_ITEM_ICON_NAMES[index as usize]);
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
        self.frame_delta = dt.max(0.);
        if let Some(death) = &mut self.death {
            // The camera axes are built before model callbacks replace the
            // rendered angles. The next damage kick uses those earlier axes.
            self.axes = ViewAxes::from_angles(angles);
            self.speed = (self.speed + v[0].hypot(v[1])) * 0.5;
            angles = death.advance(now, snap.player.model_index());
            if !snap.player.is_dead() {
                self.death = None;
            }
            self.roll = angles[2];
            self.last_angles = Some(angles);
            return (eye, angles);
        }
        if snap.player.is_dead() || !v.iter().all(|x| x.is_finite()) {
            self.roll = angles[2];
            return (eye, angles);
        }
        self.speed = (self.speed + v[0].hypot(v[1])) * 0.5;
        self.stride = stride_wave(cycle);
        let (bob, run) = self.axes.motion_wide(
            v,
            self.speed,
            self.stride,
            snap.player.fields[3] & 1 != 0,
        );
        let offset = self.spring.integrate(dt);
        let weapon = snap.player.active_weapon().max(0) as usize;
        if dt > 0. {
            self.weapon.advance(dt, weapon);
        }
        // ClientApplyInputRecoilJitter consumes snapshot events next frame.
        if let Some(speed) = self.pending_fall.take() {
            self.spring.land(speed);
            self.weapon.land(speed, weapon);
        }
        for i in 0..3 {
            eye[i] += offset[i];
        }
        eye[2] += bob[2] as f32;
        if let Some((start, p, r)) = self.damage {
            let factor = kick_factor(now - start);
            angles[0] += p * factor;
            angles[2] += r * factor;
        }
        angles[0] = (f64::from(angles[0]) + run[0] + bob[0]) as f32;
        angles[2] = (f64::from(angles[2]) + run[1] + bob[1]) as f32;
        self.roll = angles[2];
        self.last_angles = Some(angles);
        self.axes = ViewAxes::from_angles(angles);
        (eye, angles)
    }
}
