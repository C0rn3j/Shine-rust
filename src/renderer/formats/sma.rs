//! Bounded SMA action metadata. This does not execute animation or callbacks.
use super::resource::ResourceArchive;

/// Slot +0x18 publishes elapsed time before an event callback; +0x14 does not.
/// The callback itself is dispatched in either mode.
pub fn event_callback_elapsed(write_timing: bool, now: f32, start: f32) -> Option<f32> {
    write_timing.then_some(now - start)
}

#[cfg(test)]
#[test]
fn event_timing_depends_on_update_slot() {
    assert_eq!(event_callback_elapsed(true, 12.5, 10.0), Some(2.5));
    assert_eq!(event_callback_elapsed(false, 12.5, 10.0), None);
}

/// Aggregate the four published action IDs and flag words as in the
/// flag/count portion of SaveSmdActionSlotState (RendOGL RVA 0x1fd00).
/// This does not save tracks or modify the input slot flags.
pub fn aggregate_action_slots(slots: [(u32, u32); 4]) -> (u32, u32) {
    let mut flags = 0;
    let mut active = 0;
    for (id, mut slot_flags) in slots {
        if slot_flags & 0x0fff_ff00 == 0 { slot_flags |= 0x0800_0000; }
        if id == 0 {
            flags |= slot_flags & 0x0fff_ff00;
        } else {
            flags |= slot_flags;
            if slot_flags & 8 != 0 { active += 1; }
        }
    }
    (flags, active)
}

/// SaveSmdActionSlotState clears this bit only on occupied slots, after
/// including the original flags in the aggregate state word.
pub fn saved_action_slot_flags(id: u32, flags: u32) -> u32 {
    if id != 0 { flags & !0x8000_0000 } else { flags }
}

/// UpdateSmdAnimationActionSlots compares all 64 published bytes after a
/// completion callback and marks the current slot if any of them changed.
pub fn completion_callback_slot_flags(before: &[u8; 0x40], after: &[u8; 0x40], flags: u32) -> u32 {
    if before != after { flags | 0x8000_0000 } else { flags }
}

/// Return (current flags, stop dispatch, discard old clock). A callback can
/// replace a slot through the bridge or edit published bytes directly. A
/// changed slot is marked as in the DLL; direct edits cannot currently be
/// reconciled with the bridge's private clock, so that clock is discarded.
pub fn event_callback_outcome(before: &[u8; 0x40], after: &[u8; 0x40],
    current_flags: u32, same_generation: bool) -> (u32, bool, bool)
{
    let changed = before != after;
    (completion_callback_slot_flags(before, after, current_flags),
        changed || !same_generation, changed && same_generation)
}

#[cfg(test)]
#[test]
fn event_callback_mutation_stops_stale_dispatch_without_dropping_replacements() {
    let before = [0u8; 0x40];
    assert_eq!(event_callback_outcome(&before, &before, 8, true), (8, false, false));
    assert_eq!(event_callback_outcome(&before, &before, 8, false), (8, true, false));
    for offset in 0..0x40 {
        let mut after = before;
        after[offset] = 1;
        assert_eq!(event_callback_outcome(&before, &after, 8, true), (0x8000_0008, true, true));
        assert_eq!(event_callback_outcome(&before, &after, 8, false), (0x8000_0008, true, false));
    }
}

/// The DLL dispatches completions after stepping all slots, only while the
/// slot remains occupied and has no active, already-completed or mutation bit.
pub fn completion_callback_eligible(id: u32, flags: u32) -> bool {
    id != 0 && flags & 0x9000_0008 == 0
}

/// Published frame-event table and completion callback words in a 0x40-byte slot.
pub fn write_action_callbacks(slot: &mut [u8], events: u32, completion: u32) -> Result<(), &'static str> {
    if slot.len() < 0x40 { return Err("short animation slot"); }
    slot[0x34..0x38].copy_from_slice(&events.to_le_bytes());
    slot[0x38..0x3c].copy_from_slice(&completion.to_le_bytes());
    Ok(())
}

pub fn published_action_completion(slot: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(slot.get(0x38..0x3c)?.try_into().ok()?))
}

/// Bridge safety policy: a completed action may only call the callback it
/// registered at start. Engine writes can reuse or corrupt published slots.
pub fn guarded_action_completion(registered: u32, published: u32) -> Option<u32> {
    (registered != 0 && registered == published).then_some(registered)
}

#[cfg(test)]
#[test]
fn completion_guard_rejects_reused_slot_callback_words() {
    assert_eq!(guarded_action_completion(0x10010fd0, 0x10010fd0), Some(0x10010fd0));
    assert_eq!(guarded_action_completion(0x10010fd0, 0x40400000), None);
    assert_eq!(guarded_action_completion(0x10010fd0, 0), None);
    assert_eq!(guarded_action_completion(0, 0x10010fd0), None);
}

#[cfg(test)]
#[test]
fn completion_pointer_is_read_from_current_published_slot() {
    let mut slots = [[0u8; 0x40]; 2];
    write_action_callbacks(&mut slots[0], 0x1234, 0x1111).unwrap();
    write_action_callbacks(&mut slots[1], 0x5678, 0x2222).unwrap();
    assert_eq!(&slots[1][0x34..0x38], &0x5678u32.to_le_bytes());
    // Simulate the first completion changing the second slot before dispatch.
    slots[1][0x38..0x3c].copy_from_slice(&0x3333u32.to_le_bytes());
    assert_eq!(published_action_completion(&slots[1]), Some(0x3333));
    slots[1][0x38..0x3c].fill(0);
    assert_eq!(published_action_completion(&slots[1]), Some(0));
    assert_eq!(published_action_completion(&slots[1][..0x3b]), None);
    assert!(write_action_callbacks(&mut slots[1][..0x3f], 0, 0).is_err());
}

/// The first update's initial event is skipped when the published dispatch
/// bit is already set. Set it only after dispatch returns without mutation.
pub fn initial_event_needed(flags: u32) -> bool { flags & 0x4000_0000 == 0 }

pub fn initial_event_dispatched_flags(flags: u32) -> u32 { flags | 0x4000_0000 }

/// Single-frame modes 6/7 remain active until their transition
/// factor reaches one. Invalid timing is held conservatively.
pub fn single_frame_transition_hold(first: u32, last: u32, mode: u32,
    duration: f32, start: f32, now: f32) -> bool
{
    if first != last || !matches!(mode, 6 | 7) { return false; }
    let factor = duration * 30.30303 * (now - start);
    !factor.is_finite() || factor < 1.0
}

/// Single-frame modes 6/7 finish the transition instead of entering the
/// secondary range, even when the action has a loop flag.
pub fn effective_single_frame_loop(first: u32, last: u32, mode: u32, range: Option<(u32, u32)>)
    -> Option<(u32, u32)>
{
    if first == last && matches!(mode, 6 | 7) { None } else { range }
}

#[cfg(test)]
#[test]
fn single_frame_transition_finishes_even_with_loop_range() {
    for mode in [6, 7] {
        assert_eq!(effective_single_frame_loop(4, 4, mode, Some((1, 5))), None);
        assert_eq!(effective_single_frame_loop(4, 5, mode, Some((1, 5))), Some((1, 5)));
        let mut clock = ForwardClock::new(4, 4, 1., 0.033).unwrap();
        for (now, complete) in [(1., false), (1.5, false), (2.1, true)] {
            let hold = single_frame_transition_hold(4, 4, mode, 0.033, 1., now);
            assert_eq!(clock.advance_one_holding_single(now, hold).unwrap().completed, complete);
            assert_eq!(effective_single_frame_loop(4, 4, mode, Some((1, 5))), None);
        }
    }
    assert_eq!(effective_single_frame_loop(4, 4, 1, Some((1, 5))), Some((1, 5)));
    assert_eq!(effective_single_frame_loop(4, 4, 6, None), None);
}

#[cfg(test)]
#[test]
fn single_frame_transition_waits_for_factor_and_completes_once() {
    for mode in [6, 7] {
        let mut clock = ForwardClock::new(4, 4, 1.0, 0.033).unwrap();
        let hold = |now| single_frame_transition_hold(4, 4, mode, 0.033, 1.0, now);
        assert_eq!(clock.advance_one_holding_single(1.0, hold(1.0)).unwrap(), Advance { frames: vec![4], completed: false });
        assert_eq!(clock.advance_one_holding_single(1.5, hold(1.5)).unwrap(), Advance { frames: vec![], completed: false });
        assert_eq!(clock.advance_one_holding_single(2.1, hold(2.1)).unwrap(), Advance { frames: vec![], completed: true });
        assert_eq!(clock.advance_one_holding_single(3.0, hold(3.0)).unwrap(), Advance { frames: vec![], completed: false });
        assert!(single_frame_transition_hold(4, 4, mode, 0.0, 1.0, 100.0));
        assert!(single_frame_transition_hold(4, 4, mode, f32::NAN, 1.0, 2.0));
    }
    assert!(!single_frame_transition_hold(4, 5, 6, 0.033, 1.0, 1.0));
    assert!(!single_frame_transition_hold(4, 4, 1, 0.033, 1.0, 1.0));
}

/// OpenSmdAnimationAction clears the selected slot's blend mode when no
/// blend flags are requested. Other modes require separate slot handling.
pub fn reset_unblended_action_mode(flags: u32, previous_mode: u32) -> u32 {
    if flags & 0xf0 == 0 { 0 } else { previous_mode }
}

/// OpenSmdAnimationAction's explicit-slot blend mapping. Mode 6 also requires
/// clearing earlier durations, handled separately by the caller.
pub fn explicit_weapon_action_mode(flags: u32, explicit_slot: u32, previous_mode: u32) -> u32 {
    if flags & 0xf0 == 0 { return reset_unblended_action_mode(flags, previous_mode); }
    if !(1..=4).contains(&explicit_slot) { return previous_mode; }
    match flags & 0xf0 {
        0x10 => 5,
        0x20 => 1,
        0x40 => 7,
        0x80 => 6,
        _ => previous_mode,
    }
}

/// Bounded automatic selection for blend requests. `Ok(None)` leaves
/// other requests to the existing bridge behavior; full supported slots fail.
pub fn automatic_weapon_blend_slot(flags: u32, slot_flags: [u32; 4])
    -> Result<Option<(usize, u32)>, &'static str>
{
    let mode = match flags & 0xf0 {
        0x10 => 5,
        0x20 => 1,
        0x40 => 7,
        0x80 => 6,
        _ => return Ok(None),
    };
    if flags & 2 != 0 { return Ok(None); }
    let index = slot_flags.iter().position(|f| f & 8 == 0).ok_or("no inactive action slot")?;
    Ok(Some((index, if index == 0 { 0 } else { mode })))
}

/// Bridge safety restriction, not a DLL rule: permit in-update mode-6 starts
/// only when they cannot change any earlier slot's duration.
pub fn mode6_weapon_start_allowed(flags: u32, explicit_slot: u32, index: usize, updating: bool) -> bool {
    if index >= 4 { return false; }
    if flags & 0xf0 != 0x80 { return true; }
    if explicit_slot == 0 && flags & 2 != 0 { return false; }
    !updating || index == 0
}

#[cfg(test)]
#[test]
fn mode6_callback_start_only_permits_first_slot_without_duplicate_reuse() {
    for index in 0..4 {
        assert_eq!(mode6_weapon_start_allowed(0x80, index as u32 + 1, index, true), index == 0);
        assert!(mode6_weapon_start_allowed(0x80, index as u32 + 1, index, false));
        assert_eq!(mode6_weapon_start_allowed(0x80, 0, index, true), index == 0);
        assert!(!mode6_weapon_start_allowed(0x82, 0, index, false));
    }
    assert!(mode6_weapon_start_allowed(0x82, 1, 0, true));
    assert!(mode6_weapon_start_allowed(0x20, 2, 1, true));
    assert!(!mode6_weapon_start_allowed(0x80, 0, 4, false));
    let before = [0; 0x40];
    let mut after = before;
    after[0] = 2;
    let (flags, stop, discard) = event_callback_outcome(&before, &after, 8, false);
    assert!(stop && !discard);
    assert!(!deferred_pose_save_allowed(1, 2, flags, Some(1), Some(2)));
}

/// Mode 6 clears duration on every preceding published slot, occupied or not.
/// The slice starts at the first 0x40-byte slot, not the state header.
pub fn clear_mode6_earlier_durations(slots: &mut [u8], index: usize) -> Result<(), &'static str> {
    if index >= 4 || slots.len() < 4 * 0x40 { return Err("invalid action slots"); }
    for earlier in 0..index {
        slots[earlier * 0x40 + 0x20..earlier * 0x40 + 0x24].fill(0);
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn mode6_clears_only_prior_slot_durations() {
    for index in 0..4 {
        let mut slots = [0xa5; 4 * 0x40];
        clear_mode6_earlier_durations(&mut slots, index).unwrap();
        for (offset, value) in slots.iter().enumerate() {
            let cleared = offset / 0x40 < index && (0x20..0x24).contains(&(offset % 0x40));
            assert_eq!(*value, if cleared { 0 } else { 0xa5 });
        }
    }
    let mut slots = [0xa5; 4 * 0x40];
    assert!(clear_mode6_earlier_durations(&mut slots, 4).is_err());
    assert!(clear_mode6_earlier_durations(&mut slots[..100], 1).is_err());
    assert!(slots.iter().all(|v| *v == 0xa5));
}

#[cfg(test)]
#[test]
fn mode6_duration_clear_holds_existing_clock_until_restored() {
    let mut slots = [0u8; 4 * 0x40];
    slots[0x20..0x24].copy_from_slice(&1f32.to_le_bytes());
    let mut clock = ForwardClock::new(0, 3, 0., 1.).unwrap();
    assert_eq!(clock.advance_one(0.).unwrap().frames, vec![0]);
    clear_mode6_earlier_durations(&mut slots, 1).unwrap();
    let duration = f32::from_le_bytes(slots[0x20..0x24].try_into().unwrap());
    clock.set_frame_time(duration).unwrap();
    assert_eq!(clock.advance_one(3.).unwrap(), Advance { frames: vec![], completed: false });
    clock.set_frame_time(1.).unwrap();
    assert_eq!(clock.advance_one(3.).unwrap().frames, vec![1]);
}

#[cfg(test)]
#[test]
fn automatic_weapon_blend_uses_first_inactive_slot_and_base_mode() {
    for (flags, mode) in [(0x10, 5), (0x20, 1), (0x40, 7), (0x80, 6)] {
        for index in 0..4 {
            let mut slots = [8; 4];
            slots[index] = 0x1000_0000;
            assert_eq!(automatic_weapon_blend_slot(flags, slots), Ok(Some((index, if index == 0 { 0 } else { mode }))));
        }
        assert_eq!(automatic_weapon_blend_slot(flags, [0; 4]), Ok(Some((0, 0))));
        assert_eq!(automatic_weapon_blend_slot(flags, [8; 4]), Err("no inactive action slot"));
        assert_eq!(automatic_weapon_blend_slot(flags | 2, [0; 4]), Ok(None));
    }
    assert_eq!(automatic_weapon_blend_slot(0, [0; 4]), Ok(None));
}

#[cfg(test)]
#[test]
fn explicit_weapon_slot_blend_modes_match_supported_dll_cases() {
    for slot in 1..=4 {
        for (flags, mode) in [(0, 0), (0x10, 5), (0x20, 1), (0x40, 7), (0x80, 6)] {
            assert_eq!(explicit_weapon_action_mode(flags | 0x40001, slot, 99), mode);
        }
        assert_eq!(explicit_weapon_action_mode(0x30, slot, 99), 99);
    }
    assert_eq!(explicit_weapon_action_mode(0x20, 0, 99), 99);
    assert_eq!(explicit_weapon_action_mode(0x20, 5, 99), 99);
}

#[cfg(test)]
#[test]
fn unblended_action_clears_a_reused_slot_blend_mode() {
    for previous in [0, 1, 5, 6, 7] {
        assert_eq!(reset_unblended_action_mode(0x40005, previous), 0);
        assert_eq!(reset_unblended_action_mode(0x40025, previous), previous);
    }
}

/// Conservative bridge-only guard: a nested update of the same state is
/// rejected while updates of other states remain possible.
#[derive(Clone, Default)]
pub struct ActionUpdateGate(std::rc::Rc<std::cell::RefCell<std::collections::HashSet<u32>>>);

pub struct ActionUpdatePermit {
    gate: ActionUpdateGate,
    state: u32,
}

impl ActionUpdateGate {
    pub fn contains(&self, state: u32) -> bool {
        self.0.borrow().contains(&state)
    }

    pub fn enter(&self, state: u32) -> Option<ActionUpdatePermit> {
        if !self.0.borrow_mut().insert(state) { return None; }
        Some(ActionUpdatePermit { gate: self.clone(), state })
    }
}

impl Drop for ActionUpdatePermit {
    fn drop(&mut self) {
        self.gate.0.borrow_mut().remove(&self.state);
    }
}

#[cfg(test)]
#[test]
fn action_update_gate_rejects_same_state_and_releases_permit() {
    let gate = ActionUpdateGate::default();
    let outer = gate.enter(1).unwrap();
    assert!(gate.contains(1));
    assert!(!gate.contains(2));
    assert!(gate.enter(1).is_none());
    let other = gate.enter(2).unwrap();
    assert!(gate.enter(2).is_none());
    drop(other);
    assert!(gate.enter(2).is_some());
    drop(outer);
    assert!(!gate.contains(1));
    assert!(gate.enter(1).is_some());
}

/// A deferred bridge pose must not overwrite a callback-mutated or replaced
/// slot. `expected_generation == None` represents an already-finished clock.
pub fn deferred_pose_save_allowed(
    original_id: u32, current_id: u32, flags: u32,
    expected_generation: Option<u64>, current_generation: Option<u64>,
) -> bool {
    original_id != 0 && current_id == original_id && flags & 0x8000_0000 == 0
        && expected_generation == current_generation
}

/// Bridge safety policy: another slot's callback can edit a queued slot
/// without changing its ID or clock generation. Ignore the completion bit,
/// which the updater itself sets after queuing the pose.
pub fn deferred_pose_slot_unchanged(queued: &[u8; 0x40], current: &[u8; 0x40]) -> bool {
    let flags = |slot: &[u8; 0x40]| u32::from_le_bytes(slot[12..16].try_into().unwrap());
    queued[..12] == current[..12] && queued[16..] == current[16..]
        && (flags(queued) ^ flags(current)) & !0x1000_0000 == 0
}

#[cfg(test)]
#[test]
fn deferred_pose_detects_cross_slot_callback_edits() {
    let queued = [0u8; 0x40];
    let mut current = queued;
    current[15] = 0x10;
    assert!(deferred_pose_slot_unchanged(&queued, &current));
    for offset in [0, 4, 8, 12, 16, 0x20, 0x28, 0x30, 0x38, 0x3c, 0x3f] {
        let mut changed = queued;
        changed[offset] = 1;
        assert!(!deferred_pose_slot_unchanged(&queued, &changed), "offset {offset:#x}");
    }
}

#[cfg(test)]
#[test]
fn deferred_pose_save_rejects_replaced_mutated_and_empty_slots() {
    assert!(deferred_pose_save_allowed(4, 4, 8, Some(12), Some(12)));
    assert!(deferred_pose_save_allowed(4, 4, 0, None, None));
    assert!(!deferred_pose_save_allowed(4, 4, 0x8000_0008, Some(12), Some(12)));
    assert!(!deferred_pose_save_allowed(4, 4, 8, Some(12), Some(13)));
    assert!(!deferred_pose_save_allowed(4, 4, 0, None, Some(13)));
    assert!(!deferred_pose_save_allowed(4, 0, 0, Some(12), Some(12)));
    assert!(!deferred_pose_save_allowed(0, 0, 0, None, None));
}

#[cfg(test)]
#[test]
fn initial_event_marker_is_set_after_successful_dispatch() {
    let flags = 0x40049;
    assert!(initial_event_needed(flags));
    let marked = initial_event_dispatched_flags(flags);
    assert_eq!(marked, 0x4004_0049);
    assert!(!initial_event_needed(marked));
    assert_eq!(initial_event_dispatched_flags(marked), marked);
}

/// For a multi-frame, non-looping range, the DLL clears the active bit before
/// dispatching the terminal frame event. Single-frame and looping paths have
/// different ordering and are deliberately left unchanged here.
pub fn terminal_event_flags(flags: u32, first: u32, last: u32, completed: bool, looping: bool) -> u32 {
    if completed && !looping && first != last { flags & !8 } else { flags }
}

/// Bounded terminal save for a non-looping multi-frame action. The original
/// retains the root track's penultimate/current and terminal/next keys and
/// their interval; it does not advance the root track into the final key.
pub fn terminal_pose_state(
    before: (u32, u32, f32, f32, f32),
    after: (u32, u32, f32, f32, f32),
    completed: bool,
    looping: bool,
) -> (u32, u32, f32, f32, f32) {
    if completed && !looping && before.0 != before.1 && before.1 == after.0 {
        before
    } else {
        after
    }
}

#[cfg(test)]
#[test]
fn terminal_pose_retains_penultimate_interval_for_both_directions() {
    for (first, last) in [(0, 3), (3, 0)] {
        let mut clock = ForwardClock::new(first, last, 10.0, 1.0).unwrap();
        loop {
            let before = clock.pose_state(13.5).unwrap();
            let step = clock.advance_one(13.5).unwrap();
            let after = clock.pose_state(13.5).unwrap();
            let published = terminal_pose_state(before, after, step.completed, false);
            if step.completed {
                assert_eq!((published.0, published.1), (if first < last { last - 1 } else { last + 1 }, last));
                assert_eq!((published.2, published.3, published.4), (12.0, 13.0, 13.5));
                assert_eq!(pose_fraction(published.2, published.3, published.4), 1.0);
                assert_eq!(terminal_pose_state(before, after, true, true), after);
                break;
            }
            assert_eq!(published, after);
        }
    }
    let pose = (4, 4, 1.0, 2.0, 1.0);
    assert_eq!(terminal_pose_state(pose, pose, true, false), pose);
}

#[cfg(test)]
#[test]
fn terminal_event_clears_active_only_for_completed_nonlooping_multiframe() {
    assert_eq!(terminal_event_flags(0x40049, 0, 5, true, false), 0x40041);
    assert_eq!(terminal_event_flags(0x40049, 5, 0, true, false), 0x40041);
    assert_eq!(terminal_event_flags(0x40049, 0, 5, false, false), 0x40049);
    assert_eq!(terminal_event_flags(0x40049, 0, 5, true, true), 0x40049);
    assert_eq!(terminal_event_flags(0x40049, 5, 5, true, false), 0x40049);
}

#[cfg(test)]
#[test]
fn completion_eligibility_rechecks_the_current_slot() {
    assert!(completion_callback_eligible(3, 0x40041));
    for bit in [8, 0x1000_0000, 0x8000_0000] {
        assert!(!completion_callback_eligible(3, 0x40041 | bit));
    }
    assert!(!completion_callback_eligible(0, 0));
}

#[cfg(test)]
#[test]
fn completion_callback_marks_any_slot_mutation() {
    let before = [0u8; 0x40];
    assert_eq!(completion_callback_slot_flags(&before, &before, 0x108), 0x108);
    for offset in 0..0x40 {
        let mut after = before;
        after[offset] = 1;
        assert_eq!(completion_callback_slot_flags(&before, &after, 0x108), 0x8000_0108);
    }
    assert_eq!(completion_callback_slot_flags(&before, &before, 0x8000_0108), 0x8000_0108);
}

#[cfg(test)]
#[test]
fn transient_flag_is_aggregated_before_occupied_slots_clear_it() {
    let slots = [(1, 0x8000_0008), (0, 0x8000_0208), (2, 0x8000_0000), (3, 0x1234)];
    let (flags, active) = aggregate_action_slots(slots);
    assert_eq!(flags & 0x8000_0000, 0x8000_0000);
    assert_eq!(active, 1);
    assert_eq!(slots.map(|(id, flags)| saved_action_slot_flags(id, flags)),
        [0x8, 0x8000_0208, 0, 0x1234]);
    let saved = slots.map(|(id, flags)| (id, saved_action_slot_flags(id, flags)));
    assert_eq!(aggregate_action_slots(saved).0 & 0x8000_0000, 0);
}

/// Resolve the bounded frame ranges supported by the bridge. The DLL treats
/// a negative secondary start as absent and falls back to the primary range
/// when flag 4 is set. Only the conventional -1 sentinel is accepted here.
pub fn action_loop_range(flags: u32, first: u32, last: u32, loop_first: u32, loop_last: u32)
    -> Result<Option<(u32, u32)>, &'static str>
{
    if first > 65535 || last > 65535 { return Err("unsupported primary range"); }
    if loop_first == u32::MAX {
        return Ok(if flags & 4 != 0 { Some((first, last)) } else { None });
    }
    if loop_first > 65535 || loop_last > 65535 { return Err("unsupported loop range"); }
    Ok(Some((loop_first, loop_last)))
}

/// Slot +0x18/+0x1c retain the supplied secondary values when looping is
/// disabled; an implicit loop instead publishes the resolved primary range.
/// The caller is responsible for any applicable upper clamping.
pub fn published_secondary_range(loop_range: Option<(u32, u32)>, first: u32, last: u32) -> (u32, u32) {
    loop_range.unwrap_or((first, last))
}

/// Write the primary range in a little-endian 0x40-byte published slot.
/// The caller remains responsible for ensuring the slot is writable.
pub fn write_primary_range(slot: &mut [u8], first: u32, last: u32) -> Result<(), &'static str> {
    let fields = slot.get_mut(0x10..0x18).ok_or("short action slot")?;
    fields[..4].copy_from_slice(&first.to_le_bytes());
    fields[4..].copy_from_slice(&last.to_le_bytes());
    Ok(())
}

#[cfg(test)]
#[test]
fn primary_range_publication_replaces_only_the_range_fields() {
    let mut slot = [0xaa; 0x40];
    write_primary_range(&mut slot, 4, 9).unwrap();
    write_primary_range(&mut slot, 88, 58).unwrap();
    assert_eq!(&slot[0x10..0x18], &[88, 0, 0, 0, 58, 0, 0, 0]);
    assert!(slot[..0x10].iter().chain(&slot[0x18..]).all(|&b| b == 0xaa));
    let mut short = [0xaa; 0x17];
    assert!(write_primary_range(&mut short, 1, 2).is_err());
    assert_eq!(short, [0xaa; 0x17]);
}

#[cfg(test)]
#[test]
fn published_secondary_range_tracks_explicit_implicit_and_disabled_loops() {
    for (flags, first, last, secondary, expected) in [
        (0, 1, 3, (5, 7), (5, 7)),
        (4, 88, 58, (u32::MAX, u32::MAX), (88, 58)),
        (0, 1, 3, (u32::MAX, 42), (u32::MAX, 42)),
    ] {
        let resolved = action_loop_range(flags, first, last, secondary.0, secondary.1).unwrap();
        assert_eq!(published_secondary_range(resolved, secondary.0, secondary.1), expected);
    }
}

/// Flags after opening and starting an action in the supported 16-bit range.
/// The caller supplies the resolved loop range and any clamped frame values.
pub fn started_action_flags(flags: u32, first: u32, last: u32, has_loop: bool) -> u32 {
    let mut result = flags & !(0x1000_0000 | 8 | 4);
    if has_loop { result |= 4; }
    if last < first { result |= 0x2000_0000; }
    result | 8
}

#[cfg(test)]
#[test]
fn started_flags_match_open_and_direction_for_bounded_frames() {
    assert_eq!(started_action_flags(0x1000_0004, 8, 2, false), 0x2000_0008);
    assert_eq!(started_action_flags(0, 2, 8, true), 12);
    assert_eq!(started_action_flags(0x2000_0108, 2, 8, false), 0x2000_0108);
    assert_eq!(started_action_flags(0, 2, 2, false), 8);
}

#[cfg(test)]
#[test]
fn implicit_loop_uses_primary_range_only_when_flagged() {
    assert_eq!(action_loop_range(4, 88, 58, u32::MAX, u32::MAX), Ok(Some((88, 58))));
    assert_eq!(action_loop_range(0, 1, 3, u32::MAX, 42), Ok(None));
    assert_eq!(action_loop_range(0, 1, 3, 5, 7), Ok(Some((5, 7))));
    assert!(action_loop_range(4, 0, 2, 0xffff_fffe, 2).is_err());
    assert!(action_loop_range(4, 0, 2, 1, 65536).is_err());
}

#[cfg(test)]
#[test]
fn action_slot_aggregation_preserves_layers_and_counts_live_ids() {
    assert_eq!(aggregate_action_slots([(0, 0); 4]), (0x0800_0000, 0));
    assert_eq!(aggregate_action_slots([
        (1, 0x1009), (0, 0x208), (2, 0x1000_0000), (3, 0x8000_0008),
    ]), (0x9800_1209, 2));
    assert_eq!(aggregate_action_slots([(0, 0x0080_0008); 4]), (0x0080_0000, 0));
}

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
    pub fraction: f32,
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
pub fn pose_fraction(current: f32, next: f32, now: f32) -> f32 {
    if !current.is_finite() || !next.is_finite() || !now.is_finite() || next <= current {
        return 0.0;
    }
    let fraction = (now - current) / (next - current);
    if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 }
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
            fraction: pose_fraction(f32::from_bits(word(0x28)), f32::from_bits(word(0x2c)),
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
    let mut rotation = [0.0; 3];
    let mut translation = [0.0; 3];
    for i in 0..3 {
        let mut b = b_rot[i];
        if b - a_rot[i] > 120.0 { b -= 360.0; }
        if b - a_rot[i] < -120.0 { b += 360.0; }
        rotation[i] = a_rot[i] + (b - a_rot[i]) * fraction;
        translation[i] = a_pos[i] + (b_pos[i] - a_pos[i]) * fraction;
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

/// Bounded bidirectional, non-looping action timing. Callbacks are deliberately not
/// invoked here: the caller must handle engine pointer validity and reentrancy.
#[derive(Debug, Clone, PartialEq)]
pub struct ForwardClock {
    frame: u32,
    last: u32,
    next_time: f32,
    current_time: f32,
    frame_time: f32,
    first_pending: bool,
    finished: bool,
}

#[derive(Debug, PartialEq)]
pub struct Advance {
    pub frames: Vec<u32>,
    pub completed: bool,
}

/// One 16-byte engine-supplied animation event. Addresses are retained as
/// integers; parsing does not call either function pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameEvent {
    pub first: i32,
    pub last: i32,
    pub movement_callback: u32,
    pub event_callback: u32,
}

/// Parse a bounded, sentinel-terminated event table. The engine terminates on
/// a negative first frame. The caller must copy readable bytes before calling.
pub fn parse_frame_events(bytes: &[u8], max_events: usize) -> Result<Vec<FrameEvent>, &'static str> {
    let mut result = Vec::new();
    for r in bytes.chunks_exact(16).take(max_events.saturating_add(1)) {
        let word = |n: usize| u32::from_le_bytes(r[n..n + 4].try_into().unwrap());
        let first = word(0) as i32;
        if first < 0 { return Ok(result); }
        if result.len() >= max_events { return Err("event count limit exceeded"); }
        let last = word(4) as i32;
        if last < first { return Err("invalid event frame range"); }
        result.push(FrameEvent { first, last, movement_callback: word(8), event_callback: word(12) });
    }
    Err("missing event sentinel")
}

/// Return matching event indices in source order for each crossed frame.
pub fn matching_events(frames: &[u32], events: &[FrameEvent]) -> Vec<(u32, usize)> {
    let mut result = Vec::new();
    for &frame in frames {
        if frame > i32::MAX as u32 { continue; }
        for (index, event) in events.iter().enumerate() {
            if event.first <= frame as i32 && frame as i32 <= event.last {
                result.push((frame, index));
            }
        }
    }
    result
}

/// Separate initial dispatch from per-update dispatch so the initial marker
/// can be published between the two callback batches.
pub fn single_frame_event_batches(frame: u32, needs_initial: bool, events: &[FrameEvent])
    -> Vec<Vec<(u32, usize)>>
{
    let matches = matching_events(&[frame], events);
    if needs_initial { vec![matches.clone(), matches] } else { vec![matches] }
}

/// Plan the initial current-frame dispatch separately from crossed-frame
/// events. The clock's first step already represents the initial frame.
pub fn multi_frame_event_batches(current: u32, initial_step: bool, needs_initial: bool,
    stepped_frames: &[u32], events: &[FrameEvent]) -> Vec<Vec<(u32, usize)>>
{
    if initial_step {
        return vec![if needs_initial { matching_events(&[current], events) } else { Vec::new() }];
    }
    let stepped = matching_events(stepped_frames, events);
    if needs_initial { vec![matching_events(&[current], events), stepped] } else { vec![stepped] }
}

#[cfg(test)]
#[test]
fn cleared_initial_marker_dispatches_current_before_crossed_frame() {
    let events = [
        FrameEvent { first: 3, last: 3, movement_callback: 0, event_callback: 1 },
        FrameEvent { first: 4, last: 4, movement_callback: 0, event_callback: 2 },
    ];
    assert_eq!(multi_frame_event_batches(3, false, true, &[4], &events), vec![vec![(3, 0)], vec![(4, 1)]]);
    assert_eq!(multi_frame_event_batches(3, false, true, &[], &events), vec![vec![(3, 0)], vec![]]);
    assert_eq!(multi_frame_event_batches(3, false, false, &[4], &events), vec![vec![(4, 1)]]);
    assert_eq!(multi_frame_event_batches(3, true, true, &[3], &events), vec![vec![(3, 0)]]);
    assert_eq!(multi_frame_event_batches(3, true, false, &[3], &events), vec![vec![]]);
}

/// Prepare the root layer's single-frame loop re-entry. The DLL keeps the
/// published direction flag, so only accept ranges consistent with it.
/// Zero duration remains unsupported because a newly scheduled bridge clock
/// requires a strictly increasing time.
pub fn prepare_single_frame_loop_clock(
    range: (u32, u32), reverse: bool, now: f32, duration: f32,
) -> Result<ForwardClock, &'static str> {
    let (first, last) = range;
    if (reverse && first < last) || (!reverse && first > last) {
        return Err("loop direction mismatch");
    }
    let mut clock = ForwardClock::new(first, last, now, duration)?;
    clock.advance_one_holding_single(now, first == last)?;
    Ok(clock)
}

#[cfg(test)]
#[test]
fn single_frame_loop_reentry_clock_consumes_entry_without_redelivery() {
    for (range, reverse) in [((2, 4), false), ((4, 2), true), ((2, 2), false), ((2, 2), true)] {
        let mut clock = prepare_single_frame_loop_clock(range, reverse, 10., 1.).unwrap();
        assert_eq!(clock.pose_state(10.).unwrap().0, range.0);
        let step = clock.advance_one(10.).unwrap();
        assert!(step.frames.is_empty());
        assert_eq!(step.completed, range.0 == range.1);
    }
    assert!(prepare_single_frame_loop_clock((4, 2), false, 10., 1.).is_err());
    assert!(prepare_single_frame_loop_clock((2, 4), true, 10., 1.).is_err());
    assert!(prepare_single_frame_loop_clock((2, 4), false, 10., 0.).is_err());
}

#[cfg(test)]
#[test]
fn single_frame_dispatch_batches_preserve_initial_and_event_order() {
    let events = [
        FrameEvent { first: 3, last: 5, movement_callback: 0, event_callback: 1 },
        FrameEvent { first: 4, last: 4, movement_callback: 0, event_callback: 2 },
        FrameEvent { first: 6, last: 7, movement_callback: 0, event_callback: 3 },
    ];
    let one = vec![(4, 0), (4, 1)];
    assert_eq!(single_frame_event_batches(4, true, &events), vec![one.clone(), one.clone()]);
    assert_eq!(single_frame_event_batches(4, false, &events), vec![one]);
    assert_eq!(single_frame_event_batches(4, true, &[]), vec![vec![], vec![]]);
}

impl ForwardClock {
    /// Delay completion of a single-frame action. Per-update dispatch is
    /// handled separately by the bridge, not by the clock.
    pub fn advance_one_holding_single(&mut self, now: f32, hold: bool) -> Result<Advance, &'static str> {
        let mut step = self.advance_one(now)?;
        if hold && step.completed {
            self.finished = false;
            step.completed = false;
        }
        Ok(step)
    }

    /// State to publish into an engine-compatible pose slot after advancing.
    pub fn pose_state(&self, now: f32) -> Option<(u32, u32, f32, f32, f32)> {
        if !now.is_finite() { return None; }
        let next = if self.frame < self.last { self.frame + 1 }
            else if self.frame > self.last { self.frame - 1 } else { self.frame };
        Some((self.frame, next, self.current_time, self.next_time, now))
    }

    pub fn new(first: u32, last: u32, start_time: f32, frame_time: f32) -> Result<Self, &'static str> {
        if first.abs_diff(last) > 65535 { return Err("unsupported frame range"); }
        if !start_time.is_finite() || !frame_time.is_finite() || frame_time <= 0.0 {
            return Err("invalid action timing");
        }
        let next_time = start_time + frame_time;
        if !next_time.is_finite() || next_time <= start_time { return Err("invalid next frame time"); }
        Ok(Self { frame: first, last, next_time, current_time: start_time, frame_time, first_pending: true, finished: false })
    }

    /// External writes change future increments, not the already scheduled
    /// current/next key times. Reject invalid writes without altering state.
    pub fn set_frame_time(&mut self, frame_time: f32) -> Result<(), &'static str> {
        if !frame_time.is_finite() || frame_time < 0.0 { return Err("invalid action timing"); }
        self.frame_time = frame_time;
        Ok(())
    }

    /// Advance at most one event-bearing frame, allowing the caller to publish
    /// and dispatch it before progressing. Errors leave the clock unchanged.
    pub fn advance_one(&mut self, now: f32) -> Result<Advance, &'static str> {
        if !now.is_finite() { return Err("invalid update time"); }
        let mut next = self.clone();
        let mut frames = Vec::new();
        if !next.finished && next.first_pending {
            next.first_pending = false;
            frames.push(next.frame);
        } else if !next.finished && next.frame != next.last && now >= next.next_time {
            if next.frame_time == 0.0 && next.frame.abs_diff(next.last) > 1 {
                *self = next;
                return Ok(Advance { frames, completed: false });
            }
            let t = next.next_time + next.frame_time;
            if !t.is_finite() || (next.frame_time != 0.0 && t <= next.next_time) { return Err("invalid next frame time"); }
            if next.frame < next.last { next.frame += 1; } else { next.frame -= 1; }
            next.current_time = next.next_time;
            next.next_time = t;
            frames.push(next.frame);
        }
        let completed = !next.finished && next.frame == next.last && !next.first_pending;
        if completed { next.finished = true; }
        *self = next;
        Ok(Advance { frames, completed })
    }

    /// Returns every newly crossed frame, including the initial frame once.
    /// Large jumps are bounded and rejected without mutating the clock.
    pub fn advance(&mut self, now: f32, limit: usize) -> Result<Advance, &'static str> {
        if !now.is_finite() { return Err("invalid update time"); }
        let mut next = self.clone();
        let mut frames = Vec::new();
        if !next.finished && next.first_pending {
            next.first_pending = false;
            frames.push(next.frame);
        }
        while !next.finished && next.frame != next.last && now >= next.next_time {
            if next.frame_time == 0.0 && next.frame.abs_diff(next.last) > 1 { break; }
            if next.frame < next.last { next.frame += 1; } else { next.frame -= 1; }
            frames.push(next.frame);
            if frames.len() > limit { return Err("action frame limit exceeded"); }
            let t = next.next_time + next.frame_time;
            if !t.is_finite() || (next.frame_time != 0.0 && t <= next.next_time) { return Err("invalid next frame time"); }
            next.current_time = next.next_time;
            next.next_time = t;
        }
        if frames.len() > limit { return Err("action frame limit exceeded"); }
        // A single-frame, non-looping action completes on its first update.
        // Other actions finish when the last frame is reached.
        let completed = !next.finished && next.frame == next.last && !next.first_pending;
        if completed { next.finished = true; }
        *self = next;
        Ok(Advance { frames, completed })
    }
}

#[cfg(test)]
#[test]
fn incremental_clock_dispatches_each_frame_before_advancing_again() {
    for (first, last, expected) in [(0, 3, vec![0, 1, 2, 3]), (3, 0, vec![3, 2, 1, 0])] {
        let mut clock = ForwardClock::new(first, last, 0.0, 1.0).unwrap();
        let mut observed = Vec::new();
        loop {
            let step = clock.advance_one(10.0).unwrap();
            if let Some(&frame) = step.frames.first() {
                assert_eq!(clock.pose_state(10.0).unwrap().0, frame);
                observed.push(frame);
            }
            if step.completed { break; }
        }
        assert_eq!(observed, expected);
        assert!(clock.advance_one(10.0).unwrap().frames.is_empty());
    }
    let mut clock = ForwardClock::new(0, 3, 0.0, 1.0).unwrap();
    assert_eq!(clock.advance_one(0.0).unwrap().frames, vec![0]);
    assert!(clock.advance_one(0.5).unwrap().frames.is_empty());
    let before = clock.clone();
    assert!(clock.advance_one(f32::NAN).is_err());
    assert_eq!(clock, before);
}

#[cfg(test)]
#[test]
fn incremental_clock_matches_batch_and_can_stop_on_callback() {
    for (first, last) in [(0, 4), (4, 0), (2, 2)] {
        for now in [0.0, 0.5, 1.0, 3.5, 10.0] {
            let original = ForwardClock::new(first, last, 0.0, 1.0).unwrap();
            let mut batch = original.clone();
            let expected = batch.advance(now, 1024).unwrap();
            let mut incremental = original;
            let mut frames = Vec::new();
            let mut completed = false;
            loop {
                let step = incremental.advance_one(now).unwrap();
                let empty = step.frames.is_empty();
                frames.extend(step.frames);
                completed |= step.completed;
                if empty || step.completed { break; }
            }
            assert_eq!(Advance { frames, completed }, expected);
            assert_eq!(incremental, batch);
        }
    }
    let mut clock = ForwardClock::new(0, 4, 0.0, 1.0).unwrap();
    assert_eq!(clock.advance_one(10.0).unwrap().frames, vec![0]);
    assert_eq!(clock.advance_one(10.0).unwrap().frames, vec![1]);
    // A callback that stops dispatch leaves later frames unconsumed.
    assert_eq!(clock.pose_state(10.0).unwrap().0, 1);
}

#[cfg(test)]
#[test]
fn published_frame_duration_changes_only_future_intervals() {
    let mut clock = ForwardClock::new(0, 5, 10.0, 1.0).unwrap();
    clock.set_frame_time(0.8).unwrap();
    assert_eq!(clock.pose_state(10.5), Some((0, 1, 10.0, 11.0, 10.5)));
    assert_eq!(clock.advance(11.0, 10).unwrap().frames, vec![0, 1]);
    let pose = clock.pose_state(11.2).unwrap();
    assert_eq!((pose.0, pose.1, pose.2), (1, 2, 11.0));
    assert!((pose.3 - 11.8).abs() < 0.0001);
    let before = clock.clone();
    assert!(clock.set_frame_time(f32::NAN).is_err());
    assert!(clock.set_frame_time(-1.0).is_err());
    assert_eq!(clock, before);
}

#[cfg(test)]
#[test]
fn zero_duration_holds_intermediate_keys_but_allows_terminal_key() {
    for (first, last) in [(0, 3), (3, 0)] {
        let mut clock = ForwardClock::new(first, last, 0.0, 1.0).unwrap();
        clock.set_frame_time(0.0).unwrap();
        assert_eq!(clock.advance(10.0, 10).unwrap().frames, vec![first]);
        let frozen = clock.clone();
        assert_eq!(clock.advance_one(10.0).unwrap(), Advance { frames: vec![], completed: false });
        assert_eq!(clock, frozen);
        clock.set_frame_time(1.0).unwrap();
        assert_eq!(clock.advance_one(1.0).unwrap().frames, vec![if first < last { first + 1 } else { first - 1 }]);
        assert_eq!(clock.advance_one(2.0).unwrap().frames, vec![if first < last { last - 1 } else { last + 1 }]);
        clock.set_frame_time(0.0).unwrap();
        assert_eq!(clock.advance_one(3.0).unwrap(), Advance { frames: vec![last], completed: true });
    }
}

fn short(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

fn range(first: i16, count: i16, limit: usize) -> Result<std::ops::Range<usize>, String> {
    if first < 0 || count < 0 { return Err("negative SMA range".into()); }
    let start = first as usize;
    let end = start.checked_add(count as usize).filter(|&n| n <= limit)
        .ok_or("SMA range out of bounds")?;
    Ok(start..end)
}

pub fn parse_actions(bytes: &[u8]) -> Result<Vec<Action>, String> {
    let archive = ResourceArchive::parse(bytes).map_err(|e| format!("{e:?}"))?;
    let section = |name: &[u8]| -> Result<Vec<u8>, String> {
        archive.read(name, 16 * 1024 * 1024).map_err(|e| format!("{e:?}"))?
            .ok_or_else(|| format!("missing {}", String::from_utf8_lossy(name)))
    };
    let header = section(b"MAHeader")?;
    if header.len() != 20 || f32::from_le_bytes(header[16..20].try_into().unwrap()) != 1.0 {
        return Err("unsupported SMA header".into());
    }
    let actions = section(b"MAActions")?;
    let tracks = section(b"MABones")?;
    let params = section(b"MAParams")?;
    let data = section(b"MAParamData")?;
    let keys = section(b"MAKeyFrames")?;
    let names = section(b"MABoneNames")?;
    if actions.len() % 40 != 0 || tracks.len() % 6 != 0
        || params.len() % 72 != 0 || keys.len() % 32 != 0 || names.len() % 32 != 0 {
        return Err("invalid SMA section length".into());
    }
    let mut result = Vec::new();
    for action in actions.chunks_exact(40) {
        let end = action[..32].iter().position(|&b| b == 0).ok_or("unterminated action name")?;
        if end == 0 { return Err("empty SMA action name".into()); }
        let track_range = range(short(action, 34), short(action, 32), tracks.len() / 6)?;
        let param_range = range(short(action, 38), short(action, 36), params.len() / 72)?;
        let mut bone_tracks = Vec::with_capacity(track_range.len());
        for i in track_range.clone() {
            let r = &tracks[i * 6..i * 6 + 6];
            let name_index = range(short(r, 0), 1, names.len() / 32)?.start;
            let name = &names[name_index * 32..name_index * 32 + 32];
            let name_end = name.iter().position(|&b| b == 0).ok_or("unterminated SMA bone name")?;
            if name_end == 0 { return Err("empty SMA bone name".into()); }
            let mut track_keys = Vec::new();
            for key_index in range(short(r, 4), short(r, 2), keys.len() / 32)? {
                let key = &keys[key_index * 32..key_index * 32 + 32];
                let frame = short(key, 0);
                if frame < 0 { return Err("negative SMA key frame".into()); }
                let component = |offset: usize| f32::from_le_bytes(key[offset..offset + 4].try_into().unwrap());
                let rotation = [component(8), component(12), component(16)];
                let translation = [component(20), component(24), component(28)];
                if rotation.iter().chain(translation.iter()).any(|x| !x.is_finite()) {
                    return Err("nonfinite SMA key frame".into());
                }
                track_keys.push(KeyFrame { frame: frame as u16,
                    flags: u32::from_le_bytes(key[4..8].try_into().unwrap()), rotation, translation });
            }
            bone_tracks.push(BoneTrack { bone_name: name[..name_end].to_vec(), keys: track_keys });
        }
        let mut frame_time = None;
        for i in param_range {
            let p = &params[i * 72..i * 72 + 72];
            let n = p[..32].iter().position(|&b| b == 0).ok_or("unterminated parameter name")?;
            if p[..n].eq_ignore_ascii_case(b"FrameTime") {
                if p[32] > 1 { return Err("unsupported FrameTime type".into()); }
                let offset = u32::from_le_bytes(p[36..40].try_into().unwrap()) as usize;
                let raw = data.get(offset..offset.checked_add(4).ok_or("parameter offset overflow")?)
                    .ok_or("parameter data out of bounds")?;
                let v = f32::from_le_bytes(raw.try_into().unwrap());
                if !v.is_finite() || v <= 0.0 { return Err("invalid FrameTime".into()); }
                frame_time = Some(v);
            }
        }
        result.push(Action { name: action[..end].to_vec(), track_count: track_range.len(), frame_time, tracks: bone_tracks });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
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
        assert!(super::range(-1, 1, 8).is_err());
        assert!(super::range(8, 1, 8).is_err());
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
}
