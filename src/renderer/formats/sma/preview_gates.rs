//! Action metadata, track binding, weapon/player preview gates, and sparse track sampling.

use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub name: Vec<u8>,
    pub track_count: usize,
    pub frame_time: Option<f32>,
    pub tracks: Vec<BoneTrack>,
}

/// Original on-disk values, before RendOGL's coordinate conversion.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyFrame {
    pub frame: u16,
    pub flags: u32,
    pub rotation: [f32; 3],
    pub translation: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoneTrack {
    pub bone_name: Vec<u8>,
    pub keys: Vec<KeyFrame>,
}

/// Match the model-side prefix before '+' or '-', like FindSmdBoneByBaseName.
/// Duplicate model names are rejected instead of silently selecting a bone.
pub fn bind_tracks(action: &Action, bone_names: &[Vec<u8>]) -> Result<Vec<usize>, &'static str> {
    let mut result = Vec::with_capacity(action.tracks.len());
    for track in &action.tracks {
        let mut matches = bone_names.iter().enumerate().filter(|(_, name)| {
            let end = name.iter().position(|&b| b == b'+' || b == b'-').unwrap_or(name.len());
            name[..end].eq_ignore_ascii_case(&track.bone_name)
        });
        let index = matches.next().ok_or("animation bone not found")?.0;
        if matches.next().is_some() || result.contains(&index) {
            return Err("ambiguous animation bone");
        }
        result.push(index);
    }
    Ok(result)
}

/// Runtime root-track key count, including the loader's appended terminal
/// record. Refuse ambiguous bindings and empty root tracks rather than guess.
pub fn root_track_frame_limit(action: &Action, bone_names: &[Vec<u8>]) -> Option<u32> {
    let binding = bind_tracks(action, bone_names).ok()?;
    let root = binding.iter().position(|&index| index == 0)?;
    let max = action.tracks[root].keys.iter().map(|key| u32::from(key.frame)).max()?;
    Some(max + 2)
}

/// The DLL compares signed frame fields to the nonnegative root-track count.
/// Negative sentinels must not be changed by this upper clamp.
pub fn clamp_action_frame(value: u32, limit: u32) -> u32 {
    if (value as i32) >= 0 { value.min(limit) } else { value }
}

#[cfg(test)]
#[test]
fn root_track_limit_uses_bound_bone_zero_and_terminal_record() {
    let key = |frame| KeyFrame { frame, flags: 0, rotation: [0.; 3], translation: [0.; 3] };
    let track = |name: &[u8], frames: &[u16]| BoneTrack {
        bone_name: name.to_vec(), keys: frames.iter().copied().map(key).collect(),
    };
    let mut action = Action { name: b"test".to_vec(), track_count: 2, frame_time: None,
        tracks: vec![track(b"arm", &[50]), track(b"root", &[7, 2, 4])] };
    let names = vec![b"root+mesh".to_vec(), b"arm".to_vec()];
    assert_eq!(root_track_frame_limit(&action, &names), Some(9));
    assert_eq!(clamp_action_frame(15, 9), 9);
    assert_eq!(clamp_action_frame(8, 9), 8);
    assert_eq!(clamp_action_frame(u32::MAX, 9), u32::MAX);
    action.tracks[1].keys.clear();
    assert_eq!(root_track_frame_limit(&action, &names), None);
    action.tracks[1] = track(b"root", &[0]);
    assert_eq!(root_track_frame_limit(&action, &[b"root+a".to_vec(), b"root-b".to_vec(), b"arm".to_vec()]), None);
}

/// Read a submitted entity's four 0x40-byte animation slots from its embedded
/// state (entity +0x19c). This is distinct from the weapon callback state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoseSlot {
    pub action_index: usize,
    pub frame: u16,
    pub next_frame: u16,
    pub flags: u32,
    pub blend_mode: u32,
    pub fraction: f64,
    pub first: i32,
    pub last: i32,
    pub mode6_progress: Option<f32>,
}

/// One occupied slot is the first applied action, for which the original
/// renderer forces base mode regardless of the stored blend mode.
pub fn single_weapon_preview_slot(slots: &[PoseSlot]) -> Result<&PoseSlot, &'static str> {
    match slots {
        [] => Err("no action slots"),
        [slot] => Ok(slot),
        _ => Err("multiple action slots"),
    }
}

/// Supported ordered rigid layers; the first occupied slot is always base.
pub fn validate_weapon_preview_slots(slots: &[PoseSlot]) -> Result<(), &'static str> {
    if slots.is_empty() { return Err("no action slots"); }
    if slots.len() > 4 { return Err("too many action slots"); }
    if slots.iter().skip(1).any(|s| !matches!(s.blend_mode, 0 | 1 | 5 | 6 | 7)) {
        return Err("unsupported weapon blend");
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn weapon_preview_accepts_only_supported_later_layers() {
    let slot = PoseSlot { action_index: 0, frame: 1, next_frame: 2, flags: 8,
        blend_mode: 99, fraction: 0.5, first: 0, last: 2, mode6_progress: None };
    assert_eq!(validate_weapon_preview_slots(&[]), Err("no action slots"));
    assert!(validate_weapon_preview_slots(&[slot]).is_ok());
    for mode in [0, 1, 5, 6, 7] {
        assert!(validate_weapon_preview_slots(&[slot, PoseSlot { blend_mode: mode, ..slot }]).is_ok());
    }
    for mode in [99] {
        assert_eq!(validate_weapon_preview_slots(&[slot, PoseSlot { blend_mode: mode, ..slot }]), Err("unsupported weapon blend"));
    }
    assert_eq!(validate_weapon_preview_slots(&[slot; 5]), Err("too many action slots"));
}

#[cfg(test)]
#[test]
fn single_weapon_slot_uses_base_pose_regardless_of_blend_flags() {
    let mut slot = PoseSlot { action_index: 0, frame: 1, next_frame: 2, flags: 8,
        blend_mode: 0, fraction: 0.5, first: 1, last: 2, mode6_progress: None };
    assert_eq!(single_weapon_preview_slot(&[]), Err("no action slots"));
    for mode in [0, 1, 5, 6, 7] {
        slot.blend_mode = mode;
        slot.flags = 8 | 0xf0;
        assert_eq!(single_weapon_preview_slot(&[slot]), Ok(&slot));
        assert_eq!(single_weapon_preview_slot(&[slot, slot]), Err("multiple action slots"));
    }
}

/// Narrow opt-in player action shape observed in the captured engine calls.
/// Do not claim callback, movement-event, or other player action semantics.
pub fn supported_player_loop(flags: u32, first: u32, last: u32, loop_first: u32,
    loop_last: u32, events: u32, completion: u32, slot: u32) -> bool
{
    flags == 0x1001 && first <= 65535 && last <= 65535
        && loop_first == first && loop_last == last
        && events == 0 && completion == 0 && slot == 1
}

/// Observed slot-1 transition: no frame event table, no secondary range.
/// Completion is dispatched through the same bounded path as weapon actions.
pub fn supported_player_transition(flags: u32, first: u32, last: u32, loop_first: u32,
    loop_last: u32, events: u32, slot: u32) -> bool
{
    ((flags == 0x41 && slot == 1) || (flags == 0x241 && slot == 3))
        && first <= 65535 && last <= 65535
        && loop_first == u32::MAX && loop_last == u32::MAX
        && events == 0
}

/// Client standing-weapon table uses an additive second slot and a completion
/// callback to restart or replace the action. Other slot-2 actions are gated.
pub fn supported_player_standing_layer(name: &[u8], flags: u32, first: u32, last: u32,
    loop_first: u32, loop_last: u32, events: u32, slot: u32) -> bool
{
    is_player_standing_weapon_action(name) && flags == 0x21 && slot == 2
        && first <= 65535 && last <= 65535 && loop_first == u32::MAX
        && loop_last == u32::MAX && events == 0
}

pub fn is_player_standing_weapon_action(name: &[u8]) -> bool {
    const NAMES: &[&[u8]] = &[b"staying_pistol", b"staying_machinegun3", b"staying_shotgun2",
        b"staying_glauncher", b"staying_rifle", b"staying_rlauncher", b"staying_blaster", b"staying_sonic"];
    NAMES.iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// Exact running-weapon transition and repeat shapes in the selected
/// ShineEng tables at 0x1016cfe0 and 0x1016d120.
pub fn supported_player_running_weapon_layer(name: &[u8], flags: u32, first: u32, last: u32,
    loop_first: u32, loop_last: u32, events: u32, slot: u32) -> bool
{
    if !is_player_running_weapon_action(name) || slot != 2 || events != 0
        || loop_first != u32::MAX || loop_last != u32::MAX { return false; }
    if name.eq_ignore_ascii_case(b"running_pistol2") {
        return (flags == 0x41 || flags == 0x21) && first == 0 && last == 20;
    }
    (flags == 0x41 && first == 20 && last == 30)
        || (flags == 0x21 && first == 0 && last == 30)
}

pub fn is_player_running_weapon_action(name: &[u8]) -> bool {
    const NAMES: &[&[u8]] = &[b"running_pistol2", b"running_machinegun", b"running_shotgun2",
        b"running_glauncher", b"running_rifle", b"running_rlauncher", b"running_blaster", b"running_sonic"];
    NAMES.iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// Table shapes from the selected ShineEng firing transition/reset tables.
/// The event callback address is relocatable; validate its shape, not its VA.
pub fn supported_player_fire_layer(name: &[u8], flags: u32, first: u32, last: u32,
    loop_first: u32, loop_last: u32, completion: u32, slot: u32, events: &[FrameEvent]) -> bool
{
    const SHAPES: &[(&[u8], u32, u32)] = &[
        (b"firing_pistol", 1, 5), (b"firing_machinegun", 5, 26),
        (b"firing_shotgun2", 1, 10), (b"firing_glauncher", 5, 41),
        (b"firing_rifle", 5, 16), (b"firing_rlauncher", 4, 15),
        (b"firing_blaster", 5, 4), (b"firing_sonic", 5, 21),
    ];
    let Some((_, transition, repeat)) = SHAPES.iter().find(|(n, _, _)| name.eq_ignore_ascii_case(n)) else { return false; };
    if first != 0 || loop_first != u32::MAX || loop_last != u32::MAX || completion == 0 { return false; }
    if flags == 0x40041 && slot == 4 { return last == *transition && events.is_empty(); }
    flags == 0x40021 && slot == 2 && last == *repeat && matches!(events,
        [FrameEvent { first: 0, last: 26, movement_callback: 0, event_callback }] if *event_callback != 0)
}

pub fn is_player_fire_action(name: &[u8]) -> bool {
    [b"firing_pistol".as_slice(), b"firing_machinegun", b"firing_shotgun2", b"firing_glauncher",
        b"firing_rifle", b"firing_rlauncher", b"firing_blaster", b"firing_sonic"]
        .iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// Experimental player actions are enabled unless explicitly disabled.
pub fn player_action_enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value != Some(std::ffi::OsStr::new("0"))
}

#[cfg(test)]
#[test]
fn player_action_defaults_on_and_can_be_disabled() {
    assert!(player_action_enabled(None));
    assert!(player_action_enabled(Some(std::ffi::OsStr::new("1"))));
    assert!(!player_action_enabled(Some(std::ffi::OsStr::new("0"))));
}

/// Six selected ShineEng death and already-dead table entries. Callback
/// addresses relocate, so validate the event-table shape rather than its VA.
pub fn supported_player_death_action(name: &[u8], flags: u32, first: u32, last: u32,
    loop_first: u32, loop_last: u32, completion: u32, slot: u32, events: &[FrameEvent]) -> bool
{
    let Some((_, end)) = [
        (b"death_head_hit".as_slice(), 61), (b"death_abdomen_hit", 61),
        (b"back_death1", 41), (b"blow_jump_back", 41),
        (b"blow_jump_front2", 41), (b"twist_death4", 34),
    ].into_iter().find(|(candidate, _)| name.eq_ignore_ascii_case(candidate)) else { return false; };
    flags == 0x4001 && (first == 0 || first == end) && last == end
        && loop_first == u32::MAX && loop_last == u32::MAX && completion != 0 && slot == 1
        && matches!(events, [FrameEvent { first: 0, last: 20, movement_callback: 0, event_callback }] if *event_callback != 0)
}

#[cfg(test)]
#[test]
fn death_gate_accepts_only_shipped_death_and_corpse_shapes() {
    let event = FrameEvent { first: 0, last: 20, movement_callback: 0, event_callback: 1 };
    for (name, end) in [(b"death_head_hit".as_slice(), 61), (b"death_abdomen_hit", 61),
        (b"back_death1", 41), (b"blow_jump_back", 41),
        (b"blow_jump_front2", 41), (b"twist_death4", 34)] {
        let accepts = |first, last, flags, completion, slot, events: &[FrameEvent]|
            supported_player_death_action(name, flags, first, last, u32::MAX, u32::MAX, completion, slot, events);
        assert!(accepts(0, end, 0x4001, 1, 1, &[event]));
        assert!(accepts(end, end, 0x4001, 1, 1, &[event]));
        assert!(!accepts(1, end, 0x4001, 1, 1, &[event]));
        assert!(!accepts(0, end + 1, 0x4001, 1, 1, &[event]));
        assert!(!accepts(0, end, 0x4001, 1, 2, &[event]));
        assert!(!accepts(0, end, 0x4001, 0, 1, &[event]));
        assert!(!accepts(0, end, 0x4001, 1, 1, &[]));
    }
}

/// Bridge preview whitelist, not a restriction imposed by the original DLL.
/// A completed slot still contributes until the updater clears its ID.
pub fn supported_player_preview_layer(slot: &PoseSlot, action: &Action, fire_enabled: bool) -> bool {
    let name = &action.name;
    (slot.blend_mode == 1 && (is_player_standing_weapon_action(name) || is_player_running_weapon_action(name)))
        || (slot.blend_mode == 7 && (is_player_running_weapon_action(name) || name.eq_ignore_ascii_case(b"running_legs")))
        || (fire_enabled && matches!(slot.blend_mode, 1 | 7) && is_player_fire_action(name))
}

#[cfg(test)]
#[test]
fn completed_running_layer_remains_visible_until_slot_is_cleared() {
    let mut state = [0u8; 0x114];
    let write = |state: &mut [u8], slot: usize, offset: usize, value: u32| {
        let start = 0x14 + slot * 0x40 + offset;
        state[start..start + 4].copy_from_slice(&value.to_le_bytes());
    };
    write(&mut state, 0, 0, 1);
    write(&mut state, 0, 12, 8);
    write(&mut state, 1, 0, 2);
    write(&mut state, 1, 0x3c, 7);
    write(&mut state, 2, 0, 3);
    write(&mut state, 2, 12, 8);
    write(&mut state, 2, 0x3c, 1);
    let action = |name: &[u8]| Action { name: name.to_vec(), track_count: 0, frame_time: None, tracks: vec![] };
    let actions = [action(b"staying_legs"), action(b"running_legs"), action(b"firing_pistol")];
    let slots = parse_pose_slots(&state, actions.len()).unwrap();
    assert_eq!(slots.iter().map(|s| s.action_index).collect::<Vec<_>>(), vec![0, 1, 2]);
    assert_eq!(slots[1].flags & 8, 0);
    assert!(supported_player_preview_layer(&slots[1], &actions[1], false));
    assert!(!supported_player_preview_layer(&slots[2], &actions[2], false));
    assert!(supported_player_preview_layer(&slots[2], &actions[2], true));
    write(&mut state, 1, 0, 0);
    let slots = parse_pose_slots(&state, actions.len()).unwrap();
    assert_eq!(slots.iter().map(|s| s.action_index).collect::<Vec<_>>(), vec![0, 2]);
}

#[cfg(test)]
#[test]
fn firing_gate_requires_both_exact_table_shapes() {
    let shapes = [(b"firing_pistol".as_slice(), 1, 5), (b"firing_machinegun", 5, 26),
        (b"firing_shotgun2", 1, 10), (b"firing_glauncher", 5, 41),
        (b"firing_rifle", 5, 16), (b"firing_rlauncher", 4, 15),
        (b"firing_blaster", 5, 4), (b"firing_sonic", 5, 21)];
    let event = FrameEvent { first: 0, last: 26, movement_callback: 0, event_callback: 1 };
    for (name, transition, repeat) in shapes {
        assert!(is_player_fire_action(name));
        assert!(supported_player_fire_layer(name, 0x40041, 0, transition, u32::MAX, u32::MAX, 1, 4, &[]));
        assert!(supported_player_fire_layer(name, 0x40021, 0, repeat, u32::MAX, u32::MAX, 1, 2, &[event]));
        assert!(!supported_player_fire_layer(name, 0x40021, 0, repeat, u32::MAX, u32::MAX, 1, 2, &[]));
        assert!(!supported_player_fire_layer(name, 0x40021, 0, repeat, u32::MAX, u32::MAX, 0, 2, &[event]));
        assert!(!supported_player_fire_layer(name, 0x40041, 0, transition + 1, u32::MAX, u32::MAX, 1, 4, &[]));
    }
}

#[cfg(test)]
#[test]
fn firing_frame_replacement_preserves_new_generation_even_with_same_action_id() {
    let event = FrameEvent { first: 0, last: 26, movement_callback: 0, event_callback: 1 };
    assert_eq!(matching_events(&[0, 1, 26, 27], &[event]), vec![(0, 0), (1, 0), (26, 0)]);
    let before = [0u8; 0x40];
    let mut after = before;
    after[0x20] = 1;
    let (flags, stop, discard) = event_callback_outcome(&before, &after, 8, false);
    assert!(stop && !discard);
    assert!(!deferred_pose_save_allowed(7, 7, flags, Some(10), Some(11)));
    let (flags, stop, discard) = event_callback_outcome(&before, &before, 8, false);
    assert!(stop && !discard);
    assert!(!deferred_pose_save_allowed(7, 7, flags, Some(10), Some(11)));
    assert!(deferred_pose_save_allowed(7, 7, 8, Some(11), Some(11)));
}

#[cfg(test)]
#[test]
fn running_weapon_gate_accepts_only_shipped_transition_and_repeat_shapes() {
    let names = [b"running_pistol2".as_slice(), b"running_machinegun", b"running_shotgun2",
        b"running_glauncher", b"running_rifle", b"running_rlauncher", b"running_blaster", b"running_sonic"];
    for (i, name) in names.into_iter().enumerate() {
        let (first, last) = if i == 0 { (0, 20) } else { (20, 30) };
        assert!(supported_player_running_weapon_layer(name, 0x41, first, last, u32::MAX, u32::MAX, 0, 2));
        assert!(supported_player_running_weapon_layer(name, 0x21, 0, last, u32::MAX, u32::MAX, 0, 2));
        assert!(!supported_player_running_weapon_layer(name, 0x41, first, last, u32::MAX, u32::MAX, 1, 2));
        assert!(!supported_player_running_weapon_layer(name, 0x41, first, last, u32::MAX, u32::MAX, 0, 3));
        assert!(!supported_player_running_weapon_layer(name, 0x41, first, last + 1, u32::MAX, u32::MAX, 0, 2));
    }
    assert!(!supported_player_running_weapon_layer(b"firing_pistol", 0x21, 0, 20, u32::MAX, u32::MAX, 0, 2));
}

/// Approximate player layering: prefer an active running-legs transition over
/// the base slot. No arbitrary multi-slot or additive blending is attempted.
pub fn player_preview_slot<'a>(slots: &'a [PoseSlot], actions: &[Action]) -> Result<&'a PoseSlot, &'static str> {
    if slots.is_empty() { return Err("no action slots"); }
    if slots.len() == 1 { return Ok(&slots[0]); }
    if slots.len() == 2 {
        let running = slots.iter().position(|slot| {
            slot.flags & 0x2f0 == 0x240
                && actions.get(slot.action_index).is_some_and(|a| a.name.eq_ignore_ascii_case(b"running_legs"))
        });
        if let Some(index) = running {
            return Ok(if slots[index].flags & 8 != 0 { &slots[index] } else { &slots[1 - index] });
        }
    }
    Err("multiple action slots")
}

/// Reject an active matching published action ID when incoming bit 0 is set.
pub fn rejects_active_duplicate(flags: u32, action_id: u32, slots: [(u32, u32); 4]) -> bool {
    action_id != 0 && flags & 1 != 0
        && slots.iter().any(|&(id, slot_flags)| id == action_id && slot_flags & 8 != 0)
}

/// Slot fields written by the DLL's clear-all and selective-mask paths.
/// None means the selective path leaves this slot untouched.
pub fn cleared_action_slot(mask: i32, index: usize, id: u32, flags: u32) -> Option<(u32, u32)> {
    if index >= 4 { return None; }
    if mask == -1 { Some((0, flags & !8)) }
    else if (mask as u32 & (1 << index)) != 0 && id != 0 { Some((0, 0)) }
    else { None }
}

/// Before advancing, the DLL removes inactive nonzero-blend slots.
pub fn remove_inactive_blended_slot(id: u32, flags: u32, blend_mode: u32) -> bool {
    id != 0 && flags & 8 == 0 && blend_mode != 0
}

#[cfg(test)]
#[test]
fn inactive_blended_slots_are_removed_but_base_slots_remain() {
    assert!(remove_inactive_blended_slot(1, 0x1000_0000, 1));
    assert!(remove_inactive_blended_slot(1, 0, 7));
    assert!(!remove_inactive_blended_slot(1, 8, 7));
    assert!(!remove_inactive_blended_slot(1, 0, 0));
    assert!(!remove_inactive_blended_slot(0, 0, 1));
}

#[cfg(test)]
#[test]
fn clear_action_mask_distinguishes_all_and_selected_slots() {
    assert_eq!(cleared_action_slot(-1, 0, 0, 0x8000_0108), Some((0, 0x8000_0100)));
    assert_eq!(cleared_action_slot(-1, 3, 5, 0xff), Some((0, 0xf7)));
    assert_eq!(cleared_action_slot(0b1010, 1, 5, 0xff), Some((0, 0)));
    assert_eq!(cleared_action_slot(0b1010, 3, 0, 0xff), None);
    assert_eq!(cleared_action_slot(0b1010, 0, 5, 0xff), None);
    assert_eq!(cleared_action_slot(0, 0, 5, 0xff), None);
    assert_eq!(cleared_action_slot(-1, 4, 5, 0xff), None);
}

#[cfg(test)]
#[test]
fn duplicate_rejection_uses_published_id_and_active_bit() {
    let slots = [(3, 0), (4, 8), (3, 8), (0, 8)];
    assert!(rejects_active_duplicate(1, 3, slots));
    assert!(rejects_active_duplicate(3, 4, slots));
    assert!(!rejects_active_duplicate(2, 3, slots));
    assert!(!rejects_active_duplicate(1, 5, slots));
    assert!(!rejects_active_duplicate(1, 0, slots));
    assert!(!rejects_active_duplicate(1, 3, [(3, 0); 4]));
}

#[cfg(test)]
#[test]
fn player_loop_gate_rejects_unmodeled_action_semantics() {
    let supported = |flags, first, last, lf, ll, events, completion, slot|
        supported_player_loop(flags, first, last, lf, ll, events, completion, slot);
    assert!(supported(0x1001, 0, 41, 0, 41, 0, 0, 1));
    assert!(!supported(0x41, 0, 41, 0, 41, 0, 0, 1));
    assert!(!supported(0x1001, 0, 41, 0, 41, 1, 0, 1));
    assert!(!supported(0x1001, 0, 41, 0, 41, 0, 1, 1));
    assert!(!supported(0x1001, 0, 41, 0, 40, 0, 0, 1));
    assert!(!supported(0x1001, 0, 41, 0, 41, 0, 0, 2));
    assert!(supported_player_transition(0x41, 0, 10, u32::MAX, u32::MAX, 0, 1));
    assert!(!supported_player_transition(0x41, 0, 10, u32::MAX, u32::MAX, 1, 1));
    assert!(!supported_player_transition(0x21, 0, 10, u32::MAX, u32::MAX, 0, 2));
    assert!(supported_player_transition(0x241, 0, 10, u32::MAX, u32::MAX, 0, 3));
    assert!(!supported_player_transition(0x241, 0, 10, u32::MAX, u32::MAX, 0, 2));
    assert!(supported_player_standing_layer(b"staying_pistol", 0x21, 0, 5, u32::MAX, u32::MAX, 0, 2));
    assert!(!supported_player_standing_layer(b"firing_pistol", 0x21, 0, 5, u32::MAX, u32::MAX, 0, 2));
    assert!(!supported_player_standing_layer(b"staying_pistol", 0x21, 0, 5, u32::MAX, u32::MAX, 1, 2));
}

#[cfg(test)]
#[test]
fn player_preview_prefers_only_supported_running_transition() {
    let action = |name: &[u8]| Action { name: name.to_vec(), track_count: 0, frame_time: None, tracks: vec![] };
    let actions = vec![action(b"staying_legs"), action(b"running_legs"), action(b"firing_pistol")];
    let slot = |action_index, flags| PoseSlot { action_index, flags, frame: 2, next_frame: 3, blend_mode: 0, fraction: 0.5, first: 0, last: 10, mode6_progress: None };
    let mut slots = vec![slot(0, 8), slot(1, 0x249)];
    assert_eq!(player_preview_slot(&slots, &actions).unwrap().action_index, 1);
    slots[1].flags &= !8;
    assert_eq!(player_preview_slot(&slots, &actions).unwrap().action_index, 0);
    slots[1] = slot(2, 0x249);
    assert!(player_preview_slot(&slots, &actions).is_err());
}

/// Invalid or unavailable timing deliberately falls back to the current frame.
pub fn pose_fraction_f64(current: f32, next: f32, now: f32) -> f64 {
    if !current.is_finite() || !next.is_finite() || !now.is_finite() || next <= current {
        return 0.0;
    }
    let fraction = (f64::from(now) - f64::from(current)) / (f64::from(next) - f64::from(current));
    if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 }
}

pub fn pose_fraction(current: f32, next: f32, now: f32) -> f32 {
    pose_fraction_f64(current, next, now) as f32
}

pub fn parse_pose_slots(state: &[u8], action_count: usize) -> Result<Vec<PoseSlot>, &'static str> {
    parse_pose_slots_at(state, action_count, None)
}

/// When supplied, render_time is the current scene time, rather than the
/// timestamp last saved into the slot by the action updater.
pub fn parse_pose_slots_at(state: &[u8], action_count: usize, render_time: Option<f32>) -> Result<Vec<PoseSlot>, &'static str> {
    if state.len() < 0x114 { return Err("short animation state"); }
    let mut slots = Vec::new();
    for i in 0..4 {
        let base = 0x14 + i * 0x40;
        let word = |off: usize| u32::from_le_bytes(state[base + off..base + off + 4].try_into().unwrap());
        let action = word(0);
        if action == 0 { continue; }
        let index = (action - 1) as usize;
        let frame = word(4);
        let next = word(8);
        if index >= action_count || frame > u16::MAX as u32 || next > u16::MAX as u32 {
            return Err("invalid animation slot");
        }
        let scene_time = render_time.filter(|v| v.is_finite()).unwrap_or_else(|| f32::from_bits(word(0x30)));
        let progress = f32::from_bits(word(0x20)) * 30.30303 * (scene_time - f32::from_bits(word(0x24)));
        slots.push(PoseSlot { action_index: index, frame: frame as u16, first: word(0x10) as i32, last: word(0x14) as i32,
            next_frame: next as u16, flags: word(12), blend_mode: word(0x3c),
            mode6_progress: progress.is_finite().then_some(progress),
            fraction: pose_fraction_f64(f32::from_bits(word(0x28)), f32::from_bits(word(0x2c)),
                render_time.filter(|v| v.is_finite()).unwrap_or_else(|| f32::from_bits(word(0x30)))) });
    }
    Ok(slots)
}

impl KeyFrame {
    /// Convert like RendOGL's key loader at 0x200200c0. This does not
    /// interpolate keys or combine them with a bone's bind transform.
    pub fn renderer_components(&self, scale: f32) -> Option<([f32; 3], [f32; 3])> {
        if !scale.is_finite() { return None; }
        let [x, y, z] = self.rotation;
        let [tx, ty, tz] = self.translation;
        let result = ([-x, y, -z], [-tz * scale, -tx * scale, ty * scale]);
        if result.0.iter().chain(result.1.iter()).all(|v| v.is_finite()) { Some(result) } else { None }
    }
}

/// Sample the default (non-additive) track pose. Sparse slots are filled from
/// the preceding key, including zero-filled slots before the first key.
/// This does not implement action blending, reverse slot selection or flags.
pub fn sample_track(track: &BoneTrack, frame: u16, next_frame: u16, fraction: f32, scale: f32)
    -> Option<([f32; 3], [f32; 3])>
{
    let (rotation, translation) = sample_track_f64(track, frame, next_frame, f64::from(fraction), scale)?;
    Some((rotation.map(|v| v as f32), translation.map(|v| v as f32)))
}

/// Evaluate keyframe interpolation keeping x87-precision (`f64`) intermediates
/// before storing into `pBone->animated_rotation` / `animated_translation`,
/// matching `RendOGL.dll` `BlendSmdBoneKeyFrames` (`0x2001ddf0`).
pub(crate) fn sample_track_f64(track: &BoneTrack, frame: u16, next_frame: u16, fraction: f64, scale: f32)
    -> Option<([f64; 3], [f64; 3])>
{
    if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) || !scale.is_finite() || track.keys.is_empty() {
        return None;
    }
    // Frame indices are u16. A fixed bitset avoids a heap allocation for each
    // bone on every draw while still rejecting duplicate frames anywhere in
    // the track, even after both requested frames.
    let mut seen = [0u64; 1024];
    let mut current: Option<&KeyFrame> = None;
    let mut next: Option<&KeyFrame> = None;
    for key in &track.keys {
        let word = key.frame as usize / 64;
        let bit = 1u64 << (key.frame % 64);
        if seen[word] & bit != 0 { return None; }
        seen[word] |= bit;
        if key.frame <= frame && current.is_none_or(|old| key.frame > old.frame) {
            current = Some(key);
        }
        if key.frame <= next_frame && next.is_none_or(|old| key.frame > old.frame) {
            next = Some(key);
        }
    }
    let slot = |key: Option<&KeyFrame>| {
        key.map_or(Some(([0.0; 3], [0.0; 3])), |key| key.renderer_components(scale))
    };
    let (a_rot, a_pos) = slot(current)?;
    let (b_rot, b_pos) = slot(next)?;
    let frac = fraction;
    let mut rotation = [0.0f64; 3];
    let mut translation = [0.0f64; 3];
    for i in 0..3 {
        let a = f64::from(a_rot[i]);
        let mut b = f64::from(b_rot[i]);
        if b - a > 120.0 { b -= 360.0; }
        if b - a < -120.0 { b += 360.0; }
        rotation[i] = a + (b - a) * frac;
        let ap = f64::from(a_pos[i]);
        let bp = f64::from(b_pos[i]);
        translation[i] = ap + (bp - ap) * frac;
    }
    if rotation.iter().chain(translation.iter()).all(|v| v.is_finite()) {
        Some((rotation, translation))
    } else { None }
}

#[cfg(test)]
#[test]
fn sparse_track_samples_adjacent_filled_slots_and_wraps_angles() {
    let key = |frame, x: f32| KeyFrame { frame, flags: 0, rotation: [-x, 0., 0.], translation: [0., 0., -x] };
    let mut track = BoneTrack { bone_name: b"bone".to_vec(), keys: vec![key(2, 10.), key(5, 350.)] };
    assert_eq!(sample_track(&track, 0, 1, 0.5, 1.).unwrap().0[0], 0.);
    assert_eq!(sample_track(&track, 2, 3, 0.5, 1.).unwrap().0[0], 10.);
    let (rot, pos) = sample_track(&track, 4, 5, 0.5, 1.).unwrap();
    assert_eq!(rot[0], 0.);
    assert_eq!(pos[0], 180.);
    track.keys.push(key(5, 1.));
    assert!(sample_track(&track, 4, 5, 0.5, 1.).is_none());
}

#[cfg(test)]
#[test]
fn sparse_sampling_accepts_unordered_keys_and_rejects_late_duplicates() {
    let key = |frame, x: f32| KeyFrame { frame, flags: 0, rotation: [0.; 3], translation: [0., 0., -x] };
    let mut track = BoneTrack { bone_name: b"bone".to_vec(),
        keys: vec![key(u16::MAX, 30.), key(8, 8.), key(1, 1.), key(4, 4.)] };
    assert_eq!(sample_track(&track, 5, 2, 0.5, 1.).unwrap().1[0], 2.5);
    assert_eq!(sample_track(&track, u16::MAX, u16::MAX, 0., 1.).unwrap().1[0], 30.);
    track.keys.push(key(u16::MAX, 31.));
    assert!(sample_track(&track, 1, 2, 0., 1.).is_none());
}

#[cfg(test)]
#[test]
fn pose_slots_are_bounded_and_keep_action_identity() {
    let mut state = [0u8; 0x114];
    let put = |b: &mut [u8], off: usize, n: u32| b[off..off+4].copy_from_slice(&n.to_le_bytes());
    put(&mut state, 0x14, 2);
    put(&mut state, 0x18, 50);
    put(&mut state, 0x1c, 49);
    assert_eq!(parse_pose_slots(&state, 2).unwrap(), vec![PoseSlot {
        action_index: 1, frame: 50, next_frame: 49, flags: 0, blend_mode: 0, fraction: 0., first: 0, last: 0, mode6_progress: Some(0.)
    }]);
    assert!(parse_pose_slots(&state, 1).is_err());
    assert!(parse_pose_slots(&state[..0x113], 2).is_err());
    put(&mut state, 0x14 + 0x28, 1f32.to_bits());
    put(&mut state, 0x14 + 0x2c, 2f32.to_bits());
    put(&mut state, 0x14 + 0x30, 1.25f32.to_bits());
    assert_eq!(parse_pose_slots(&state, 2).unwrap()[0].fraction, 0.25);
    assert_eq!(parse_pose_slots_at(&state, 2, Some(1.75)).unwrap()[0].fraction, 0.75);
    assert_eq!(parse_pose_slots_at(&state, 2, Some(f32::NAN)).unwrap()[0].fraction, 0.25);
    put(&mut state, 0x14 + 0x20, 0.033f32.to_bits());
    put(&mut state, 0x14 + 0x24, 1f32.to_bits());
    let progress = parse_pose_slots_at(&state, 2, Some(1.5)).unwrap()[0].mode6_progress.unwrap();
    assert!((progress - 0.5).abs() < 0.0001);
    put(&mut state, 0x14 + 0x20, f32::NAN.to_bits());
    assert_eq!(parse_pose_slots_at(&state, 2, Some(1.5)).unwrap()[0].mode6_progress, None);
}

#[cfg(test)]
#[test]
fn pose_timing_handles_forward_reverse_completion_and_invalid_input() {
    let mut clock = ForwardClock::new(8, 6, 10.0, 0.5).unwrap();
    assert_eq!(clock.pose_state(10.25), Some((8, 7, 10., 10.5, 10.25)));
    assert_eq!(pose_fraction(10., 10.5, 10.25), 0.5);
    clock.advance(10.75, 4).unwrap();
    assert_eq!(clock.pose_state(10.75), Some((7, 6, 10.5, 11., 10.75)));
    clock.advance(11., 4).unwrap();
    assert_eq!(clock.pose_state(11.).unwrap().0..=clock.pose_state(11.).unwrap().1, 6..=6);
    assert_eq!(pose_fraction(1., 1., 2.), 0.);
    assert_eq!(pose_fraction(1., 2., f32::NAN), 0.);
    assert_eq!(pose_fraction(1., 2., 4.), 1.);
}

#[cfg(test)]
#[test]
fn binds_tracks_to_unique_case_insensitive_bone_prefixes() {
    let track = BoneTrack { bone_name: b"hand".to_vec(), keys: vec![] };
    let mut action = Action { name: b"weapon".to_vec(), track_count: 1, frame_time: None, tracks: vec![track] };
    let bones = vec![b"root".to_vec(), b"Hand+part".to_vec()];
    assert_eq!(bind_tracks(&action, &bones), Ok(vec![1]));
    assert!(bind_tracks(&action, &[b"hand+a".to_vec(), b"hand-b".to_vec()]).is_err());
    action.tracks.push(action.tracks[0].clone());
    assert!(bind_tracks(&action, &bones).is_err());
}
