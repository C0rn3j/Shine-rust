//! Storage layouts published by the original PE32 renderer factory.
//! These are building blocks, not yet live engine-owned registries.

pub const TEXTURE_SLOTS: usize = 4096;
pub const EFFECTOR_SLOTS: usize = 2048;

/// The texture table is inline; the factory publishes the address of `items`,
/// not the preceding high-water word. Values are 32-bit process addresses.
#[repr(C)]
pub struct TextureRegistry32 {
    pub high_water: i32,
    pub items: [u32; TEXTURE_SLOTS],
}

impl Default for TextureRegistry32 {
    fn default() -> Self {
        Self { high_water: 0, items: [0; TEXTURE_SLOTS] }
    }
}

/// Header at the published effector base. `count_candidate` is distinct from
/// the normal-effector high-water and has not been behaviorally validated.
#[repr(C)]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct EffectorArrayHeader32 {
    pub items_address: u32,
    pub count_candidate: i32,
    pub capacity: i32,
}

/// Separate normal and type-7 allocation boundaries observed in
/// EffectorsInitialize/EffectorAllocate. Stores indices, not owned objects.
#[derive(Debug, PartialEq, Eq)]
pub struct EffectorSlots {
    slots: Box<[u32; EFFECTOR_SLOTS]>,
    normal_high_water: usize,
}

impl Default for EffectorSlots {
    fn default() -> Self {
        Self { slots: Box::new([0; EFFECTOR_SLOTS]), normal_high_water: 0 }
    }
}

impl EffectorSlots {
    pub fn slots(&self) -> &[u32; EFFECTOR_SLOTS] {
        &self.slots
    }

    pub fn normal_high_water(&self) -> usize {
        self.normal_high_water
    }

    /// Models the allocator's selection when a caller has already chosen a
    /// reusable normal slot, or -1 to append. Does not allocate an effector.
    /// Unlike the original, this rejects occupied or out-of-range explicit
    /// slots; it is a safe development model, not an ABI replacement.
    pub fn insert_normal(&mut self, requested: Option<usize>, value: u32) -> Result<usize, &'static str> {
        if value == 0 {
            return Err("null effector");
        }
        // The original checks this limit even for explicitly requested slots.
        if self.normal_high_water >= 0x5ff {
            return Err("normal effector limit reached");
        }
        let index = requested.unwrap_or(self.normal_high_water);
        if index >= 0x600 {
            return Err("normal effector index outside normal range");
        }
        if self.slots[index] != 0 {
            return Err("effector slot already occupied");
        }
        if requested.is_none() {
            self.normal_high_water += 1;
        }
        self.slots[index] = value;
        Ok(index)
    }

    /// Type 7 scans the reserved tail starting at 0x600. This models only
    /// selection/occupancy, not the original allocation or callback effects.
    pub fn insert_copy(&mut self, value: u32) -> Result<usize, &'static str> {
        if value == 0 {
            return Err("null effector");
        }
        let index = (0x600..EFFECTOR_SLOTS)
            .find(|&index| self.slots[index] == 0)
            .ok_or("copy effector limit reached")?;
        self.slots[index] = value;
        Ok(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn registry_layouts_are_pe32() {
        assert_eq!(offset_of!(TextureRegistry32, items), 4);
        assert_eq!(size_of::<TextureRegistry32>(), 4 + 4096 * 4);
        assert_eq!(size_of::<EffectorArrayHeader32>(), 12);
        assert_eq!(offset_of!(EffectorArrayHeader32, capacity), 8);
    }

    #[test]
    fn separate_normal_and_copy_indices() {
        let mut slots = EffectorSlots::default();
        assert_eq!(slots.insert_normal(None, 11), Ok(0));
        assert_eq!(slots.insert_normal(Some(8), 12), Ok(8));
        assert_eq!(slots.normal_high_water(), 1);
        assert_eq!(slots.insert_copy(13), Ok(0x600));
        assert_eq!(slots.insert_copy(14), Ok(0x601));
        assert_eq!(slots.insert_normal(Some(8), 15), Err("effector slot already occupied"));
        assert_eq!(slots.slots()[8], 12);
    }
}
