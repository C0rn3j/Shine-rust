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
        let distance = reader.read_bits(8)? as u32;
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
    fn interpolates_vectors_and_shortest_arc_angles() {
        assert_eq!(lerp_vec3([0.0, 10.0, -5.0], [10.0, 20.0, 5.0], 0.5), [5.0, 15.0, 0.0]);
        assert_eq!(lerp_vec3([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], 2.0), [10.0, 0.0, 0.0]);
        assert_eq!(lerp_angle_deg(170.0, -170.0, 0.5), 180.0);
        assert_eq!(lerp_angle_deg(-170.0, 170.0, 0.5), -180.0);
        assert_eq!(lerp_angle_deg(10.0, 50.0, 0.25), 20.0);
    }
}
