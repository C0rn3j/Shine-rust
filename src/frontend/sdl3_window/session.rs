#[cfg(test)]
use std::path::Path;
use super::audio::*;

pub(super) fn handed_right_sign(weapon_hand: u8) -> f32 {
    match weapon_hand {
        1 => -1.0,
        2 => 0.0,
        _ => 1.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum WeaponSwitchState {
    Holster { target: usize, elapsed: f32 },
    Draw { elapsed: f32 },
}

impl WeaponSwitchState {
    // The local third-person clip covers both halves of a switch.
    pub(super) fn upper_progress(self, weapon: usize, frame_time: f32) -> f32 {
        let (draw, elapsed) = match self {
            Self::Holster { elapsed, .. } => (false, elapsed),
            Self::Draw { elapsed } => (true, elapsed),
        };
        let duration = crate::frontend::map_view::weapon_switch_duration(weapon, draw, frame_time);
        let fraction = if duration > 0.0 { (elapsed / duration).clamp(0.0, 1.0) } else { 1.0 };
        (if draw { 0.5 } else { 0.0 }) + 0.5 * fraction
    }
}

#[test]
fn switch_progress_tracks_both_weapon_clips() {
    for weapon in 0..9 {
        let duration = |draw| crate::frontend::map_view::weapon_switch_duration(weapon, draw, 0.033);
        let holster = WeaponSwitchState::Holster { target: 1, elapsed: duration(false) / 2.0 };
        let draw = WeaponSwitchState::Draw { elapsed: duration(true) / 2.0 };
        assert_eq!(holster.upper_progress(weapon, 0.033), 0.25);
        assert_eq!(draw.upper_progress(weapon, 0.033), 0.75);
    }
}

/// Returns whether the active weapon is in `WEAPON_STATE_BUSY (3)` (`ShineEng.dll` `ThinkWeapon*`),
/// during which a weapon switch request is queued in `pending_weapon_switch` rather than
/// immediately starting the holster animation.
pub(super) fn is_weapon_busy(sess: &ActiveGameSession, frame_time: f32) -> bool {
    let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    if matches!(sess.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
        return true;
    }
    match sess.active_weapon {
        1 => {
            // MachineGun: BUSY during 20..22 startup (until OnMachineGunReadyEvent sets state=2)
            // and during 24..30 StopMachineGunFireAnim (sets state=3).
            sess.machinegun_release_elapsed.is_some()
                || sess.weapon_fire_animation.is_some_and(|(w, e)| w == 1 && e < 2.0 * ft)
        }
        6 => {
            // HyperBlaster: BUSY during 23..33 spin-up; READY during 170..200 spin-down.
            sess.weapon_fire_animation.is_some_and(|(w, e)| w == 6 && e < 10.0 * ft)
        }
        7 => {
            // Elektra: BUSY during 20..30 startup; READY during 50..60 stop.
            sess.weapon_fire_animation.is_some_and(|(w, e)| w == 7 && e < 10.0 * ft)
        }
        _ => sess.fire_cooldown > 0.0,
    }
}

/// Mirrors `SelectEntityNextWeapon` (`0x1011ab90`) + `ThinkWeapon*` holster trigger:
/// - Ignores unowned/invalid/already-active targets.
/// - If already holstering, dedupes identical target (never restarts holster) and updates target
///   in place when switching to a different weapon.
/// - If busy (`WEAPON_STATE_BUSY`), queues `pending_weapon_switch` until the current action ends.
/// - Otherwise immediately cancels draw/loop/spindown animations and begins holstering.
pub(super) fn request_weapon_switch(
    sess: &mut ActiveGameSession,
    target: usize,
    frame_time: f32,
) -> bool {
    if target >= 9 || !sess.owned_weapons[target] || sess.active_weapon == target {
        return false;
    }
    if let Some(WeaponSwitchState::Holster { target: cur_target, elapsed }) = sess.weapon_switch {
        if cur_target == target {
            return false;
        }
        sess.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed });
        return true;
    }
    if is_weapon_busy(sess, frame_time) {
        if sess.pending_weapon_switch == Some(target) {
            return false;
        }
        sess.pending_weapon_switch = Some(target);
        return true;
    }
    sess.pending_weapon_switch = None;
    sess.weapon_fire_animation = None;
    sess.elektra_release_elapsed = None;
    sess.machinegun_release_elapsed = None;
    sess.hyperblaster_release_elapsed = None;
    sess.hyperblaster_events = None;
    sess.machinegun_events = None;
    sess.elektra_events = None;
    sess.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed: 0.0 });
    true
}

/// Cycles owned weapons with usable ammo, matching `HandleSelectNextWeaponCommand` (`0x10141560`)
/// and `HandleSelectPreviousWeaponCommand` (`0x10141420`).
pub(super) fn cycle_owned_weapon_with_ammo(
    owned: &[bool; 9],
    ammo: &[i32; 9],
    current: usize,
    forward: bool,
    rules: &crate::frontend::map_view::WeaponRulesOverrides,
) -> Option<usize> {
    let step = if forward { 1 } else { 8 };
    for off in 1..9 {
        let cand = (current + off * step) % 9;
        if !owned[cand] {
            continue;
        }
        let cost = weapon_ammo_cost(cand, rules);
        if cost == 0 || ammo[weapon_ammo_slot(cand)] >= cost {
            return Some(cand);
        }
    }
    None
}

pub(super) fn weapon_ammo_slot(widx: usize) -> usize {
    if widx == 8 { 6 } else { widx }
}

pub(super) fn weapon_ammo_cost(widx: usize, rules: &crate::frontend::map_view::WeaponRulesOverrides) -> i32 {
    if widx == 8 {
        rules.sonic_shot_size
    } else {
        crate::frontend::map_view::WEAPONS[widx].ammo_per_shot
    }
}

/// Priority order from `SwitchToBestAvailableWeaponOnEmpty` (`0x1011ad90`):
/// highest-index owned weapon (`8` down to `0`) with sufficient ammo.
pub(super) fn best_available_weapon_on_empty(
    owned: &[bool; 9],
    ammo: &[i32; 9],
    current: usize,
    rules: &crate::frontend::map_view::WeaponRulesOverrides,
) -> Option<usize> {
    for idx in (0..9).rev() {
        if idx == current || !owned[idx] {
            continue;
        }
        let cost = weapon_ammo_cost(idx, rules);
        if cost == 0 || ammo[weapon_ammo_slot(idx)] >= cost {
            return Some(idx);
        }
    }
    None
}

pub(super) fn elektra_loop_should_play(in_game: bool, held: bool, console_open: bool,
                            finished: bool, noclip: bool, weapon: usize, ammo: i32,
                            fire: Option<(usize, f32)>, frame_time: f32) -> bool {
    in_game && held && !console_open && !finished && !noclip && weapon == 7 && ammo > 0
        && fire.is_some_and(|(active, elapsed)| active == 7 && elapsed >= 10.0 * frame_time)
}

pub(super) fn hyperblaster_loop_should_play(in_game: bool, console_open: bool, finished: bool, noclip: bool,
                                weapon: usize, fire: Option<(usize, f32)>,
                                events: Option<&HyperblasterEvents>) -> bool {
    in_game && !console_open && !finished && !noclip && weapon == 6
        && fire.is_some_and(|(active, _)| active == 6)
        && events.is_some_and(|events| events.loop_start.is_some())
}

#[test]
pub(super) fn hyperblaster_rotation_loop_tracks_firing_state() {
    let startup = HyperblasterEvents::default();
    let looping = HyperblasterEvents { loop_start: Some(0.33), next_event: 0 };
    let active = |in_game, console, finished, noclip, weapon, fire, events| {
        hyperblaster_loop_should_play(in_game, console, finished, noclip, weapon, fire, events)
    };
    assert!(active(true, false, false, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, false, false, false, 6, Some((6, 0.2)), Some(&startup)));
    assert!(!active(true, false, false, false, 6, None, Some(&looping)));
    assert!(!active(true, false, false, false, 7, Some((6, 0.4)), Some(&looping)));
    assert!(!active(false, false, false, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, true, false, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, false, true, false, 6, Some((6, 0.4)), Some(&looping)));
    assert!(!active(true, false, false, true, 6, Some((6, 0.4)), Some(&looping)));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), "weapon/hyperblaster/rotate.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

#[cfg(test)]
pub(super) fn start_weapon_fire_animation(current: Option<(usize, f32)>, weapon: usize) -> Option<(usize, f32)> {
    if matches!(weapon, 1 | 6 | 7) && current.is_some_and(|(active, _)| active == weapon) {
        current
    } else {
        Some((weapon, 0.0))
    }
}

pub(super) fn advance_elektra_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
                           active: usize, held: bool, ammo: i32, dt: f32, frame_time: f32) {
    if active != 7 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 10.0 * frame_time { *release = None; }
    }
    // ThinkWeaponElektra (0x1011df00) only stops on release once OnElektraStartLoopAnim
    // (frame 30 = 10 * ft) has transitioned state from BUSY (3) to FIRING_LOOP (2).
    if fire.is_some_and(|(weapon, elapsed)| weapon == 7 && (active != 7 || (elapsed >= 10.0 * frame_time && (!held || ammo <= 0)))) {
        *fire = None;
        if active == 7 { *release = Some(0.0); }
    }
}

pub(super) fn advance_machinegun_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
                              active: usize, held: bool, ammo: i32, dt: f32, frame_time: f32) {
    if active != 1 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 6.0 * frame_time { *release = None; }
    }
    // ThinkWeaponMachineGun (0x1011c0e0) only stops on release once OnMachineGunReadyEvent
    // (frame 22 = 2 * ft) has transitioned state from BUSY (3) to FIRING_LOOP (2).
    if fire.is_some_and(|(weapon, elapsed)| weapon == 1 && (active != 1 || ammo <= 0 || (!held && elapsed >= 2.0 * frame_time))) {
        *fire = None;
        if active == 1 { *release = Some(0.0); }
    }
}

#[test]
pub(super) fn machinegun_release_starts_once_finishes_and_is_cleared_on_switch() {
    let mut fire = Some((1, 0.6));
    let mut release = None;
    advance_machinegun_release(&mut fire, &mut release, 1, false, 4, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_machinegun_release(&mut fire, &mut release, 1, false, 4, 0.1, 0.05);
    assert_eq!(release, Some(0.1));
    advance_machinegun_release(&mut fire, &mut release, 1, false, 4, 0.3, 0.05);
    assert_eq!(release, None);
    fire = Some((1, 0.6));
    advance_machinegun_release(&mut fire, &mut release, 1, true, 0, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_machinegun_release(&mut fire, &mut release, 2, false, 0, 0.1, 0.05);
    assert_eq!(release, None);
}

#[test]
pub(super) fn elektra_release_starts_once_finishes_and_is_cleared_on_switch() {
    let mut fire = Some((7, 0.6));
    let mut release = None;
    advance_elektra_release(&mut fire, &mut release, 7, false, 4, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_elektra_release(&mut fire, &mut release, 7, false, 4, 0.1, 0.05);
    assert_eq!(release, Some(0.1));
    advance_elektra_release(&mut fire, &mut release, 7, true, 4, 0.5, 0.05);
    assert_eq!(release, None);
    fire = Some((7, 0.6));
    advance_elektra_release(&mut fire, &mut release, 7, true, 0, 0.1, 0.05);
    assert_eq!((fire, release), (None, Some(0.0)));
    advance_elektra_release(&mut fire, &mut release, 2, false, 0, 0.1, 0.05);
    assert_eq!(release, None);
}

#[test]
pub(super) fn elektra_ticks_preserve_animation_clock_but_new_firing_restarts() {
    assert_eq!(start_weapon_fire_animation(None, 7), Some((7, 0.0)));
    assert_eq!(start_weapon_fire_animation(Some((7, 0.4)), 7), Some((7, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((6, 0.4)), 7), Some((7, 0.0)));
    assert_eq!(start_weapon_fire_animation(Some((6, 0.4)), 6), Some((6, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((1, 0.4)), 1), Some((1, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((0, 0.4)), 0), Some((0, 0.0)));
}

pub(super) fn advance_hyperblaster_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
                               active: usize, held: bool, ammo: i32, dt: f32, frame_time: f32) -> bool {
    if active != 6 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 30.0 * frame_time { *release = None; }
    }
    let _ = ammo;
    if fire.is_some_and(|(weapon, elapsed)| weapon == 6 &&
        (active != 6 || (!held && elapsed >= crate::frontend::map_view::hyperblaster_startup_duration(frame_time)))) {
        *fire = None;
        if active == 6 {
            *release = Some(0.0);
            return true;
        }
    }
    false
}

#[derive(Debug, Default)]
pub(super) struct MachinegunEvents {
    pub(super) startup_fired: bool,
    pub(super) loop_start: Option<f32>,
    pub(super) next_event: usize,
}

impl MachinegunEvents {
    pub(super) fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let mut shots = 0;
        if !self.startup_fired && elapsed >= frame_time {
            self.startup_fired = true;
            shots += 1;
        }
        let startup = 3.0 * frame_time;
        if self.loop_start.is_none() {
            if elapsed >= startup {
                self.loop_start = Some(elapsed);
            }
            return shots;
        }
        let loop_ft = frame_time * 1.5;
        let start = self.loop_start.unwrap();
        let offsets = [0.0, 3.0, 6.0, 9.0, 12.0];
        while self.next_event < offsets.len()
            && elapsed >= start + offsets[self.next_event] * loop_ft
        {
            shots += 1;
            self.next_event += 1;
        }
        if self.next_event == offsets.len() {
            self.loop_start = Some(elapsed);
            self.next_event = 0;
        }
        shots
    }
}

#[derive(Debug)]
pub(super) struct ElektraEvents {
    pub(super) next_tick: f32,
    loop_started: bool,
}

impl ElektraEvents {
    pub(super) fn new(frame_time: f32) -> Self {
        Self { next_tick: 10.0 * frame_time, loop_started: false }
    }

    pub(super) fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let ft = frame_time.max(0.001);
        // OnElektraStartLoopAnim (1011dc10) installs frame 30. Its first
        // event waits for the next update, after the release check.
        if !self.loop_started {
            if elapsed >= self.next_tick {
                self.loop_started = true;
                self.next_tick = elapsed;
            }
            return 0;
        }
        let mut shots = 0;
        while elapsed >= self.next_tick {
            shots += 1;
            self.next_tick += ft;
            if shots >= 4 {
                self.next_tick = elapsed + ft;
                break;
            }
        }
        shots
    }
}

#[derive(Debug, Default)]
pub(super) struct HyperblasterEvents {
    pub(super) loop_start: Option<f32>,
    pub(super) next_event: usize,
}

impl HyperblasterEvents {
    // Completion installs a new action; its first-frame event is delivered by
    // a later action update. Loop completion similarly re-enters at that update's
    // time instead of carrying the previous loop's overshoot forward.
    pub(super) fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let frame_time = crate::frontend::map_view::hyperblaster_startup_duration(frame_time) / 10.0;
        if self.loop_start.is_none() {
            if elapsed >= 10.0 * frame_time { self.loop_start = Some(elapsed); }
            return 0;
        }
        let start = self.loop_start.unwrap();
        let offsets = [0.0, 3.0, 6.0, 9.0, 12.0];
        let mut shots = 0;
        while self.next_event < offsets.len()
            && elapsed >= start + offsets[self.next_event] * frame_time {
            shots += 1;
            self.next_event += 1;
        }
        if self.next_event == offsets.len() {
            self.loop_start = Some(elapsed);
            self.next_event = 0;
        }
        shots
    }

    pub(super) fn pose_elapsed(&self, elapsed: f32, frame_time: f32) -> f32 {
        self.loop_start.map_or(elapsed, |start|
            crate::frontend::map_view::hyperblaster_startup_duration(frame_time) + (elapsed - start).max(0.0))
    }
}

#[test]
pub(super) fn hyperblaster_events_follow_descriptor_frames_and_loop_reentry() {
    let mut events = HyperblasterEvents::default();
    assert_eq!(events.advance(0.49, 0.05), 0);
    assert_eq!(events.advance(0.50, 0.05), 0);
    assert_eq!(events.advance(0.51, 0.05), 1);
    assert_eq!(events.advance(0.64, 0.05), 0);
    assert_eq!(events.advance(0.66, 0.05), 1);
    assert_eq!(events.advance(1.11, 0.05), 3);
    assert!((events.pose_elapsed(1.11, 0.05) - 0.5).abs() < 0.0001);
    assert_eq!(events.advance(1.12, 0.05), 1);
    assert_eq!(events.advance(1.12, 0.05), 0);
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum HyperblasterFireGate { Start, Wait, Ready }

pub(super) fn hyperblaster_fire_gate(current: Option<(usize, f32)>, frame_time: f32) -> HyperblasterFireGate {
    match current {
        Some((6, elapsed)) if elapsed >= crate::frontend::map_view::hyperblaster_startup_duration(frame_time) =>
            HyperblasterFireGate::Ready,
        Some((6, _)) => HyperblasterFireGate::Wait,
        _ => HyperblasterFireGate::Start,
    }
}

#[test]
pub(super) fn hyperblaster_release_starts_once_finishes_and_is_cleared_on_switch() {
    let mut fire = Some((6, 0.6));
    let mut release = None;
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, true, 1, 0.1, 0.05));
    assert_eq!((fire, release), (Some((6, 0.6)), None));
    assert!(advance_hyperblaster_release(&mut fire, &mut release, 6, false, 1, 0.1, 0.05));
    assert_eq!((fire, release), (None, Some(0.0)));
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, false, 1, 0.1, 0.05));
    assert_eq!(release, Some(0.1));
    advance_hyperblaster_release(&mut fire, &mut release, 6, false, 1, 1.5, 0.05);
    assert_eq!(release, None);
    fire = Some((6, 0.4));
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, true, 0, 0.1, 0.05));
    assert_eq!((fire, release), (Some((6, 0.4)), None));
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 2, false, 0, 0.1, 0.05));
    assert_eq!(release, None);
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let sounds = Path::new(&data).join("Sounds");
        for path in ["weapon/hyperblaster/start_1.wav", "weapon/hyperblaster/stop.wav"] {
            assert!(!SfxPlayer::load_wav(&sounds, path).unwrap().pcm.is_empty(), "{path}");
        }
    }
}

#[test]
pub(super) fn hyperblaster_firing_waits_for_startup_and_restarts_after_interruption() {
    let frame_time = 0.05;
    let mut fire = None;
    let mut release = None;
    let mut ammo = 3;
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Start);
    fire = start_weapon_fire_animation(fire, 6);
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Wait);
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 6, false, ammo, 0.01, frame_time));
    assert_eq!(fire, Some((6, 0.0)));
    fire = Some((6, 0.499));
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Wait);
    assert_eq!(ammo, 3);
    fire = Some((6, 0.5));
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Ready);
    ammo -= 1;
    assert_eq!(ammo, 2);
    assert_eq!(hyperblaster_fire_gate(Some((6, 0.75)), frame_time), HyperblasterFireGate::Ready);
    assert!(advance_hyperblaster_release(&mut fire, &mut release, 6, false, ammo, 0.01, frame_time));
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Start);
    fire = start_weapon_fire_animation(fire, 6);
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Wait);
    assert!(!advance_hyperblaster_release(&mut fire, &mut release, 2, true, ammo, 0.01, frame_time));
    assert_eq!(fire, None);
    assert_eq!(hyperblaster_fire_gate(fire, frame_time), HyperblasterFireGate::Start);
    assert_eq!(hyperblaster_fire_gate(Some((6, 0.329)), f32::NAN), HyperblasterFireGate::Wait);
    assert_eq!(hyperblaster_fire_gate(Some((6, 0.34)), f32::NAN), HyperblasterFireGate::Ready);
}

#[test]
pub(super) fn elektra_loop_requires_active_firing_and_ammunition() {
    let active = |in_game, held, console, finished, noclip, weapon, ammo, fire| {
        elektra_loop_should_play(in_game, held, console, finished, noclip, weapon, ammo, fire, 0.033)
    };
    assert!(active(true, true, false, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, false, 7, 1, Some((7, 0.1))));
    assert!(!active(false, true, false, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, false, false, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, true, false, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, true, false, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, true, 7, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, false, 6, 1, Some((7, 0.4))));
    assert!(!active(true, true, false, false, false, 7, 0, Some((7, 0.4))));
    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let wav = SfxPlayer::load_wav(&Path::new(&data).join("Sounds"), "weapon/elektra/elektra_fire_loop.wav").unwrap();
        assert!(!wav.pcm.is_empty());
    }
}

#[test]
pub(super) fn machinegun_elektra_and_sonic_ammo_slot_match_og() {
    assert_eq!(weapon_ammo_slot(6), 6);
    assert_eq!(weapon_ammo_slot(8), 6);
    assert_eq!(weapon_ammo_slot(7), 7);

    let mut mg = MachinegunEvents::default();
    assert_eq!(mg.advance(0.01, 0.033), 0);
    assert_eq!(mg.advance(0.033, 0.033), 1); // frame 21
    assert_eq!(mg.advance(0.099, 0.033), 0); // enters loop at 3 * 0.033
    assert_eq!(mg.advance(0.100, 0.033), 1); // loop frame 31
    assert_eq!(mg.advance(0.100 + 3.0 * 0.033 * 1.5, 0.033), 1); // loop frame 34

    let mut el = ElektraEvents::new(0.033);
    assert_eq!(el.advance(0.10, 0.033), 0); // startup 20..30
    assert_eq!(el.advance(0.32, 0.033), 0);
    assert_eq!(el.advance(0.33, 0.033), 0); // install loop
    assert_eq!(el.advance(0.364, 0.033), 2); // frames 30 and 31

    let rules = crate::frontend::map_view::WeaponRulesOverrides::default();
    let owned = [true, true, false, false, false, false, true, false, true];
    let mut ammo = [999, 10, 0, 0, 0, 0, 100, 0, 0];
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 1, &rules), Some(8));
    assert_eq!(rules.sonic_shot_size, 20);
    ammo[6] = rules.sonic_shot_size - 1; // enough for HyperBlaster (6), not Sonic (8)
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 1, &rules), Some(6));
    ammo[6] = 0;
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 6, &rules), Some(1));
    ammo[1] = 0;
    assert_eq!(best_available_weapon_on_empty(&owned, &ammo, 1, &rules), Some(0));

    if let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
        let dm = std::fs::read(Path::new(&data).join("Scripts/DMRules.scr")).unwrap();
        let arcade = crate::frontend::map_view::parse_weapon_rules_from_script(&dm, "Arcade");
        let tactical = crate::frontend::map_view::parse_weapon_rules_from_script(&dm, "Tactical");
        assert_eq!(arcade.damages[6], 17);
        assert_eq!(tactical.damages[6], 75);
        assert_eq!(arcade.sonic_shot_size, 100);
    }
}

#[cfg(test)]
pub(super) fn bot_shot_gain(source: [f32; 3], listener: [f32; 3]) -> f32 {
    let distance = source.iter().zip(listener).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
    if !distance.is_finite() { return 0.0; }
    (1.0 - (distance - 128.0).max(0.0) / 1920.0).clamp(0.0, 1.0)
}

pub(super) const HUD_WEAPONS: [&str; 9] = [
    "Pistol",
    "MachineGun",
    "Shotgun",
    "Grenade Launcher",
    "Rifle",
    "Rocket Launcher",
    "HyperBlaster",
    "Elektra",
    "Sonic",
];

// Preview scoring: a player frag is credited on a bot's alive-to-dead
// transition during player weapon processing; team kills subtract one.
pub(super) fn player_frag_delta(team_game: bool, victim_team: Option<&[u8]>) -> i32 {
    if team_game && victim_team == Some(b"1") { -1 } else { 1 }
}

pub(super) fn preview_team_scores(player_frags: i32, bots: &[(Option<&[u8]>, i32)]) -> (i32, i32) {
    let mut scores = (player_frags, 0i32);
    for (team, frags) in bots {
        match *team {
            Some(b"1") => scores.0 = scores.0.saturating_add(*frags),
            Some(b"2") => scores.1 = scores.1.saturating_add(*frags),
            _ => {}
        }
    }
    scores
}

// Stable ties retain roster order (local player first); this is a preview
// ordering, not a claim about the original game's tie-break rules.
pub(super) fn preview_standings(scores: &[(i32, u32)]) -> Vec<usize> {
    let mut order: Vec<_> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].0.cmp(&scores[a].0).then(scores[a].1.cmp(&scores[b].1)));
    order
}

pub(super) fn visible_standings(total: usize, capacity: usize) -> (usize, usize) {
    if total <= capacity { (total, 0) }
    else if capacity == 0 { (0, total) }
    else { (capacity - 1, total - (capacity - 1)) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MatchResult { Win, Loss, Draw }

pub(super) fn match_clock_seconds(limit: Option<f32>, elapsed: f32) -> u32 {
    match limit {
        Some(seconds) if seconds > 0.0 => (seconds - elapsed).max(0.0).ceil() as u32,
        _ => elapsed as u32,
    }
}

/// Modes 5 and 6 share the signed Blue-first checks at 0x100528c1.
/// The native campaign player is on Blue.
pub(super) fn point_match_result(
    limit: Option<i32>, [blue, red]: [i32; 2], timed_out: bool,
) -> Option<(MatchResult, &'static str)> {
    if let Some(target) = limit.filter(|&n| n > 0) {
        // The shipped CaptureHit strings refer to flags; use the point messages.
        if blue >= target { return Some((MatchResult::Win, "BlueHit")); }
        if red >= target { return Some((MatchResult::Loss, "RedHit")); }
    }
    if !timed_out { return None; }
    let result = match blue.cmp(&red) {
        std::cmp::Ordering::Greater => MatchResult::Win,
        std::cmp::Ordering::Less => MatchResult::Loss,
        std::cmp::Ordering::Equal => MatchResult::Draw,
    };
    Some((result, "TimeLimitHit"))
}

pub(super) fn match_reason_fallback(key: &str) -> &'static [u8] {
    match key {
        "BlueHit" => b"Blue reached the point limit",
        "RedHit" => b"Red reached the point limit",
        "TimeLimitHit" => b"Time limit hit",
        _ => b"Frag limit hit",
    }
}

pub(super) fn team_match_result(limit: Option<i32>, blue: i32, red: i32) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    if blue < limit && red < limit { return None; }
    Some(match blue.cmp(&red) {
        std::cmp::Ordering::Greater => MatchResult::Win,
        std::cmp::Ordering::Less => MatchResult::Loss,
        std::cmp::Ordering::Equal => MatchResult::Draw,
    })
}

pub(super) fn deathmatch_result(limit: Option<i32>, player: i32, bots: impl Iterator<Item = i32>) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    let best_bot = bots.max();
    if player < limit && best_bot.is_none_or(|score| score < limit) { return None; }
    Some(match best_bot {
        Some(score) if score > player => MatchResult::Loss,
        Some(score) if score == player => MatchResult::Draw,
        _ => MatchResult::Win,
    })
}

pub(super) struct ActiveGameSession {
    pub(super) zoom: ViewZoom,
    pub(super) mission_title: String,
    pub(super) task_type: String,
    pub(super) score_limit: Option<i32>,
    pub(super) time_limit_secs: Option<f32>,
    pub(super) mission_index: Option<usize>,
    /// Active SP mission-briefing overlay text (matches `g_szClient_center_status_text`
    /// + `g_Server_instance.nTaskState == TASK_STATE_BRIEFING_SHOWN (2)` /
    /// `CMF_SHOW_BRIEFING_TEXT | CMF_HIDE_HUD | CMF_TASK_BRIEFING_BIT_8 = 0x0e`).
    /// While `Some`, world/bots are frozen, player moves in `PM_SPECTATOR` free-fly,
    /// HUD/crosshair/viewmodel are hidden, and left-click or jump dismisses into active play.
    pub(super) briefing_text: Option<Vec<u8>>,
    pub(super) match_result: Option<MatchResult>,
    pub(super) match_end_reason: Option<&'static str>,
    pub(super) announcement_remaining: f32,
    pub(super) ctf: Option<crate::engine::ctf::CtfMatch>,
    pub(super) team_score_audio: crate::engine::ctf::TeamScoreAudio,
    pub(super) deathmatch_score_audio: crate::engine::ctf::DeathmatchScoreAudio,
    pub(super) bot_skill: usize,
    pub(super) feet_pos: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) on_ground: bool,
    pub(super) knockback_time: f32,
    pub(super) landing_time: f32,
    pub(super) noclip: bool,
    pub(super) god: bool,
    pub(super) notarget: bool,
    pub(super) fly: bool,
    pub(super) health: i32,
    pub(super) deaths: u32,
    pub(super) frags: i32,
    pub(super) armor: i32,
    pub(super) active_weapon: usize,
    pub(super) owned_weapons: [bool; 9],
    pub(super) ammo: [i32; 9],
    pub(super) fire_cooldown: f32,
    pub(super) recoil_kick: f32,
    pub(super) weapon_fire_animation: Option<(usize, f32)>,
    pub(super) elektra_release_elapsed: Option<f32>,
    pub(super) machinegun_release_elapsed: Option<f32>,
    pub(super) hyperblaster_release_elapsed: Option<f32>,
    pub(super) hyperblaster_events: Option<HyperblasterEvents>,
    pub(super) machinegun_events: Option<MachinegunEvents>,
    pub(super) elektra_events: Option<ElektraEvents>,
    pub(super) muzzle_flash_timer: f32,
    pub(super) projectiles: Vec<crate::frontend::map_view::Projectile>,
    pub(super) impacts: Vec<crate::frontend::map_view::ImpactEffect>,
    pub(super) hurt_cooldown: f32,
    pub(super) teleport_cooldown: f32,
    pub(super) jumppad_cooldown: f32,
    pub(super) player_model: Vec<u8>,
    pub(super) water_level: u8,
    pub(super) underwater_sound_timer: f32,
    pub(super) air_deadline: f32,
    pub(super) liquid_pain_until: f32,
    pub(super) drown_damage: i32,
    pub(super) step_sound_cooldown: f32,
    pub(super) pain_sound_cooldown: f32,
    pub(super) brass_sound_timer: Option<f32>,
    pub(super) weapon_rules: crate::frontend::map_view::WeaponRulesOverrides,
    pub(super) sonic_clouds: Vec<crate::frontend::map_view::SonicCloud>,
    pub(super) weapon_switch: Option<WeaponSwitchState>,
    pub(super) pending_weapon_switch: Option<usize>,
    pub(super) weapon_hand: u8,
    pub(super) v_gun_offset: [f32; 3],
    pub(super) tactical_bleed: [i8; 4],
    pub(super) tactical_bleed_accum: f32,
    pub(super) tactical_bleed_drop_timer: f32,
    pub(super) tactical_organ_damage: [i16; 4],
    /// Per-alias-group accumulated damage (`CEntity + 0x208`, clamped to `[0.0, 100.0]`).
    pub(super) body_group_damage: [f32; 8],
    /// Per-alias-group progressive damage level (`CEntity + 0x334`: `0`, `1`, or `2`).
    pub(super) body_group_levels: [u8; 8],
    pub(super) view_weapon_spring: ViewWeaponSpring,
    pub(super) medipacks: i32,
    pub(super) boomer_timer: f32,
    pub(super) protector_timer: f32,
    pub(super) protector_regen_timer: f32,
    pub(super) fatality_timer: f32,
    pub(super) target_player_hint: Option<(String, u8, f32)>,
    pub(super) damage_view_kick: (f32, f32, f32),
    pub(super) damage_indicator: Option<(f32, f32, f32)>,
    pub(super) weapon_bar_highlight_timer: f32,
    /// Last picked-up item's simple icon (`CItemDef+0x28`) and elapsed seconds (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`).
    pub(super) last_pickup_hud: Option<(&'static str, f32)>,
    pub(super) match_elapsed: f32,
    pub(super) third_person: bool,
    pub(super) bob_cycle: f32,
    pub(super) bob_xy_speed: f32,
    pub(super) view_origin_spring: ViewOriginSpring,
    pub(super) view_origin_spring_offset: [f32; 3],
    pub(super) death_cam: Option<DeathCamera>,
    pub(super) respawn_input_locked: bool,
    pub(super) death_gibbed: bool,
    pub(super) death_raw_health: i32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct ViewWeaponSpring {
    pub(super) offset: [f32; 3],
    pub(super) vel: [f32; 3],
    pub(super) prev_yaw: f32,
    pub(super) prev_pitch: f32,
    pub(super) initialized: bool,
}

impl ViewWeaponSpring {
    /// Damped 3-axis viewmodel lag matching `ClientCalculateViewWeaponTransform` (`0x10014650`)
    /// and `StepDampedSpringVector3` (`0x1001bdc0`) using `v_mViewKolbasa_*` defaults.
    pub(super) fn step(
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

#[derive(Clone, Copy, Default)]
pub(super) struct ViewOriginSpring {
    pub(super) offset: [f32; 3],
    pub(super) vel: [f32; 3],
    pub(super) prev_origin: [f32; 3],
    pub(super) prev_vel: [f32; 3],
    pub(super) initialized: bool,
}

impl ViewOriginSpring {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Damped 3-axis view-origin spring matching `g_Client_view_origin_spring` in
    /// `ClientApplyFirstPersonViewOffsets` (`0x10015030`) and `StepDampedSpringVector3` (`0x1001bdc0`).
    pub(super) fn step(&mut self, origin: [f32; 3], vel: [f32; 3], dt: f32) -> [f32; 3] {
        if !self.initialized || dt <= 0.0 {
            self.prev_origin = origin;
            self.prev_vel = vel;
            self.initialized = true;
            return [0.0; 3];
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
        self.offset[0] = self.offset[0].clamp(-10.0, 10.0);
        self.offset[1] = self.offset[1].clamp(-10.0, 10.0);
        self.offset[2] = self.offset[2].clamp(-30.0, 30.0);
        if self.offset[2] > 7.0 {
            self.offset[2] = 7.0;
            if self.vel[2] > 0.0 {
                self.vel[2] *= 0.1;
            }
        }

        let mut remaining = dt.clamp(0.001, 1.0);
        while remaining > 0.0 {
            let sub = remaining.min(0.02);
            remaining -= sub;
            let impulse_scale = 0.7f32;
            let damping = 4.0f32;
            let base_stiffness = 0.0002f32;
            for i in 0..3 {
                let stiffness = if i == 2 && self.offset[2] > 0.0 {
                    base_stiffness + 5.5
                } else {
                    base_stiffness
                };
                let old_off = self.offset[i];
                self.offset[i] -= self.vel[i] * impulse_scale * sub;
                let d = damping * sub;
                self.offset[i] /= 1.0 + d + d * d * d;
                let s = (stiffness + 1e-5) * sub;
                if self.offset[i] <= 0.0 {
                    self.offset[i] = (self.offset[i] + s).min(0.0);
                } else {
                    self.offset[i] = (self.offset[i] - s).max(0.0);
                }
                self.vel[i] += sub * 50.0 * (old_off + self.offset[i]) * 0.5;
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
pub(super) fn view_origin_spring_smooths_step_up_and_decays_to_zero() {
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

pub(super) fn shotgun_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = crate::frontend::map_view::shotgun_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
}

pub(super) fn grenade_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = crate::frontend::map_view::grenade_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
}

#[test]
pub(super) fn grenade_reload_sound_crosses_boundary_once_even_on_long_frames() {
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
pub(super) fn shotgun_reload_sound_crosses_boundary_once_even_on_long_frames() {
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

#[derive(Clone, Copy)]
pub(super) struct DeathCamera {
    pub elapsed: f64,
    pub yaw: f32,
}

impl DeathCamera {
    // PlayerDie (10116d40) sets the deadline. ServerProcessClientMoveCommand
    // (1004d940) checks the current attack bit and uses strict comparisons.
    pub(super) fn advance(&mut self, dt: f32, attack: bool, force_delay: f32) -> bool {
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
pub(super) struct ViewZoom {
    pub(super) enabled: bool,
    pub(super) fraction: f32,
}

impl ViewZoom {
    pub(super) fn advance(&mut self, dt: f32) {
        let step = dt / 0.15;
        self.fraction = (self.fraction + if self.enabled { step } else { -step }).clamp(0.0, 1.0);
    }

    // Native display settings use vertical degrees; ShineEng interpolates horizontally.
    pub(super) fn vertical_fov(&self, base: f32, zoom: f32, width: i32, height: i32) -> f32 {
        if self.fraction == 0.0 {
            return base;
        }
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let normal = 2.0 * ((base * 0.5).to_radians().tan() * aspect).atan().to_degrees();
        let horizontal = normal + (zoom - normal) * self.fraction;
        2.0 * ((horizontal * 0.5).to_radians().tan() / aspect).atan().to_degrees()
    }
}

pub(super) fn single_shot_time(weapon: usize, ft: f32) -> Option<f32> {
    match weapon {
        0 | 3 | 4 | 5 => Some(ft),
        2 => Some(2.0 * ft),
        8 => Some(crate::frontend::map_view::sonic_cycle_times(ft).0),
        _ => None,
    }
}

impl ActiveGameSession {
    pub(super) fn apply_hurt_trigger(&mut self, map: &crate::frontend::map_view::LoadedMap, now: f32) -> Option<i32> {
        if self.health <= 0 || self.hurt_cooldown > 0.0 || self.noclip { return None; }
        let mut armor = self.armor;
        let dmg = map.touch_hurt(self.feet_pos, now, &mut armor, self.weapon_rules.tactical_mode)?;
        if dmg < 0 {
            self.health = (self.health - dmg).min(200);
            return None;
        }
        if self.god || dmg == 0 { return None; }
        self.armor = armor;
        self.health -= dmg;
        Some(dmg)
    }

    // UpdatePlayerWaterAndHazardDamage (10117f90) uses absolute f32
    // deadlines. Drowning advances the previous deadline, not the hit time.
    pub(super) fn apply_liquid_damage(&mut self, map: &crate::frontend::map_view::LoadedMap,
                                     now: f32) -> Option<(i32, bool)> {
        if self.water_level != 3 || self.god || self.noclip {
            self.air_deadline = now + 20.0;
            self.drown_damage = 2;
        }
        if self.health <= 0 || self.god || self.noclip || self.water_level == 0 { return None; }
        let drowning = self.water_level == 3 && now > self.air_deadline;
        let damage = if drowning {
            self.air_deadline += 1.0;
            self.drown_damage = (self.drown_damage + 2).min(15);
            self.liquid_pain_until = now + 0.2;
            self.drown_damage
        } else {
            if now < self.liquid_pain_until { return None; }
            let amount = map.liquid_hazard_at(self.feet_pos, self.water_level);
            if amount == 0 { return None; }
            self.liquid_pain_until = now + 0.7;
            amount - crate::frontend::map_view::apply_armor_absorption(
                amount, &mut self.armor, self.weapon_rules.tactical_mode, 0)
        };
        self.health -= damage;
        Some((damage, drowning))
    }

    // ThinkWeapon dispatches the incoming attack on the first draw update.
    // A released press from an earlier holster update is never queued.
    pub(super) fn can_start_attack(&self, attack: bool, ft: f32) -> bool {
        if !attack || self.fire_cooldown > 0.0 ||
            matches!(self.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
            return false;
        }
        match self.active_weapon {
            1 => self.machinegun_release_elapsed.is_none()
                && !matches!(self.weapon_fire_animation, Some((1, _))),
            6 => hyperblaster_fire_gate(self.weapon_fire_animation, ft) == HyperblasterFireGate::Start,
            7 => !matches!(self.weapon_fire_animation, Some((7, _))),
            _ => true,
        }
    }

    /// True exactly on the holster-to-draw handoff (weapon change sound).
    pub(super) fn advance_weapon_switch(&mut self, dt: f32, ft: f32) -> bool {
        use crate::frontend::map_view::weapon_switch_duration;
        match self.weapon_switch.as_mut() {
            Some(WeaponSwitchState::Holster { target, elapsed }) => {
                *elapsed += dt;
                if *elapsed >= weapon_switch_duration(self.active_weapon, false, ft) {
                    self.active_weapon = *target;
                    self.fire_cooldown = 0.0;
                    self.weapon_fire_animation = None;
                    self.pending_weapon_switch = None;
                    self.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
                    self.weapon_bar_highlight_timer = 1.5;
                    return true;
                }
            }
            Some(WeaponSwitchState::Draw { elapsed }) => {
                *elapsed += dt;
                if *elapsed >= weapon_switch_duration(self.active_weapon, true, ft) {
                    self.weapon_switch = None;
                }
            }
            None => {}
        }
        false
    }

    pub(super) fn signed_stride(&self) -> f32 {
        let wave = ((self.bob_cycle * 2.0).fract() * std::f32::consts::PI).sin().abs();
        if self.bob_cycle >= 0.5 { -wave } else { wave }
    }

    pub(super) fn hud_clock(&self) -> u32 {
        let countdown = self.task_type.eq_ignore_ascii_case("Domination");
        match_clock_seconds(if countdown { self.time_limit_secs } else { None }, self.match_elapsed)
    }

    pub(super) fn reset_death_loadout(&mut self) {
        self.zoom = ViewZoom::default();
        self.active_weapon = 0;
        self.owned_weapons = [true, false, false, false, false, false, false, false, false];
        self.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
        self.fire_cooldown = 0.0;
        self.recoil_kick = 0.0;
        self.weapon_fire_animation = None;
        self.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
        self.pending_weapon_switch = None;
        self.elektra_release_elapsed = None;
        self.machinegun_release_elapsed = None;
        self.hyperblaster_release_elapsed = None;
        self.hyperblaster_events = None;
        self.machinegun_events = None;
        self.elektra_events = None;
        self.muzzle_flash_timer = 0.0;
        self.water_level = 0;
        self.underwater_sound_timer = 0.0;
        self.air_deadline = self.match_elapsed + 20.0;
        self.liquid_pain_until = 0.0;
        self.drown_damage = 2;
        self.step_sound_cooldown = 0.0;
        self.pain_sound_cooldown = 0.0;
        self.brass_sound_timer = None;
        self.tactical_bleed = [0; 4];
        self.tactical_bleed_accum = 0.0;
        self.tactical_bleed_drop_timer = 0.0;
        self.tactical_organ_damage = [0; 4];
        self.body_group_damage = [0.0; 8];
        self.body_group_levels = [0; 8];
        self.view_weapon_spring = ViewWeaponSpring::default();
        self.medipacks = 0;
        self.boomer_timer = 0.0;
        self.protector_timer = 0.0;
        self.protector_regen_timer = 0.0;
        self.fatality_timer = 0.0;
        self.target_player_hint = None;
        self.damage_view_kick = (0.0, 0.0, 0.0);
        self.bob_cycle = 0.0;
        self.bob_xy_speed = 0.0;
        self.view_origin_spring.reset();
        self.view_origin_spring_offset = [0.0; 3];
        self.death_cam = None;
        self.respawn_input_locked = true;
        self.death_gibbed = false;
        self.death_raw_health = 0;
    }
}

pub(super) fn weapon_fire_sound_candidates(weapon_idx: usize) -> &'static [&'static str] {
    match weapon_idx {
        0 => &["weapon/pistol/shot_2.wav"],
        1 => &["weapon/mg/mg_1.wav", "weapon/mg/mg_2.wav"],
        2 => &["weapon/shotgun/shot_1.wav"],
        3 => &["weapon/gl/shot.wav"],
        4 => &["weapon/rifle/shot.wav"],
        5 => &["weapon/rl/rl_6_1.wav", "weapon/rl/rl_4_1.wav", "weapon/rl/rl_1_1.wav"],
        6 => &["weapon/hyperblaster/shot.wav"],
        7 => &["weapon/elektra/elektra_fire_loop.wav"],
        _ => &["weapon/supersonic/shot.wav"],
    }
}

pub(super) fn play_weapon_fire_sound(sfx: &mut SfxPlayer, weapon_idx: usize, source: Option<[f32; 3]>) {
    if weapon_idx == 7 && source.is_none() {
        return;
    }
    let candidates = weapon_fire_sound_candidates(weapon_idx);
    match source {
        Some(pos) => {
            let gain = if weapon_idx == 7 { 0.8 } else { 1.0 };
            sfx.play_variant_at(candidates, pos, gain);
        }
        None => sfx.play_variant(candidates),
    }
}

pub(super) fn play_breakable_sound(sfx: &mut SfxPlayer, map: &mut crate::frontend::map_view::LoadedMap, pos: [f32; 3]) {
    if let Some(custom) = map.take_last_break_sound() {
        sfx.play_at(&custom, pos, 1.0);
    } else {
        sfx.play_variant_at(&["misc/glass_1.wav", "misc/glass_2.wav"], pos, 1.0);
    }
}

pub(super) fn play_player_pain_sound(sfx: &mut SfxPlayer, sess: &mut ActiveGameSession) {
    if sess.pain_sound_cooldown <= 0.0 {
        sfx.play_player_model_sound(&sess.player_model, player_pain_filename(sess.health), 1.0);
        sess.pain_sound_cooldown = 0.5;
    }
}

pub(super) fn normalize_player_model_name(raw: Option<&[u8]>) -> Vec<u8> {
    let Some(raw) = raw else { return b"baster".to_vec(); };
    let text = String::from_utf8_lossy(raw);
    let mut name = text.trim();
    if let Some(rest) = name.strip_prefix("players/").or_else(|| name.strip_prefix("players\\"))
        .or_else(|| name.strip_prefix("Players/")).or_else(|| name.strip_prefix("Players\\"))
    {
        name = rest;
    }
    if let Some(stem) = name.strip_suffix(".smd").or_else(|| name.strip_suffix(".SMD")) {
        name = stem;
    }
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        name.as_bytes().to_vec()
    } else {
        b"baster".to_vec()
    }
}

/// Matches OG `CRuleTask::RuleTaskParse` (`0x100501f0`) Deathmatch aliases.
pub(super) fn is_dm_task_type(task_type: &str) -> bool {
    task_type.eq_ignore_ascii_case("Deathmatch") || task_type.eq_ignore_ascii_case("DM")
}

/// Matches OG `CRuleTask::RuleTaskParse` (`0x100501f0`) Team Deathmatch aliases:
/// `_strnicmp(s, "Team", 4) == 0 || _stricmp(s, "TDM") == 0`.
pub(super) fn is_tdm_task_type(task_type: &str) -> bool {
    (task_type.len() >= 4 && task_type.as_bytes()[..4].eq_ignore_ascii_case(b"Team"))
        || task_type.eq_ignore_ascii_case("TDM")
}

pub(super) fn is_team_game(task_type: &str) -> bool {
    is_tdm_task_type(task_type)
        || task_type.eq_ignore_ascii_case("CTF")
        || task_type.eq_ignore_ascii_case("Domination")
        || task_type.eq_ignore_ascii_case("Assault")
}

pub(super) fn play_player_death_sound(sfx: &mut SfxPlayer, sess: &ActiveGameSession) {
    // PlayerDie (0x10116d40) with flGib_health = -50.0:
    // - Gib death emits event 0x2f -> 0x56: media 0x61 (gurp1.wav) for lr300, 0x60 (drown.wav) otherwise.
    // - Non-gib death emits event 0x43: death1..3.wav.
    // Per-fragment Misc/gib_sound.wav plays on first bounce via `map.take_gib_sounds()`.
    if sess.health <= -50 {
        let is_robot = sess.player_model.eq_ignore_ascii_case(b"lr300");
        let sound = if is_robot { "gurp1.wav" } else { "drown.wav" };
        sfx.play_player_model_sound(&sess.player_model, sound, 1.0);
        return;
    }
    let variants = ["death1.wav", "death2.wav", "death3.wav"];
    let idx = (sess.deaths as usize) % variants.len();
    sfx.play_player_model_sound(&sess.player_model, variants[idx], 1.0);
}

// Always stretch the rendered game frame to cover the entire OpenGL framebuffer
// (including fullscreen when the compositor/desktop resolution differs from the
// selected game resolution) instead of rendering a small box in a corner.
pub(super) fn game_viewport(_game: (i32, i32), _window: (i32, i32), pixels: (i32, i32)) -> (i32, i32, i32, i32) {
    (0, 0, pixels.0.max(1), pixels.1.max(1))
}

// Convert SDL window-relative mouse coordinates into virtual game/UI coordinates
// matching the stretched framebuffer projection.
pub(super) fn window_to_game_coords(x: f32, y: f32, window: (i32, i32), game: (i32, i32)) -> (f32, f32) {
    if window.0 > 0 && window.1 > 0 && game.0 > 0 && game.1 > 0 {
        (
            x * game.0 as f32 / window.0 as f32,
            y * game.1 as f32 / window.1 as f32,
        )
    } else {
        (x, y)
    }
}

#[cfg(test)]
#[test]
fn weapon_cycle_skips_empty_weapons_matching_og_weapnext_weapprev() {
    // Both shipped DM profiles override the DLL's 20-cell default.
    let rules = crate::frontend::map_view::WeaponRulesOverrides {
        sonic_shot_size: 100, ..Default::default()
    };
    let owned = [true, true, true, false, false, false, true, false, true];
    let mut ammo = [999, 0, 5, 0, 0, 0, 50, 0, 0];
    // From Pistol (0) forward: skip empty MG (1) -> Shotgun (2)
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 0, true, &rules), Some(2));
    // From HyperBlaster (6) forward: skip Sonic (8) since cells 50 < 100 -> wrap to Pistol (0)
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 6, true, &rules), Some(0));
    // From Pistol (0) backward: skip Sonic (8) -> HyperBlaster (6)
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 0, false, &rules), Some(6));
    // With 100 cells, Sonic (8) becomes eligible
    ammo[6] = 100;
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 6, true, &rules), Some(8));
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 0, false, &rules), Some(8));
}

#[cfg(test)]
#[test]
fn machinegun_and_elektra_release_wait_for_startup_completion() {
    let ft = 0.033;
    // MachineGun stays in startup until 2 * ft (frame 22 OnMachineGunReadyEvent)
    let mut fire = Some((1, 0.5 * ft));
    let mut release = None;
    advance_machinegun_release(&mut fire, &mut release, 1, false, 10, 0.01, ft);
    assert_eq!((fire, release), (Some((1, 0.5 * ft)), None));
    fire = Some((1, 2.0 * ft));
    advance_machinegun_release(&mut fire, &mut release, 1, false, 10, 0.01, ft);
    assert_eq!((fire, release), (None, Some(0.0)));

    // Elektra stays in startup until 10 * ft (frame 30 OnElektraStartLoopAnim)
    let mut fire = Some((7, 5.0 * ft));
    let mut release = None;
    advance_elektra_release(&mut fire, &mut release, 7, false, 10, 0.01, ft);
    assert_eq!((fire, release), (Some((7, 5.0 * ft)), None));
    fire = Some((7, 10.0 * ft));
    advance_elektra_release(&mut fire, &mut release, 7, false, 10, 0.01, ft);
    assert_eq!((fire, release), (None, Some(0.0)));
}

#[cfg(test)]
fn test_player_session() -> ActiveGameSession {
    ActiveGameSession {
        mission_title: String::new(),
        task_type: String::new(),
        score_limit: None,
        time_limit_secs: None,
        mission_index: None,
        briefing_text: None,
        match_result: None,
        match_end_reason: None,
        announcement_remaining: 0.0,
        ctf: None,
        team_score_audio: crate::engine::ctf::TeamScoreAudio::default(),
        deathmatch_score_audio: crate::engine::ctf::DeathmatchScoreAudio::default(),
        bot_skill: 5,
        feet_pos: [0.0; 3],
        velocity: [0.0; 3],
        on_ground: true,
        knockback_time: 0.,
        landing_time: 0.,
        noclip: false,
        god: false,
        notarget: false,
        fly: false,
        health: 100,
        deaths: 0,
        frags: 0,
        armor: 0,
        active_weapon: 2,
        owned_weapons: [true, true, true, true, false, false, true, true, false],
        ammo: [999, 50, 10, 6, 0, 0, 50, 50, 0],
        fire_cooldown: 0.5,
        recoil_kick: 0.0,
        weapon_fire_animation: Some((2, 0.1)),
        elektra_release_elapsed: None,
        machinegun_release_elapsed: None,
        hyperblaster_release_elapsed: None,
        hyperblaster_events: None,
        machinegun_events: None,
        elektra_events: None,
        muzzle_flash_timer: 0.0,
        projectiles: Vec::new(),
        impacts: Vec::new(),
        hurt_cooldown: 0.0,
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        player_model: Vec::new(),
        water_level: 0,
        underwater_sound_timer: 0.0,
        air_deadline: 20.0,
        liquid_pain_until: 0.0,
        drown_damage: 2,
        step_sound_cooldown: 0.0,
        pain_sound_cooldown: 0.0,
        brass_sound_timer: None,
        weapon_rules: crate::frontend::map_view::WeaponRulesOverrides::default(),
        sonic_clouds: Vec::new(),
        weapon_switch: None,
        pending_weapon_switch: None,
        weapon_hand: 0,
        v_gun_offset: [0.0; 3],
        tactical_bleed: [0; 4],
        tactical_bleed_accum: 0.0,
        tactical_bleed_drop_timer: 0.0,
        tactical_organ_damage: [0; 4],
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        view_weapon_spring: ViewWeaponSpring::default(),
        medipacks: 0,
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        target_player_hint: None,
        damage_view_kick: (0.0, 0.0, 0.0),
        damage_indicator: None,
        weapon_bar_highlight_timer: 0.0,
        last_pickup_hud: None,
        zoom: ViewZoom::default(),
        match_elapsed: 0.0,
        third_person: false,
        bob_cycle: 0.0,
        bob_xy_speed: 0.0,
        view_origin_spring: ViewOriginSpring::default(),
        view_origin_spring_offset: [0.0; 3],
        death_cam: None,
        respawn_input_locked: false,
        death_gibbed: false,
        death_raw_health: 0,
    }
}

#[cfg(test)]
#[test]
fn mother_machine_pool_damage() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data"));
    if !data.join("Maps/tmm_dom.slv").is_file() { return; }
    let map = crate::frontend::map_view::load_slv_map("tmm_dom", &data.join("Maps"), Some(&data), |_| Some(1)).unwrap();
    let feet = [-600.0, 560.0, -600.0];
    assert_eq!(map.player_water_level([-600.0, 560.0, -556.0]), 2);
    assert_eq!(map.liquid_hazard_at(feet, 3), 0);
    // Recorded OG server clocks, 50 ms steps. The armored player survives
    // long enough for a trigger hit and drowning to coincide on tick 421.
    for (armor, mut now, death, expected) in [
        (0, 3.049998_f32, 388, (0, 0)),
        (100, 27.049873_f32, 501, (-2, 52)),
    ] {
        let mut s = test_player_session();
        s.reset_death_loadout();
        s.armor = armor;
        s.air_deadline = now + 20.0;
        s.feet_pos = feet;
        s.water_level = map.player_water_level(feet);
        for tick in 1..=death {
            now += 0.05;
            s.apply_hurt_trigger(&map, now);
            s.apply_liquid_damage(&map, now);
            if tick == 1 {
                assert_eq!((s.health, s.armor), if armor == 0 { (95, 0) } else { (98, 98) });
                assert_eq!(map.touch_hurt(feet, now, &mut 0, false), None);
            }
            if tick == 421 { assert_eq!((s.health, s.armor), (48, 58)); }
            assert_eq!(s.health <= 0, tick == death, "armor {armor}, tick {tick}");
        }
        assert_eq!((s.health, s.armor), expected);
    }
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/liquid_damage.py --tmm"]
fn original_tmm_damage_trace() {
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let map = crate::frontend::map_view::load_slv_map("tmm_dom", &data.join("Maps"), Some(&data), |_| Some(1)).unwrap();
    let trace = std::fs::read_to_string("target/effectlab/tmm-damage/damage.txt").unwrap();
    let mut rows = trace.lines();
    for (trial, armor) in [(58, 0), (59, 100)] {
        let mut s = test_player_session();
        s.reset_death_loadout();
        s.armor = armor;
        let mut now = 0.0;
        for tick in 0.. {
            let r: Vec<f32> = rows.next().expect("missing death").split_whitespace()
                .map(|v| v.parse().unwrap()).collect();
            assert_eq!((r[0], r[1]), (trial as f32, tick as f32));
            if tick == 0 { now = r[2]; } else { now += 0.05; }
            assert_eq!(now, r[2]);
            s.feet_pos = [r[3], r[4], r[5]];
            s.water_level = map.player_water_level(s.feet_pos);
            assert_eq!(s.water_level as f32, r[6]);
            assert_eq!(r[7], if tick == 0 { 0.0 } else { 32.0 });
            s.apply_hurt_trigger(&map, now);
            s.apply_liquid_damage(&map, now);
            assert_eq!((s.health as f32, s.armor as f32), (r[8], r[12]), "trial {trial} tick {tick}");
            if s.health <= 0 {
                println!("tmm_dom armor {armor}: death tick {tick}, HP {}, armor {}", s.health, s.armor);
                break;
            }
        }
    }
    assert!(rows.next().is_none());
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/liquid_damage.py"]
fn original_liquid_damage_trace() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let dir = Path::new("target/effectlab/liquid-damage");
    let map = crate::frontend::map_view::load_slv_map("EffectLab", dir, Some(Path::new(&data)), |_| Some(1)).unwrap();
    let cases = std::fs::read_to_string(dir.join("cases.txt")).unwrap();
    let trace = std::fs::read_to_string(dir.join("damage.txt")).unwrap();
    assert_eq!(cases.lines().count(), 29);
    let mut rows = trace.lines();
    let mut failures = Vec::new();
    for (trial, case) in cases.lines().chain(cases.lines()).enumerate() {
        let fields: Vec<_> = case.split_whitespace().collect();
        let name = fields[0];
        let mask: u32 = fields[1].parse().unwrap();
        let level = match fields[2] { "112" => 3, "42" => 2, "12" => 1, _ => panic!("{case}") };
        let x: f32 = fields[3].parse().unwrap();
        let mut sess = test_player_session();
        sess.reset_death_loadout();
        let initial_armor = if trial < 29 { 0 } else { 100 };
        sess.armor = initial_armor;
        let mut hits = Vec::new();
        let mut tick = 0;
        let mut now = 0.0;
        let mut mismatch = None;
        loop {
            let r: Vec<f32> = rows.next().expect("missing death").split_whitespace()
                .map(|s| s.parse().unwrap()).collect();
            assert_eq!(r.len(), 13);
            assert!(r.iter().all(|v| v.is_finite()));
            assert_eq!((r[0], r[1]), (trial as f32, tick as f32));
            if tick == 0 {
                now = r[2];
                assert_eq!((r[6], r[8]), (0.0, 100.0));
            } else {
                now += 0.05;
                assert_eq!((r[3], r[4]), (x, 160.0), "{case}");
                assert_eq!((r[6], r[7]), (level as f32, mask as f32), "{case}");
            }
            assert_eq!(now, r[2], "{case} server clock {tick}");
            sess.feet_pos = [r[3], r[4], r[5]];
            sess.water_level = map.player_water_level(sess.feet_pos);
            assert_eq!(sess.water_level as f32, r[6], "{case} immersion {tick}");
            assert_eq!((map.point_contents([r[3], r[4], r[5]+1.0]) & 56) as f32, r[7], "{case}");
            if let Some((damage, _)) = sess.apply_liquid_damage(&map, now) {
                hits.push((tick, damage));
            }
            if (sess.health as f32, sess.armor as f32) != (r[8], r[12]) && mismatch.is_none() {
                mismatch = Some(format!("{case} initial armor {initial_armor} tick {tick}: HP/armor native {}/{}, OG {}/{}",
                    sess.health, sess.armor, r[8], r[12]));
            }
            if r[8] <= 0.0 { break; }
            tick += 1;
        }
        if let Some(error) = mismatch { failures.push(error); }
        println!("{name} depth {level} armor {initial_armor}: {hits:?} death tick {tick} ({:.2}s)", tick as f32 * 0.05);
    }
    assert!(rows.next().is_none());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[cfg(test)]
#[test]
fn is_team_game_and_task_type_aliases_match_og() {
    for dm in ["Deathmatch", "deathmatch", "DM", "dm"] {
        assert!(is_dm_task_type(dm), "{dm}");
        assert!(!is_tdm_task_type(dm), "{dm}");
        assert!(!is_team_game(dm), "{dm}");
    }
    for tdm in ["Team", "team", "TeamDeathmatch", "TeamDM", "TDM", "tdm"] {
        assert!(is_tdm_task_type(tdm), "{tdm}");
        assert!(is_team_game(tdm), "{tdm}");
        assert!(!is_dm_task_type(tdm), "{tdm}");
    }
    for mode in ["CTF", "ctf", "Domination", "domination", "Assault", "assault"] {
        assert!(is_team_game(mode), "{mode}");
        assert!(!is_dm_task_type(mode), "{mode}");
        assert!(!is_tdm_task_type(mode), "{mode}");
    }
    for non_team in ["ProtectRules", "FragsFromPlace", "FragToFlag", "BotSniper", "ProtectFriend", ""] {
        assert!(!is_team_game(non_team), "{non_team}");
        assert!(!is_dm_task_type(non_team), "{non_team}");
        assert!(!is_tdm_task_type(non_team), "{non_team}");
    }
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/weapon_switch.py --fire"]
fn original_weapon_fire_trace() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let data = Path::new(&data);
    let map = crate::frontend::map_view::load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let trace = std::fs::read_to_string("target/effectlab/weapon-fire/fire.txt").unwrap();
    let rows: Vec<_> = trace.lines().map(|line| {
        let fields: Vec<_> = line.split_whitespace().map(|s| s.parse::<f32>().unwrap()).collect();
        assert_eq!(fields.len(), 10);
        assert!(fields.iter().all(|v| v.is_finite()));
        fields
    }).collect();
    assert_eq!(rows.len(), 8250);
    let views = std::fs::read_to_string("target/effectlab/weapon-fire/switch.txt").unwrap();
    let views: Vec<_> = views.lines().map(|line| {
        let fields: Vec<_> = line.split_whitespace().map(|s| s.parse::<f32>().unwrap()).collect();
        assert_eq!(fields.len(), 12);
        fields
    }).collect();
    assert_eq!(views.len(), rows.len());
    let mut failures = Vec::new();
    for trial in 1..=54 {
        let source = (trial - 1) % 9;
        let target = trial % 9;
        let case = (trial - 1) / 9;
        let group = &rows[trial*150..(trial+1)*150];
        let label = format!("{} -> {} {}", source, target,
            ["tap", "short hold", "draw", "idle", "last holster", "hold"][case]);
        let mut sess = test_player_session();
        sess.reset_death_loadout();
        sess.active_weapon = source;
        sess.owned_weapons.fill(true);
        sess.ammo.fill(100);
        let old_ft = map.view_weapon_frame_time(source);
        let ft = map.view_weapon_frame_time(target);
        assert!(request_weapon_switch(&mut sess, target, old_ft));
        let mut accepted = None;
        let mut shot = None;
        let mut mg = MachinegunEvents::default();
        let mut hb = HyperblasterEvents::default();
        let mut el = ElektraEvents::new(ft);
        let mut og_start = None;
        let mut og_shot = None;
        let mut handoff = None;
        let mut held_ticks = 0;
        for i in 1..149 {
            let r = &group[i];
            assert_eq!(r[0], (trial*150+i) as f32);
            assert!(r[8] > 0.0, "{label}: player died");
            // Client prediction is one command ahead of local DM server
            // processing. Check both action slots against that same input.
            let server = &group[i+1];
            let view = &views[trial*150+i];
            let held = server[3] == 1.0;
            held_ticks += usize::from(held);
            let dt = r[1] - group[i-1][1];
            assert!((0.045..0.055).contains(&dt));
            if i > 1 && sess.advance_weapon_switch(dt, map.view_weapon_frame_time(sess.active_weapon)) {
                handoff = Some(i);
            }
            assert_eq!(sess.active_weapon as f32, r[2], "{label} tick {i}");
            if accepted.is_none() && sess.can_start_attack(held, ft) {
                assert_eq!(sess.active_weapon, target);
                accepted = Some(i);
                sess.weapon_switch = None;
                sess.weapon_fire_animation = Some((target, 0.0));
            }
            if accepted.is_some() && accepted != Some(i) && shot.is_none() {
                advance_elektra_release(&mut sess.weapon_fire_animation, &mut sess.elektra_release_elapsed,
                    target, held, sess.ammo[7], dt, ft);
                advance_machinegun_release(&mut sess.weapon_fire_animation, &mut sess.machinegun_release_elapsed,
                    target, held, sess.ammo[1], dt, ft);
                advance_hyperblaster_release(&mut sess.weapon_fire_animation, &mut sess.hyperblaster_release_elapsed,
                    target, held, sess.ammo[6], dt, ft);
                if let Some((_, elapsed)) = &mut sess.weapon_fire_animation {
                    *elapsed += dt;
                    let fired = match target {
                        1 => mg.advance(*elapsed, ft) > 0,
                        6 => hb.advance(*elapsed, ft) > 0,
                        7 => el.advance(*elapsed, ft) > 0,
                        _ => *elapsed >= single_shot_time(target, ft).unwrap(),
                    };
                    if fired { shot = Some(i); }
                }
            }
            let fire_range = [(50,60),(20,23),(20,35),(20,30),(20,25),(20,75),(23,33),(20,30),(20,60)][target];
            if (server[5] as usize, server[6] as usize) == fire_range && server[2] == target as f32 {
                og_start.get_or_insert(i);
            }
            if og_start.is_none() || og_start == Some(i) {
                let predicted = view[2] == target as f32 && (view[3] as usize, view[4] as usize) == fire_range;
                assert_eq!(predicted, og_start == Some(i), "{label} prediction at {i}");
            }
            // Pistol has unlimited ammo; its server callback kicks pitch by -2.
            if server[7] < 900.0 || (target == 0 && server[9] == -2.0) {
                og_shot.get_or_insert(i);
            }
        }
        assert!(held_ticks > 0 && handoff.is_some());
        assert_eq!(og_start.is_none(), matches!(case, 0 | 4), "{label}");
        if case == 4 { assert_eq!(group[handoff.unwrap()][3], 1.0, "{label}"); }
        if matches!(case, 1 | 5) { assert_eq!(og_start, handoff, "{label}"); }
        if matches!(case, 2 | 3) {
            let before = &group[og_start.unwrap()];
            assert_eq!((before[5] - before[6]).abs() > 1.0, case == 2, "{label}");
        }
        assert_eq!(og_shot.is_some(), !matches!(case, 0 | 4) &&
            !(case == 1 && matches!(target, 6 | 7)), "{label}");
        if accepted != og_start || shot != og_shot {
            failures.push(format!("{label}: native {accepted:?}/{shot:?}, OG {og_start:?}/{og_shot:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    println!("54 weapon switches: 18 blocked presses, 36 accepted attacks, 34 first shots, 2 canceled spin-ups");
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/weapon_switch.py"]
fn original_weapon_switch_trace_handoffs() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let data = Path::new(&data);
    let map = crate::frontend::map_view::load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let mut sess = test_player_session();
    sess.reset_death_loadout();
    sess.owned_weapons.fill(true);
    let trace = std::fs::read_to_string("target/effectlab/weapon-switch/switch.txt").unwrap();
    let mut previous = 0.0;
    let mut changes = 0;
    assert_eq!(trace.lines().count(), 820);
    for (n, line) in trace.lines().enumerate() {
        let r: Vec<f32> = line.split_whitespace().map(|x| x.parse().unwrap()).collect();
        let ft = map.view_weapon_frame_time(sess.active_weapon);
        let changed = if n > 80 && n <= 721 && n % 80 == 1 {
            assert!(request_weapon_switch(&mut sess, (n / 80) % 9, ft));
            false
        } else {
            sess.advance_weapon_switch(if n == 0 { 0.0 } else { r[1] - previous }, ft)
        };
        previous = r[1];
        changes += usize::from(changed);
        assert_eq!(sess.active_weapon as f32, r[2], "weapon at {n}");
        let expected = if (r[4] - r[3]).abs() <= 1.0 { None }
            else { Some(n < 81 || sess.active_weapon == (n / 80) % 9) };
        let phase = sess.weapon_switch.map(|s| matches!(s, WeaponSwitchState::Draw { .. }));
        assert_eq!(phase, expected, "phase at {n}");
    }
    assert_eq!(changes, 9);
}

#[cfg(test)]
#[test]
fn request_weapon_switch_respects_busy_state_dedupes_holster_and_interrupts_draw() {
    let mut sess = test_player_session();
    let ft = 0.033;
    // Shotgun mid-fire/reload (fire_cooldown > 0): switch is queued, does not cancel shot
    assert!(request_weapon_switch(&mut sess, 1, ft));
    assert_eq!(sess.pending_weapon_switch, Some(1));
    assert_eq!(sess.weapon_switch, None);
    assert_eq!(sess.weapon_fire_animation, Some((2, 0.1)));
    // Once cooldown finishes, switch starts holster immediately
    sess.fire_cooldown = 0.0;
    assert!(request_weapon_switch(&mut sess, 3, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 3, elapsed: 0.0 }));
    // Mid-holster: requesting same target is a no-op (preserves elapsed)
    sess.weapon_switch = Some(WeaponSwitchState::Holster { target: 3, elapsed: 0.2 });
    assert!(!request_weapon_switch(&mut sess, 3, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 3, elapsed: 0.2 }));
    // Mid-holster: requesting a new target updates target without resetting elapsed
    assert!(request_weapon_switch(&mut sess, 0, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 0, elapsed: 0.2 }));
    // Draw animation is immediately interruptible by a switch request
    sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.1 });
    assert!(request_weapon_switch(&mut sess, 6, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 6, elapsed: 0.0 }));
    // HyperBlaster spin-down is WEAPON_STATE_READY -> immediately interruptible
    sess.active_weapon = 6;
    sess.weapon_switch = None;
    sess.hyperblaster_release_elapsed = Some(0.2);
    assert!(!is_weapon_busy(&sess, ft));
    assert!(request_weapon_switch(&mut sess, 1, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 1, elapsed: 0.0 }));
    // MachineGun stop is WEAPON_STATE_BUSY -> queued until stop finishes
    sess.active_weapon = 1;
    sess.weapon_switch = None;
    sess.machinegun_release_elapsed = Some(0.05);
    assert!(is_weapon_busy(&sess, ft));
    assert!(request_weapon_switch(&mut sess, 0, ft));
    assert_eq!(sess.pending_weapon_switch, Some(0));
    assert_eq!(sess.weapon_switch, None);
    sess.reset_death_loadout();
    assert_eq!(sess.active_weapon, 0);
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Draw { elapsed: 0.0 }));
    assert!(!is_weapon_busy(&sess, ft));
    assert_eq!(sess.pending_weapon_switch, None);
}
