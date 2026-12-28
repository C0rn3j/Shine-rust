//! Action slot state, blend modes, callbacks, update gate, and loop ranges.

#[cfg(test)]
use super::*;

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
