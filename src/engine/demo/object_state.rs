//! Wire-level object deltas for the selected 7.00 engine.
use super::BitReader;
use std::io;

/// Original byte offset and bit width for each field in table order.
pub const FIELDS: [(u16, u8); 54] = [
    (52,8),(56,8),(60,3),(64,0),(68,0),(72,0),(76,0),(80,0),(84,0),
    (88,0),(92,0),(100,3),(104,0),(108,0),(112,0),(116,0),(120,0),
    (124,0),(128,0),(132,0),(44,0),(48,0),(4,0),(8,0),(12,0),(16,0),
    (20,0),(24,0),(32,32),(28,8),(155,8),(40,24),(140,8),(141,8),
    (142,8),(143,8),(144,8),(145,8),(146,8),(147,8),(148,8),(149,8),
    (150,8),(151,8),(153,8),(36,32),(168,10),(172,16),(160,10),
    (164,16),(96,0),(152,8),(156,8),(154,8),
];

// Low 54 bits of each 12-byte entry at 0x10168b98, read from the selected DLL.
const MASKS: [u64; 31] = [
    0x000000000080e0,0x000000000000e0,0x0000000000c0e0,0x03000000000000,
    0x000000040080e0,0x020000000000e1,0x00000000000080,0x0000000400c0e0,
    0x00000000008060,0x004000000080e0,0x010000000080e0,0x02000001c000e1,
    0x0040000000c0e0,0x0010008000c7ed,0x01000000000000,0x00000000000060,
    0x000000040000e0,0x004000000000e0,0x0100000000c0e0,0x004000040080e0,
    0x00000004008060,0x000000000040e0,0x010000040080e0,0x0000000000c000,
    0x0040000400c0e0,0x0300000000c0e0,0x000100100000e1,0x0000000000c060,
    0x010000000000e0,0x0100000400c0e0,0x2b127f9000c8e4,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectState {
    pub number: u16,
    /// Raw field-table values. Floats are IEEE bits; model/sound fields
    /// retain wire indices rather than process-specific asset handles.
    pub fields: [u32; 54],
}

impl ObjectState {
    /// Original field 0 (`eCLOBType`).
    pub fn entity_type(&self) -> u8 { self.fields[0] as u8 }
    /// Original field 1 (`mCLOBFlags`).
    pub fn flags(&self) -> u8 { self.fields[1] as u8 }
    /// Original fields 5..=7 (`tPos.trBase`).
    pub fn origin(&self) -> [f32; 3] {
        std::array::from_fn(|i| f32::from_bits(self.fields[5 + i]))
    }
    /// ClientEvaluateTrajectory (1000d8b0) at a recorded server timestamp.
    pub fn position_at(&self, time: f32) -> Option<[f32; 3]> {
        let mut p = self.origin();
        let dt = time - f32::from_bits(self.fields[3]);
        let duration = f32::from_bits(self.fields[4]);
        let scale = match self.fields[2] {
            0..=2 => return p.iter().all(|x| x.is_finite()).then_some(p),
            3 | 6 => dt,
            4 if duration.is_finite() && duration >= 0.0 => dt.clamp(0.0, duration),
            5 if duration.is_finite() && duration > 0.0 => (dt / duration * std::f32::consts::TAU).sin(),
            _ => return None,
        };
        for (i, v) in p.iter_mut().enumerate() {
            *v += scale * f32::from_bits(self.fields[8 + i]);
        }
        if self.fields[2] == 6 {
            p[2] -= 0.5 * dt * dt * f32::from_bits(self.fields[50]);
        }
        p.iter().all(|x| x.is_finite()).then_some(p)
    }
    /// Original fields 14..=16 (`tAngles.trBase`).
    pub fn angles(&self) -> [f32; 3] {
        std::array::from_fn(|i| f32::from_bits(self.fields[14 + i]))
    }
    /// Original field 40 (`ModIndex`, model-table index).
    pub fn model_index(&self) -> u8 { self.fields[40] as u8 }
    /// Original field 41 (`ModIndex2`, secondary model-table index).
    pub fn model_index2(&self) -> u8 { self.fields[41] as u8 }
    /// Original field 44 (`weapon`).
    pub fn weapon(&self) -> u8 { self.fields[44] as u8 }
    /// Field 51, byte 152 (`CEntityNetState::bSpawn_count`).
    pub fn spawn_count(&self) -> u8 { self.fields[51] as u8 }
    /// Original field 28 (`renderfx`).
    pub fn render_fx(&self) -> u32 { self.fields[28] }
    pub fn is_dead(&self) -> bool { self.render_fx() & 0x20000 != 0 }
    /// CCObject +0x1c, read by UpdateClientEntityEffectorAndSound (10008460).
    pub fn effector_index(&self) -> u8 { self.fields[29] as u8 }
    /// Original field 30 (`loopSound`, sound-table index).
    pub fn loop_sound_index(&self) -> u8 { self.fields[30] as u8 }
    /// Original field 48 (`eEvent`).
    pub fn event_id(&self) -> u32 { self.fields[48] }
    /// Original field 49 (`eventParm`).
    pub fn event_param(&self) -> u32 { self.fields[49] }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectDelta {
    Removed { number: u16 },
    State(ObjectState),
}

/// Decode the delta after the 10-bit object number. `base` must be the
/// matching previous object or baseline; `None` represents zero state.
pub fn read_delta(reader: &mut BitReader<'_>, number: u16, base: Option<&ObjectState>) -> io::Result<ObjectDelta> {
    if number > 1023 || base.is_some_and(|state| state.number != number) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid object base or number"));
    }
    if reader.read_bits(1)? != 0 {
        return Ok(ObjectDelta::Removed { number });
    }
    let mut state = base.cloned().unwrap_or(ObjectState { number, fields: [0; 54] });
    if reader.read_bits(1)? == 0 { return Ok(ObjectDelta::State(state)); }
    let selector = reader.read_bits(5)? as usize;
    let mask = if selector == 31 {
        let low = reader.read_bits(32)? as u64;
        let high = reader.read_bits(22)? as u64;
        low | (high << 32)
    } else {
        MASKS[selector]
    };
    for (i, (_, width)) in FIELDS.iter().enumerate() {
        if mask & (1u64 << i) == 0 { continue }
        state.fields[i] = if *width == 0 {
            if reader.read_bits(1)? == 0 {
                ((reader.read_bits(13)? as i32 - 4096) as f32).to_bits()
            } else {
                reader.read_bits(32)?
            }
        } else {
            reader.read_bits(*width)?
        };
    }
    Ok(ObjectDelta::State(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Writer { bytes: Vec<u8>, bits: usize }
    impl Writer {
        fn put(&mut self, value: u64, width: usize) {
            for bit in 0..width {
                if self.bits % 8 == 0 { self.bytes.push(0); }
                self.bytes[self.bits / 8] |= (((value >> bit) & 1) as u8) << (self.bits % 8);
                self.bits += 1;
            }
        }
    }

    #[test]
    fn removes_or_inherits() {
        let base = ObjectState { number: 7, fields: [9; 54] };
        assert_eq!(read_delta(&mut BitReader::new(&[1]), 7, Some(&base)).unwrap(), ObjectDelta::Removed { number: 7 });
        assert_eq!(read_delta(&mut BitReader::new(&[0]), 7, Some(&base)).unwrap(), ObjectDelta::State(base.clone()));
        assert!(read_delta(&mut BitReader::new(&[0]), 8, Some(&base)).is_err());
    }

    #[test]
    fn explicit_mask_decodes_floats_and_preserves_base() {
        let mut w = Writer::default();
        w.put(0,1); w.put(1,1); w.put(31,5);
        w.put((1 << 0) | (1 << 3) | (1u64 << 53),54);
        w.put(42,8); w.put(0,1); w.put(4094,13); w.put(99,8);
        let base = ObjectState { number: 4, fields: [17; 54] };
        let ObjectDelta::State(state) = read_delta(&mut BitReader::new(&w.bytes), 4, Some(&base)).unwrap() else { panic!() };
        assert_eq!(state.fields[0],42);
        assert_eq!(f32::from_bits(state.fields[3]),-2.0);
        assert_eq!(state.fields[53],99);
        assert_eq!(state.fields[1],17);
        assert!(read_delta(&mut BitReader::new(&w.bytes[..w.bytes.len()-1]), 4, Some(&base)).is_err());
    }

    #[test]
    fn indexed_mask_selects_expected_fields() {
        let mut w = Writer::default();
        w.put(0,1); w.put(1,1); w.put(6,5); // mask contains field 7 only
        w.put(1,1); w.put(3.5f32.to_bits() as u64,32);
        let ObjectDelta::State(state) = read_delta(&mut BitReader::new(&w.bytes), 1, None).unwrap() else { panic!() };
        assert_eq!(f32::from_bits(state.fields[7]),3.5);
    }
}
