//! Bounded SMA action metadata. This does not execute animation or callbacks.
use super::resource::ResourceArchive;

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

/// Bounded bidirectional, non-looping action timing. Callbacks are deliberately not
/// invoked here: the caller must handle engine pointer validity and reentrancy.
#[derive(Debug, Clone, PartialEq)]
pub struct ForwardClock {
    frame: u32,
    last: u32,
    next_time: f32,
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

impl ForwardClock {
    pub fn new(first: u32, last: u32, start_time: f32, frame_time: f32) -> Result<Self, &'static str> {
        if first.abs_diff(last) > 65535 { return Err("unsupported frame range"); }
        if !start_time.is_finite() || !frame_time.is_finite() || frame_time <= 0.0 {
            return Err("invalid action timing");
        }
        let next_time = start_time + frame_time;
        if !next_time.is_finite() || next_time <= start_time { return Err("invalid next frame time"); }
        Ok(Self { frame: first, last, next_time, frame_time, first_pending: true, finished: false })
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
            if next.frame < next.last { next.frame += 1; } else { next.frame -= 1; }
            frames.push(next.frame);
            if frames.len() > limit { return Err("action frame limit exceeded"); }
            let t = next.next_time + next.frame_time;
            if !t.is_finite() || t <= next.next_time { return Err("invalid next frame time"); }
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
