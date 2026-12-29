//! Weapon handedness, switching, ammo slots, and fire/release event trackers.

#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use super::super::audio::SfxPlayer;
use super::*;

pub(in crate::frontend::sdl3_window) fn handed_right_sign(weapon_hand: u8) -> f32 {
    match weapon_hand {
        1 => -1.0,
        2 => 0.0,
        _ => 1.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::sdl3_window) enum WeaponSwitchState {
    Holster { target: usize, elapsed: f32 },
    Draw { elapsed: f32 },
}

impl WeaponSwitchState {
    // The local third-person clip covers both halves of a switch.
    pub(in crate::frontend::sdl3_window) fn upper_progress(self, weapon: usize, frame_time: f32) -> f32 {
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
pub(in crate::frontend::sdl3_window) fn is_weapon_busy(player: &PlayerState, frame_time: f32) -> bool {
    let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    if matches!(player.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
        return true;
    }
    match player.active_weapon {
        1 => {
            // MachineGun: BUSY during 20..22 startup (until OnMachineGunReadyEvent sets state=2)
            // and during 24..30 StopMachineGunFireAnim (sets state=3).
            player.machinegun_release_elapsed.is_some()
                || player.weapon_fire_animation.is_some_and(|(w, e)| w == 1 && e < 2.0 * ft)
        }
        6 => {
            // HyperBlaster: BUSY during 23..33 spin-up; READY during 170..200 spin-down.
            player.weapon_fire_animation.is_some_and(|(w, e)| w == 6 && e < 10.0 * ft)
        }
        7 => {
            // Elektra: BUSY during 20..30 startup; READY during 50..60 stop.
            player.weapon_fire_animation.is_some_and(|(w, e)| w == 7 && e < 10.0 * ft)
        }
        _ => player.fire_cooldown > 0.0,
    }
}

/// Mirrors `SelectEntityNextWeapon` (`0x1011ab90`) + `ThinkWeapon*` holster trigger:
/// - Ignores unowned/invalid/already-active targets.
/// - If already holstering, dedupes identical target (never restarts holster) and updates target
///   in place when switching to a different weapon.
/// - If busy (`WEAPON_STATE_BUSY`), queues `pending_weapon_switch` until the current action ends.
/// - Otherwise immediately cancels draw/loop/spindown animations and begins holstering.
pub(in crate::frontend::sdl3_window) fn request_weapon_switch(
    player: &mut PlayerState,
    target: usize,
    frame_time: f32,
) -> bool {
    if target >= 9 || !player.owned_weapons[target] || player.active_weapon == target {
        return false;
    }
    if let Some(WeaponSwitchState::Holster { target: cur_target, elapsed }) = player.weapon_switch {
        if cur_target == target {
            return false;
        }
        player.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed });
        return true;
    }
    if is_weapon_busy(player, frame_time) {
        if player.pending_weapon_switch == Some(target) {
            return false;
        }
        player.pending_weapon_switch = Some(target);
        return true;
    }
    player.pending_weapon_switch = None;
    player.weapon_fire_animation = None;
    player.elektra_release_elapsed = None;
    player.machinegun_release_elapsed = None;
    player.hyperblaster_release_elapsed = None;
    player.hyperblaster_events = None;
    player.machinegun_events = None;
    player.elektra_events = None;
    player.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed: 0.0 });
    true
}

/// Cycles owned weapons with usable ammo, matching `HandleSelectNextWeaponCommand` (`0x10141560`)
/// and `HandleSelectPreviousWeaponCommand` (`0x10141420`).
pub(in crate::frontend::sdl3_window) fn cycle_owned_weapon_with_ammo(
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

pub(in crate::frontend::sdl3_window) fn weapon_ammo_slot(widx: usize) -> usize {
    if widx == 8 { 6 } else { widx }
}

pub(in crate::frontend::sdl3_window) fn weapon_ammo_cost(widx: usize, rules: &crate::frontend::map_view::WeaponRulesOverrides) -> i32 {
    if widx == 8 {
        rules.sonic_shot_size
    } else {
        crate::frontend::map_view::WEAPONS[widx].ammo_per_shot
    }
}

/// Priority order from `SwitchToBestAvailableWeaponOnEmpty` (`0x1011ad90`):
/// highest-index owned weapon (`8` down to `0`) with sufficient ammo.
pub(in crate::frontend::sdl3_window) fn best_available_weapon_on_empty(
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

pub(in crate::frontend::sdl3_window) fn elektra_loop_should_play(in_game: bool, held: bool, console_open: bool,
                            finished: bool, noclip: bool, weapon: usize, ammo: i32,
                            fire: Option<(usize, f32)>, frame_time: f32) -> bool {
    in_game && held && !console_open && !finished && !noclip && weapon == 7 && ammo > 0
        && fire.is_some_and(|(active, elapsed)| active == 7 && elapsed >= 10.0 * frame_time)
}

pub(in crate::frontend::sdl3_window) fn hyperblaster_loop_should_play(in_game: bool, console_open: bool, finished: bool, noclip: bool,
                                weapon: usize, fire: Option<(usize, f32)>,
                                events: Option<&HyperblasterEvents>) -> bool {
    in_game && !console_open && !finished && !noclip && weapon == 6
        && fire.is_some_and(|(active, _)| active == 6)
        && events.is_some_and(|events| events.loop_start.is_some())
}

#[test]
pub(in crate::frontend::sdl3_window) fn hyperblaster_rotation_loop_tracks_firing_state() {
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
pub(in crate::frontend::sdl3_window) fn start_weapon_fire_animation(current: Option<(usize, f32)>, weapon: usize) -> Option<(usize, f32)> {
    if matches!(weapon, 1 | 6 | 7) && current.is_some_and(|(active, _)| active == weapon) {
        current
    } else {
        Some((weapon, 0.0))
    }
}

pub(in crate::frontend::sdl3_window) fn advance_elektra_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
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

pub(in crate::frontend::sdl3_window) fn advance_machinegun_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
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
pub(in crate::frontend::sdl3_window) fn machinegun_release_starts_once_finishes_and_is_cleared_on_switch() {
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
pub(in crate::frontend::sdl3_window) fn elektra_release_starts_once_finishes_and_is_cleared_on_switch() {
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
pub(in crate::frontend::sdl3_window) fn elektra_ticks_preserve_animation_clock_but_new_firing_restarts() {
    assert_eq!(start_weapon_fire_animation(None, 7), Some((7, 0.0)));
    assert_eq!(start_weapon_fire_animation(Some((7, 0.4)), 7), Some((7, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((6, 0.4)), 7), Some((7, 0.0)));
    assert_eq!(start_weapon_fire_animation(Some((6, 0.4)), 6), Some((6, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((1, 0.4)), 1), Some((1, 0.4)));
    assert_eq!(start_weapon_fire_animation(Some((0, 0.4)), 0), Some((0, 0.0)));
}

pub(in crate::frontend::sdl3_window) fn advance_hyperblaster_release(fire: &mut Option<(usize, f32)>, release: &mut Option<f32>,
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
pub(in crate::frontend::sdl3_window) struct MachinegunEvents {
    pub(in crate::frontend::sdl3_window) startup_fired: bool,
    pub(in crate::frontend::sdl3_window) loop_start: Option<f32>,
    pub(in crate::frontend::sdl3_window) next_event: usize,
}

impl MachinegunEvents {
    pub(in crate::frontend::sdl3_window) fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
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
pub(in crate::frontend::sdl3_window) struct ElektraEvents {
    pub(in crate::frontend::sdl3_window) next_tick: f32,
    loop_started: bool,
}

impl ElektraEvents {
    pub(in crate::frontend::sdl3_window) fn new(frame_time: f32) -> Self {
        Self { next_tick: 10.0 * frame_time, loop_started: false }
    }

    pub(in crate::frontend::sdl3_window) fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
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
pub(in crate::frontend::sdl3_window) struct HyperblasterEvents {
    pub(in crate::frontend::sdl3_window) loop_start: Option<f32>,
    pub(in crate::frontend::sdl3_window) next_event: usize,
}

impl HyperblasterEvents {
    // Completion installs a new action; its first-frame event is delivered by
    // a later action update. Loop completion similarly re-enters at that update's
    // time instead of carrying the previous loop's overshoot forward.
    pub(in crate::frontend::sdl3_window) fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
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

    pub(in crate::frontend::sdl3_window) fn pose_elapsed(&self, elapsed: f32, frame_time: f32) -> f32 {
        self.loop_start.map_or(elapsed, |start|
            crate::frontend::map_view::hyperblaster_startup_duration(frame_time) + (elapsed - start).max(0.0))
    }
}

#[test]
pub(in crate::frontend::sdl3_window) fn hyperblaster_events_follow_descriptor_frames_and_loop_reentry() {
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
pub(in crate::frontend::sdl3_window) enum HyperblasterFireGate { Start, Wait, Ready }

pub(in crate::frontend::sdl3_window) fn hyperblaster_fire_gate(current: Option<(usize, f32)>, frame_time: f32) -> HyperblasterFireGate {
    match current {
        Some((6, elapsed)) if elapsed >= crate::frontend::map_view::hyperblaster_startup_duration(frame_time) =>
            HyperblasterFireGate::Ready,
        Some((6, _)) => HyperblasterFireGate::Wait,
        _ => HyperblasterFireGate::Start,
    }
}

#[test]
pub(in crate::frontend::sdl3_window) fn hyperblaster_release_starts_once_finishes_and_is_cleared_on_switch() {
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
pub(in crate::frontend::sdl3_window) fn hyperblaster_firing_waits_for_startup_and_restarts_after_interruption() {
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
pub(in crate::frontend::sdl3_window) fn elektra_loop_requires_active_firing_and_ammunition() {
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
pub(in crate::frontend::sdl3_window) fn machinegun_elektra_and_sonic_ammo_slot_match_og() {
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

