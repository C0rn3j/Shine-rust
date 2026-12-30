//! Snapshot player-state delta wire decoder for the selected 7.00 engine.
//!
//! Fields retain their table order and raw wire values, not the original
//! process's resolved model/sound pointers. Float fields contain IEEE bits.

use super::BitReader;
use std::io;

/// Bit widths from the field table at 0x10168d10. Zero denotes the
/// compressed-or-raw float encoding. The original table has -8 at index 27;
/// its bit reader returns the eight bits without normal sign extension.
const WIDTHS: [i8; 52] = [
    0, 8, 8, 12, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 16, 16, 16, 16, 8, 8, 8, 8, 10,
    8, 0, 0, 0, -8, 8, 8, 8, 8, 0, 0, 0, 10, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8,
    8, 8, 32, 16, 1,
];

/// Byte offsets in the original player-state structure, in field-table order.
/// These are identifiers for mapping fields, not Rust struct offsets.
pub const FIELD_OFFSETS: [u16; 52] = [
    12, 16, 20, 24, 28, 32, 164, 168, 172, 188, 192, 196, 200, 204, 208, 212,
    216, 248, 252, 256, 260, 264, 268, 272, 292, 296, 300, 304, 308, 312, 316,
    320, 220, 224, 228, 232, 280, 281, 282, 283, 284, 285, 286, 287, 288, 289,
    290, 291, 352, 244, 544, 1064,
];

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerState {
    /// Values indexed by field-table order. Float-valued entries use `f32` bits.
    pub fields: [u32; 52],
    pub stats: [u16; 16],
    pub persistent: [u16; 16],
    pub ammo: [u16; 16],
    /// The original converts each received signed 32-bit integer to float.
    pub powerups: [f32; 16],
}

impl Default for PlayerState {
    fn default() -> Self {
        Self { fields: [0; 52], stats: [0; 16], persistent: [0; 16], ammo: [0; 16], powerups: [0.0; 16] }
    }
}

/// Direct wire-state pose, before interpolation, camera shake, or view offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerPose {
    pub origin: [f32; 3],
    pub view_angles: [f32; 3],
    /// Preserves the DLL reader's non-sign-extended 8-bit result.
    pub view_height: i32,
}

impl PlayerState {
    /// EPlayerMoveType::PM_DEAD. Camera-only recordings can have zero health.
    pub fn is_dead(&self) -> bool { self.fields[1] == 3 }
    /// EPlayerMoveType::PM_INTERMISSION.
    pub fn is_intermission(&self) -> bool { self.fields[1] == 5 }
    pub fn teleported_from(&self, old: &Self) -> bool {
        self.client_entity_index() == old.client_entity_index()
            && (self.fields[49] ^ old.fields[49]) & 0x40000 != 0
    }

    pub fn pose(&self) -> PlayerPose {
        PlayerPose {
            origin: std::array::from_fn(|i| f32::from_bits(self.fields[6 + i])),
            view_angles: std::array::from_fn(|i| f32::from_bits(self.fields[24 + i])),
            view_height: self.fields[27] as i32,
        }
    }

    /// Original field 5 (`nClient_entity_index`).
    pub fn client_entity_index(&self) -> u16 { self.fields[5] as u16 }
    /// bMod_index at player-state offset 288. The local entity can be absent.
    pub fn model_index(&self) -> u8 { self.fields[44] as u8 }
    // ClientDrawStatusHud reads signed shorts at predicted PS +392 and +396.
    pub fn hud_team(&self) -> u16 { self.persistent[2] }
    pub fn hud_frags(&self) -> i16 { self.persistent[4] as i16 }
    /// Full ten-bit external event token at offset 268, including repeat bits.
    pub fn external_event(&self) -> u16 { self.fields[22] as u16 }
    /// `aStats[0]` (health).
    pub fn health(&self) -> i16 { self.stats[0] as i16 }
    /// `aStats[2]` (active weapon item index).
    pub fn active_weapon(&self) -> i16 { self.stats[2] as i16 }
    /// `aStats[4]` (armor).
    pub fn armor(&self) -> i16 { self.stats[4] as i16 }
    /// `aStats[7]` (owned weapons bitmask).
    pub fn owned_weapons_mask(&self) -> u16 { self.stats[7] }

    /// Recorded aAmmo is indexed by the item's ammo tag (docs/WEAPONS.md).
    /// Even the unlimited pistol displays the bullet reserve in the OG HUD.
    pub fn weapon_ammo(&self, weapon: usize) -> u16 {
        const TAGS: [usize; 9] = [3, 3, 0, 4, 5, 1, 2, 6, 2];
        TAGS.get(weapon).map_or(0, |&tag| self.ammo[tag])
    }
}

/// Read a delta against `base`, or against the all-zero initial state.
/// A failed read does not modify the supplied base.
pub fn read_delta(reader: &mut BitReader<'_>, base: Option<&PlayerState>) -> io::Result<PlayerState> {
    let mut result = base.cloned().unwrap_or_default();
    for (field, width) in result.fields.iter_mut().zip(WIDTHS) {
        if reader.read_bits(1)? == 0 { continue }
        *field = if width == 0 {
            if reader.read_bits(1)? == 0 {
                ((reader.read_bits(13)? as i32 - 4096) as f32).to_bits()
            } else {
                reader.read_bits(32)?
            }
        } else {
            reader.read_bits(width.unsigned_abs())?
        };
    }
    for array in [&mut result.stats, &mut result.persistent, &mut result.ammo] {
        if reader.read_bits(1)? != 0 {
            let mask = reader.read_bits(16)?;
            for (i, value) in array.iter_mut().enumerate() {
                if mask & (1 << i) != 0 { *value = reader.read_bits(16)? as u16; }
            }
        }
    }
    if reader.read_bits(1)? != 0 {
        let mask = reader.read_bits(16)?;
        for (i, value) in result.powerups.iter_mut().enumerate() {
            if mask & (1 << i) != 0 { *value = reader.read_bits(32)? as i32 as f32; }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_uses_recorded_ammo_tags() {
        let player = PlayerState { ammo: std::array::from_fn(|i| (10 + i) as u16), ..Default::default() };
        assert_eq!(std::array::from_fn(|i| player.weapon_ammo(i)), [13, 13, 10, 14, 15, 11, 12, 16, 12]);
        assert_eq!(player.weapon_ammo(99), 0);
    }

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
    }

    #[test]
    fn unchanged_fields_inherit_base_at_unaligned_offset() {
        let mut writer = Writer::default();
        writer.put(5, 3);
        for _ in 0..56 { writer.put(0, 1); }
        let mut base = PlayerState::default();
        base.fields[3] = 123;
        base.ammo[2] = 41;
        let mut reader = BitReader::new(&writer.bytes);
        assert_eq!(reader.read_bits(3).unwrap(), 5);
        assert_eq!(read_delta(&mut reader, Some(&base)).unwrap(), base);
    }

    #[test]
    fn decodes_field_changes_and_masked_arrays() {
        let mut writer = Writer::default();
        for i in 0..52 {
            match i {
                0 => { writer.put(1, 1); writer.put(0, 1); writer.put(4093, 13); }
                1 => { writer.put(1, 1); writer.put(42, 8); }
                4 => { writer.put(1, 1); writer.put(1, 1); writer.put(1.5f32.to_bits(), 32); }
                27 => { writer.put(1, 1); writer.put(0xfe, 8); }
                _ => writer.put(0, 1),
            }
        }
        writer.put(1, 1); writer.put(1 << 3, 16); writer.put(65530, 16);
        writer.put(0, 1);
        writer.put(1, 1); writer.put(1 << 15, 16); writer.put(23, 16);
        writer.put(1, 1); writer.put(1 << 1, 16); writer.put((-12i32) as u32, 32);
        let state = read_delta(&mut BitReader::new(&writer.bytes), None).unwrap();
        assert_eq!(f32::from_bits(state.fields[0]), -3.0);
        assert_eq!(state.fields[1], 42);
        assert_eq!(f32::from_bits(state.fields[4]), 1.5);
        assert_eq!(state.fields[27], 0xfe);
        assert_eq!(state.stats[3], 65530);
        assert_eq!(state.ammo[15], 23);
        assert_eq!(state.powerups[1], -12.0);
        assert!(read_delta(&mut BitReader::new(&writer.bytes[..writer.bytes.len() - 1]), None).is_err());
    }

    #[test]
    fn exposes_pose_from_named_field_table_positions() {
        let mut state = PlayerState::default();
        for (i, value) in [10.0f32, 20.0, 30.0].into_iter().enumerate() {
            state.fields[6 + i] = value.to_bits();
            state.fields[24 + i] = (value * 2.0).to_bits();
        }
        state.fields[27] = 24;
        assert_eq!(state.pose(), PlayerPose {
            origin: [10.0, 20.0, 30.0], view_angles: [20.0, 40.0, 60.0], view_height: 24,
        });
    }
}
