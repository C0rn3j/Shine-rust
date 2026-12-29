//! Client-side weapon loop audio helpers; authoritative weapon rules live in `match_sim`.

#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use super::super::audio::SfxPlayer;
pub(in crate::frontend::sdl3_window) use crate::frontend::match_sim::weapons::{
    cycle_owned_weapon_with_ammo, request_weapon_switch, weapon_ammo_slot, HyperblasterEvents,
    WeaponSwitchState,
};
#[cfg(test)]
pub(in crate::frontend::sdl3_window) use crate::frontend::match_sim::weapons::{
    advance_elektra_release, advance_hyperblaster_release, advance_machinegun_release,
    best_available_weapon_on_empty, hyperblaster_fire_gate, is_weapon_busy, ElektraEvents,
    HyperblasterFireGate, MachinegunEvents,
};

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
