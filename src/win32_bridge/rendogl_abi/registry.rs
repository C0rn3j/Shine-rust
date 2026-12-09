//! Storage layouts published by the original PE32 renderer factory.
//! These are building blocks, not yet live engine-owned registries.

pub const TEXTURE_SLOTS: usize = 4096;
pub const EFFECTOR_SLOTS: usize = 2048;

/// Partial engine-visible STexPic record. Unrecovered fields remain zero.
/// The caller owns any memory whose address is placed in this record.
#[repr(C)]
pub struct TextureRecord32 {
    pub state: u32,
    pub index: u32,
    pub short_name: [u8; 48],
    pub path_part: [u8; 16],
    pub flags: u32,
    pub flags2: u32,
    pub normalized_name: [u8; 64],
    pub width: u32,
    pub height: u32,
    pub source_width: u32,
    pub source_height: u32,
    pub average_rgb: [f32; 3],
    pub payload_format: u32,
    pub variant_key: u32,
    pub gl_handle: u32,
    pub cache_index: i32,
    pub unknown: [u32; 9],
    pub alpha_address: u32,
}

impl TextureRecord32 {
    /// Simple archive texture record. Reject names that cannot fit original
    /// fields; only source dimensions and alpha are represented here.
    pub fn from_source(name: &[u8], index: u32, handle: u32,
        width: u32, height: u32, payload_format: u32, flags: u32,
        alpha_address: u32) -> Result<Self, &'static str> {
        let (_, short) = crate::renderer::formats::resource::split_startup_texture_name(name).ok_or("unsupported name")?;
        let split = name.len() - short.len() - 1;
        if short.len() >= 48 || split >= 16 || name.len() >= 64
            || width == 0 || height == 0 || handle == 0
            || (flags & 4 != 0 && alpha_address == 0) {
            return Err("unsupported texture record");
        }
        let mut record = Self {
            state: 1, index, short_name: [0; 48], path_part: [0; 16],
            flags, flags2: 0, normalized_name: [0; 64],
            width, height, source_width: width, source_height: height,
            average_rgb: [0.0; 3], payload_format, variant_key: 0,
            gl_handle: handle, cache_index: -1, unknown: [0; 9], alpha_address,
        };
        record.short_name[..short.len()].copy_from_slice(short);
        record.path_part[..split].copy_from_slice(&name[..split]);
        record.normalized_name[..name.len()].copy_from_slice(name);
        for byte in &mut record.normalized_name[..name.len()] {
            if *byte == b'/' { *byte = b'\\'; }
        }
        Ok(record)
    }
}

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

/// Partial engine-visible SEffector record (0x130 bytes, matching
/// OGLEffectorPartial). Unrecovered fields remain zero.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectorRecord32 {
    pub vtable: u32,
    pub render_sort_key: u32,
    pub flags: u32,
    pub render_flags: u32,
    pub cull_mode: i32,
    pub vertex_format_flags: u32,
    pub sort_order: i32,
    pub index: i32,
    pub media_type: i32,
    pub name: [u8; 64],
    pub lightmap_texture: u32,
    pub lightmap_selector: i32,
    pub unknown_6c: u32,
    pub draw_routine: u32,
    pub layers: u32,
    pub layer_count: i32,
    pub layer_capacity: i32,
    pub rest: [u32; 44],
}

impl EffectorRecord32 {
    pub fn new(
        vtable: u32,
        index: i32,
        media_type: i32,
        name_bytes: &[u8],
        lightmap_selector: i32,
        cull_mode: i32,
        sort_order: i32,
        flags: u32,
    ) -> Result<Self, &'static str> {
        if name_bytes.len() >= 64 || index < 0 || index >= EFFECTOR_SLOTS as i32 {
            return Err("invalid effector record parameters");
        }
        let mut name = [0u8; 64];
        name[..name_bytes.len()].copy_from_slice(name_bytes);
        let render_sort_key = (((sort_order as u32) << 21) | (index as u32)) << 7;
        Ok(Self {
            vtable,
            render_sort_key,
            flags,
            render_flags: 0,
            cull_mode,
            vertex_format_flags: 0,
            sort_order,
            index,
            media_type,
            name,
            lightmap_texture: 0,
            lightmap_selector,
            unknown_6c: 0,
            draw_routine: 0,
            layers: 0,
            layer_count: 0,
            layer_capacity: 0,
            rest: [0; 44],
        })
    }
}

/// Partial engine-visible model record (0x134 bytes, matching OGLModelBasePartial).
#[repr(C)]
pub struct ModelRecord32 {
    pub vtable: u32,
    pub name: [u8; 256],
    pub registry_index: i32,
    pub needs_load: i32,
    pub loaded: i32,
    pub model_type: i32,
    pub unknown_114: u32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub radius: f32,
}

impl ModelRecord32 {
    pub fn new(vtable: u32, index: i32, model_name: &[u8]) -> Result<Self, &'static str> {
        if model_name.len() >= 256 || index < 0 {
            return Err("invalid model record parameters");
        }
        let mut name = [0u8; 256];
        name[..model_name.len()].copy_from_slice(model_name);
        Ok(Self {
            vtable,
            name,
            registry_index: index,
            needs_load: 0,
            // A level requires a larger record with collision and entity data.
            // Never advertise an SLV placeholder as a successfully loaded map.
            loaded: i32::from(!model_name.get(model_name.len().saturating_sub(4)..)
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case(b".slv"))),
            model_type: 0,
            unknown_114: 0,
            bounds_min: [0.0; 3],
            bounds_max: [0.0; 3],
            radius: 0.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn placeholder_levels_are_not_reported_loaded() {
        for name in [&b"Enter.slv"[..], &b"ENTER.SLV"[..]] {
            assert_eq!(ModelRecord32::new(0, 0, name).unwrap().loaded, 0);
        }
        assert_eq!(ModelRecord32::new(0, 0, b"DeskLogo.smd").unwrap().loaded, 1);
    }

    #[test]
    fn registry_layouts_are_pe32() {
        assert_eq!(offset_of!(TextureRegistry32, items), 4);
        assert_eq!(size_of::<TextureRegistry32>(), 4 + 4096 * 4);
        assert_eq!(size_of::<EffectorArrayHeader32>(), 12);
        assert_eq!(offset_of!(EffectorArrayHeader32, capacity), 8);
        assert_eq!(size_of::<TextureRecord32>(), 0xe4);
        assert_eq!(offset_of!(TextureRecord32, gl_handle), 0xb4);
        assert_eq!(offset_of!(TextureRecord32, alpha_address), 0xe0);
        assert_eq!(size_of::<EffectorRecord32>(), 0x130);
        assert_eq!(offset_of!(EffectorRecord32, render_sort_key), 0x04);
        assert_eq!(offset_of!(EffectorRecord32, flags), 0x08);
        assert_eq!(offset_of!(EffectorRecord32, cull_mode), 0x10);
        assert_eq!(offset_of!(EffectorRecord32, sort_order), 0x18);
        assert_eq!(offset_of!(EffectorRecord32, index), 0x1c);
        assert_eq!(offset_of!(EffectorRecord32, media_type), 0x20);
        assert_eq!(offset_of!(EffectorRecord32, name), 0x24);
        assert_eq!(offset_of!(EffectorRecord32, lightmap_selector), 0x68);
        assert_eq!(size_of::<ModelRecord32>(), 0x134);
        assert_eq!(offset_of!(ModelRecord32, registry_index), 0x104);
    }

    #[test]
    fn builds_bounded_texture_record() {
        let record = TextureRecord32::from_source(b"Interface/iface", 3, 42, 256, 256, 3, 0x4007, 123).unwrap();
        assert_eq!(record.index, 3);
        assert_eq!(&record.normalized_name[..15], b"Interface\\iface");
        assert_eq!(&record.short_name[..5], b"iface");
        assert_eq!(record.flags, 0x4007);
        assert!(TextureRecord32::from_source(b"Interface/iface", 0, 0, 1, 1, 3, 0x4007, 123).is_err());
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
