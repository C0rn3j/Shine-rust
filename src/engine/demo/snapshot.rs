//! Bounded reconstruction of snapshot state from the version 7.00 wire stream.
use super::{BitReader, object_state::{self, ObjectDelta, ObjectState}, player_state::{self, PlayerState}};
use std::{collections::BTreeMap, io};

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub sequence: u32,
    pub server_time: f32,
    pub delta_base: Option<u32>,
    pub flags: u8,
    pub player: PlayerState,
    pub objects: BTreeMap<u16, ObjectState>,
    pub areas: Vec<u8>,
}

#[derive(Default)]
pub struct SnapshotDecoder {
    baselines: BTreeMap<u16, ObjectState>,
    history: [Option<Snapshot>; 32],
}

impl SnapshotDecoder {
    pub fn install_baseline(&mut self, delta: &ObjectDelta) {
        match delta {
            ObjectDelta::State(state) => { self.baselines.insert(state.number, state.clone()); }
            ObjectDelta::Removed { number } => { self.baselines.remove(number); }
        }
    }

    /// State/history changes are committed only after the whole snapshot reads.
    pub fn read(&mut self, reader: &mut BitReader<'_>) -> io::Result<Snapshot> {
        let sequence = reader.read_bits(32)?;
        let server_time = f32::from_bits(reader.read_bits(32)?);
        let distance = reader.read_bits(8)?;
        let flags = reader.read_bits(8)? as u8;
        let base_sequence = if distance == 0 { None } else {
            let value = sequence.wrapping_sub(distance);
            ((value as i32) >= 1).then_some(value)
        };
        let base = match base_sequence {
            Some(number) => Some(self.history[(number & 31) as usize].as_ref().filter(|state| state.sequence == number)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("missing snapshot base {number}")))?),
            None => None,
        };
        let player = player_state::read_delta(reader, base.map(|snapshot| &snapshot.player))?;
        let mut objects = base.map(|snapshot| snapshot.objects.clone()).unwrap_or_default();
        let mut last_number = 0;
        loop {
            let number = reader.read_bits(10)? as u16;
            if number == 0 { break }
            if number <= last_number {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "unordered snapshot objects"));
            }
            last_number = number;
            let previous = objects.get(&number).or_else(|| self.baselines.get(&number));
            match object_state::read_delta(reader, number, previous)? {
                ObjectDelta::State(state) => { objects.insert(number, state); }
                ObjectDelta::Removed { number } => { objects.remove(&number); }
            }
        }
        let area_count = reader.read_bits(8)? as usize;
        if area_count > 63 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "too many snapshot area bytes"));
        }
        let mut areas = Vec::with_capacity(area_count);
        for _ in 0..area_count { areas.push(reader.read_bits(8)? as u8); }
        let state = Snapshot { sequence, server_time, delta_base: base_sequence, flags, player, objects, areas };
        self.history[(sequence & 31) as usize] = Some(state.clone());
        Ok(state)
    }
}

/// Only continuous transforms may use lookahead. Visibility and HUD state
/// belong to the latest snapshot delivered by DemoPlayer::advance.
pub struct PlaybackFrame<'a> {
    current: &'a Snapshot,
    next: Option<&'a Snapshot>,
    alpha: f32,
}

fn continuous(a: [f32; 3], b: [f32; 3]) -> bool {
    a.into_iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f32>() < 256.0 * 256.0
}

impl<'a> PlaybackFrame<'a> {
    pub(super) fn new(current: &'a Snapshot, next: Option<&'a Snapshot>, clock: Option<f64>) -> Self {
        let start = f64::from(current.server_time);
        let time = clock.unwrap_or(start);
        let next = next.filter(|s| start < time && time < f64::from(s.server_time));
        let alpha = next.map_or(0.0, |s| ((time - start) / (f64::from(s.server_time) - start)) as f32);
        Self { current, next, alpha }
    }

    // ClientStageNextSnapshot (1000e440) suppresses player interpolation
    // on a client switch or SNAPFLAG_NOT_ACTIVE transition. A respawn can
    // cross the entire map during the last interval of a death animation.
    fn camera_target(&self) -> Option<&Snapshot> {
        self.next.filter(|s| s.player.client_entity_index() == self.current.player.client_entity_index()
            && (s.flags ^ self.current.flags) & 4 == 0)
    }

    pub(crate) fn camera_motion(&self) -> ([f32; 3], u8) {
        let a = &self.current.player;
        let velocity = |p: &super::player_state::PlayerState| {
            std::array::from_fn(|i| f32::from_bits(p.fields[9+i]))
        };
        let cycle = a.fields[2] as u8;
        if let Some(b) = self.camera_target().map(|s| &s.player) {
            let advance = (b.fields[2] as u8).wrapping_sub(cycle);
            return (lerp_vec3(velocity(a), velocity(b), self.alpha),
                    cycle.wrapping_add((self.alpha * f32::from(advance)) as u8));
        }
        (velocity(a), cycle)
    }

    /// Eye position and recorded angles, before renderer axis conversion.
    pub fn camera(&self) -> ([f32; 3], [f32; 3]) {
        let player = &self.current.player;
        let a = player.pose();
        let mut eye = a.origin;
        let mut angles = a.view_angles;
        // 10012da0 interpolates the origin but retains the current view height.
        if let Some(b) = self.camera_target().map(|s| s.player.pose())
            && b.origin.iter().all(|v| v.is_finite())
            && b.view_angles.iter().all(|v| v.is_finite())
        {
            eye = lerp_vec3(a.origin, b.origin, self.alpha);
            angles = std::array::from_fn(|i| lerp_angle_deg(a.view_angles[i], b.view_angles[i], self.alpha));
        }
        eye[2] += a.view_height as f32;
        (eye, angles)
    }

    /// Inline brushes carry trajectories. The base of a moving door can
    /// stay unchanged for its entire trip; interpolating bases loses motion.
    pub fn brush_pose(&self, obj: &ObjectState, time: f32) -> Option<([f32; 3], [f32; 3])> {
        if obj.entity_type() != 8 || !time.is_finite() { return None; }
        let next = self.next.and_then(|s| s.objects.get(&obj.number)).filter(|n|
            n.entity_type() == 8 && n.model_index() == obj.model_index() && n.spawn_count() == obj.spawn_count());
        let evaluate = |start: usize, base: [f32; 3]| {
            let mut value = base;
            if obj.fields[start] == 3 {
                // TR_LINEAR: the transmitted base is already moving, but
                // the client still adds the full trajectory displacement.
                let elapsed = time - f32::from_bits(obj.fields[start + 1]);
                for (i, v) in value.iter_mut().enumerate() {
                    *v += elapsed * f32::from_bits(obj.fields[start + 6 + i]);
                }
            } else if obj.fields[start] == 4 {
                let begin = f32::from_bits(obj.fields[start + 1]);
                let duration = f32::from_bits(obj.fields[start + 2]);
                if !begin.is_finite() || !duration.is_finite() || duration < 0.0 { return None; }
                let elapsed = (time - begin).clamp(0.0, duration);
                for (i, v) in value.iter_mut().enumerate() {
                    *v += elapsed * f32::from_bits(obj.fields[start + 6 + i]);
                }
            } else if let Some(n) = next {
                if start == 11 && obj.fields[start] == 1 {
                    value = std::array::from_fn(|i| lerp_angle_deg(base[i], n.angles()[i], self.alpha));
                } else if start == 2 && obj.fields[start] == 1 && continuous(base, n.origin()) {
                    value = lerp_vec3(base, n.origin(), self.alpha);
                }
            }
            value.iter().all(|v| v.is_finite()).then_some(value)
        };
        Some((evaluate(2, obj.origin())?, evaluate(11, obj.angles())?))
    }

    pub fn entity_pose(&self, obj: &ObjectState) -> ([f32; 3], f32) {
        let origin = obj.origin();
        let yaw = obj.angles()[1];
        if let Some(next) = self.next.and_then(|s| s.objects.get(&obj.number))
            && next.model_index() == obj.model_index()
            && next.entity_type() == obj.entity_type()
            && next.spawn_count() == obj.spawn_count()
            && continuous(origin, next.origin())
            && next.angles()[1].is_finite()
        {
            return (
                lerp_vec3(origin, next.origin(), self.alpha),
                lerp_angle_deg(yaw, next.angles()[1], self.alpha),
            );
        }
        (origin, yaw)
    }
}

/// Linearly interpolate two 3D vectors by `t` clamped to `[0.0, 1.0]`.
pub fn lerp_vec3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Shortest-arc degree interpolation between `a` and `b` for `t` in `[0.0, 1.0]`.
pub fn lerp_angle_deg(a: f32, b: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let mut delta = (b - a) % 360.0;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    a + delta * t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Writer { bytes: Vec<u8>, bits: usize }
    impl Writer {
        fn put(&mut self, value: u32, width: usize) {
            for bit in 0..width {
                if self.bits % 8 == 0 { self.bytes.push(0); }
                self.bytes[self.bits / 8] |= (((value >> bit) & 1) as u8) << (self.bits % 8);
                self.bits += 1;
            }
        }
        fn header(&mut self, seq: u32, delta: u32) {
            self.put(seq,32); self.put(5f32.to_bits(),32);
            self.put(delta,8); self.put(2,8);
            for _ in 0..56 { self.put(0,1); }
        }
    }
    #[test]
    fn reconstructs_baseline_and_removal_across_snapshots() {
        let mut decoder = SnapshotDecoder::default();
        let baseline = ObjectState { number: 7, fields: [11; 54] };
        decoder.install_baseline(&ObjectDelta::State(baseline.clone()));
        let mut first = Writer::default(); first.header(1,0);
        first.put(7,10); first.put(0,1); first.put(0,1);
        first.put(0,10); first.put(1,8); first.put(0xaa,8);
        let a = decoder.read(&mut BitReader::new(&first.bytes)).unwrap();
        assert_eq!(a.objects[&7],baseline);
        assert_eq!(a.areas, [0xaa]);
        let mut second = Writer::default(); second.header(2,1);
        second.put(7,10); second.put(1,1); second.put(0,10); second.put(0,8);
        let b = decoder.read(&mut BitReader::new(&second.bytes)).unwrap();
        assert_eq!(b.delta_base,Some(1));
        assert!(b.objects.is_empty());
        let mut missing = Writer::default(); missing.header(8,3);
        assert_eq!(decoder.read(&mut BitReader::new(&missing.bytes)).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn brush_trajectories_clamp_to_segment_and_reject_invalid_times() {
        let snap = Snapshot {
            sequence: 1, server_time: 10.0, flags: 0, delta_base: None,
            player: Default::default(), objects: Default::default(), areas: vec![],
        };
        let frame = PlaybackFrame::new(&snap, None, None);
        let mut door = ObjectState { number: 113, fields: [0; 54] };
        door.fields[0] = 8;
        door.fields[2] = 4;
        door.fields[3] = 10f32.to_bits();
        door.fields[4] = 0.328f32.to_bits();
        door.fields[5] = (-82f32).to_bits();
        door.fields[8] = 250f32.to_bits();
        assert_eq!(frame.brush_pose(&door, 9.0).unwrap().0[0], -82.0);
        assert_eq!(frame.brush_pose(&door, 10.25).unwrap().0[0], -19.5);
        assert_eq!(frame.brush_pose(&door, 11.0).unwrap().0[0], 0.0);
        door.fields[11] = 4;
        door.fields[12] = 10f32.to_bits();
        door.fields[13] = 1f32.to_bits();
        door.fields[18] = 90f32.to_bits();
        assert_eq!(frame.brush_pose(&door, 10.5).unwrap().1, [0.0, 45.0, 0.0]);
        for duration in [-1.0, f32::NAN, f32::INFINITY] {
            door.fields[4] = duration.to_bits();
            assert!(frame.brush_pose(&door, 10.0).is_none());
        }
    }

    #[test]
    fn interpolates_vectors_and_shortest_arc_angles() {
        assert_eq!(lerp_vec3([0.0, 10.0, -5.0], [10.0, 20.0, 5.0], 0.5), [5.0, 15.0, 0.0]);
        assert_eq!(lerp_vec3([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], 2.0), [10.0, 0.0, 0.0]);
        assert_eq!(lerp_angle_deg(170.0, -170.0, 0.5), 180.0);
        assert_eq!(lerp_angle_deg(-170.0, 170.0, 0.5), -180.0);
        assert_eq!(lerp_angle_deg(10.0, 50.0, 0.25), 20.0);
    }
}
