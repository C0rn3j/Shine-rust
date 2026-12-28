#[test]
fn pistol_action_metadata_when_available() {
    let path = std::path::Path::new("../NMG/HTT/Data/models/pistol/pistol.sma");
    if !path.exists() { return; }
    let actions = super::parse_actions(&std::fs::read(path).unwrap()).unwrap();
    let pistol = actions.iter().find(|a| a.name.eq_ignore_ascii_case(b"pistol")).unwrap();
    assert!(pistol.track_count > 0);
    assert!(pistol.frame_time.is_some());
    assert_eq!(pistol.track_count, pistol.tracks.len());
    assert!(pistol.tracks.iter().any(|track| !track.keys.is_empty()));
    assert!(pistol.tracks.iter().flat_map(|track| &track.keys)
        .all(|key| key.renderer_components(1.0).is_some()));
    for weapon in ["shotgun", "machinegun", "glauncher", "rifle", "rlauncher", "hyperblaster", "supersonic"] {
        let path = std::path::Path::new("../NMG/HTT/Data/models").join(weapon).join(format!("{weapon}.sma"));
        if path.exists() {
            let actions = super::parse_actions(&std::fs::read(&path).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(!actions.is_empty(), "{}", path.display());
        }
    }
}

#[test]
fn key_conversion_matches_original_loader() {
    let key = super::KeyFrame { frame: 51, flags: 0, rotation: [1., 2., 3.], translation: [4., 5., 6.] };
    assert_eq!(key.renderer_components(2.0), Some(([-1., 2., -3.], [-12., -8., 10.])));
    assert_eq!(key.renderer_components(f32::NAN), None);
}

#[test]
fn rejects_invalid_archive_and_ranges() {
    assert!(super::parse_actions(b"bad").is_err());
    assert!(super::clock_parse::range(-1, 1, 8).is_err());
    assert!(super::clock_parse::range(8, 1, 8).is_err());
}

#[test]
fn forward_clock_reports_crossed_frames_once() {
    let mut c = super::ForwardClock::new(50, 53, 10.0, 0.1).unwrap();
    assert_eq!(c.advance(10.0, 8).unwrap(), super::Advance { frames: vec![50], completed: false });
    assert_eq!(c.advance(10.11, 8).unwrap(), super::Advance { frames: vec![51], completed: false });
    assert_eq!(c.advance(11.0, 8).unwrap(), super::Advance { frames: vec![52, 53], completed: true });
    assert_eq!(c.advance(12.0, 8).unwrap(), super::Advance { frames: vec![], completed: false });
}

#[test]
fn forward_clock_rejection_preserves_state() {
    let mut c = super::ForwardClock::new(0, 5, 0.0, 0.1).unwrap();
    let before = c.clone();
    assert!(c.advance(1.0, 2).is_err());
    assert_eq!(c, before);
    assert!(super::ForwardClock::new(65536, 0, 0.0, 1.0).is_err());
    assert!(super::ForwardClock::new(0, 1, 0.0, f32::NAN).is_err());
}

#[test]
fn reverse_weapon_equip_and_events_cross_in_order() {
    let mut c = super::ForwardClock::new(88, 58, 1.0, 0.1).unwrap();
    assert_eq!(c.advance(1.0, 64).unwrap().frames, vec![88]);
    let step = c.advance(4.1, 64).unwrap();
    assert_eq!(step.frames.first(), Some(&87));
    assert_eq!(step.frames.last(), Some(&58));
    assert!(step.completed);
    let event = super::FrameEvent { first: 60, last: 60, movement_callback: 0, event_callback: 1 };
    assert_eq!(super::matching_events(&step.frames, &[event]), vec![(60, 0)]);
    assert!(!c.advance(5.0, 64).unwrap().completed);
}

#[test]
fn pistol_event_is_discovered_only_on_crossing_frame_51() {
    let mut table = Vec::new();
    for word in [51u32, 51, 0, 0x1011d190, u32::MAX, 0, 0, 0] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    let events = super::parse_frame_events(&table, 8).unwrap();
    assert_eq!(events[0].event_callback, 0x1011d190);
    assert_eq!(super::matching_events(&[50, 51, 52], &events), vec![(51, 0)]);
    assert!(super::parse_frame_events(&table[..16], 8).is_err());
    assert!(super::parse_frame_events(&table, 0).is_err());
}
