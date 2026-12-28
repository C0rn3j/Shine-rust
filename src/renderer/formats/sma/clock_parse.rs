//! Forward action clock, frame events, and binary SMA parser.

use super::super::resource::ResourceArchive;
use super::*;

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

pub(super) fn range(first: i16, count: i16, limit: usize) -> Result<std::ops::Range<usize>, String> {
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

