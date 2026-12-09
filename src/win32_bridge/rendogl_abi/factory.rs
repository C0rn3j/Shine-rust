//! PE32 factory exchange layout. Addresses are raw 32-bit values, not Rust
//! references: the lifetime and calling convention of most callbacks are unknown.

#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactoryInterface32 {
    pub allocator: u32,
    pub unknown_04: u32,
    pub system_driver: u32,
    pub filesystem: u32,
    pub unknown_10: [u32; 2],
    pub system_resource_path: u32,
    pub unknown_1c: [u32; 4],
    pub renderer_selection: u32,
    pub unknown_30: [u32; 8],
    pub resource_reload_flag: u32,
    pub unknown_54: [u32; 3],
    pub special_non_gl_mode: u32,
    pub unknown_64: [u32; 3],
    pub set_lightstyle: u32,
    pub unknown_74: [u32; 2],
    pub register_cvar: u32,
    pub unknown_80: u32,
    pub find_cvar: u32,
    pub set_cvar_string: u32,
    pub unknown_8c: [u32; 4],
    pub window_handle_out: u32,
    pub instance_ptr: u32,
    pub window_proc_ptr: u32,
    pub unknown_a8: u32,
    pub model_load_callback: u32,
    pub model_items_address: u32,
    pub model_count_address: u32,
    pub texture_registry_address: u32,
    pub unknown_bc: u32,
    pub effector_items_address: u32,
    pub effector_registry_count_address: u32,
}

/// Static descriptor passed to the engine's cdecl cvar registration callback.
/// The final four words include linked-list storage; their complete meaning
/// and unregister semantics are not yet established.
#[repr(C)]
#[derive(Default)]
pub struct CvarDescriptor32 {
    pub name: u32,
    pub default_string: u32,
    pub flags: u32,
    pub float_value: f32,
    pub integer_value: i32,
    pub current_string: u32,
    pub engine_storage: [u32; 4],
}

/// Values must point to live storage and code for the entire engine use period.
/// The caller remains responsible for ensuring the callback ABI and ownership.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublishedRegistryAddresses32 {
    pub model_load_callback: u32,
    pub model_items_address: u32,
    pub model_count_address: u32,
    pub texture_registry_address: u32,
    pub effector_items_address: u32,
    pub effector_registry_count_address: u32,
}

impl FactoryInterface32 {
    /// Publish the six factory outputs only after all addresses are supplied.
    /// This does not allocate the registries or make their pointers valid.
    pub fn publish(&mut self, addresses: PublishedRegistryAddresses32) -> Result<(), &'static str> {
        if [addresses.model_load_callback, addresses.model_items_address,
            addresses.model_count_address, addresses.texture_registry_address,
            addresses.effector_items_address, addresses.effector_registry_count_address]
            .contains(&0)
        {
            return Err("registry publication requires six non-null addresses");
        }
        self.model_load_callback = addresses.model_load_callback;
        self.model_items_address = addresses.model_items_address;
        self.model_count_address = addresses.model_count_address;
        self.texture_registry_address = addresses.texture_registry_address;
        self.effector_items_address = addresses.effector_items_address;
        self.effector_registry_count_address = addresses.effector_registry_count_address;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn layout_matches_recovered_pe32_interface() {
        assert_eq!(size_of::<FactoryInterface32>(), 0xc8);
        assert_eq!(offset_of!(FactoryInterface32, renderer_selection), 0x2c);
        assert_eq!(offset_of!(FactoryInterface32, resource_reload_flag), 0x50);
        assert_eq!(offset_of!(FactoryInterface32, register_cvar), 0x7c);
        assert_eq!(offset_of!(FactoryInterface32, window_handle_out), 0x9c);
        assert_eq!(offset_of!(FactoryInterface32, model_load_callback), 0xac);
        assert_eq!(offset_of!(FactoryInterface32, texture_registry_address), 0xb8);
        assert_eq!(offset_of!(FactoryInterface32, unknown_bc), 0xbc);
        assert_eq!(offset_of!(FactoryInterface32, effector_items_address), 0xc0);
        assert_eq!(offset_of!(FactoryInterface32, effector_registry_count_address), 0xc4);
        assert_eq!(size_of::<CvarDescriptor32>(), 0x28);
        assert_eq!(offset_of!(CvarDescriptor32, current_string), 0x14);
        assert_eq!(offset_of!(CvarDescriptor32, engine_storage), 0x18);
    }

    #[test]
    fn publication_is_atomic_on_missing_address_and_preserves_other_fields() {
        let mut interface = FactoryInterface32::default();
        interface.unknown_bc = 42;
        let mut addresses = PublishedRegistryAddresses32 {
            model_load_callback: 1, model_items_address: 2, model_count_address: 3,
            texture_registry_address: 4, effector_items_address: 5,
            effector_registry_count_address: 0,
        };
        let original = interface.clone();
        assert!(interface.publish(addresses).is_err());
        assert_eq!(interface, original);
        addresses.effector_registry_count_address = 6;
        assert!(interface.publish(addresses).is_ok());
        assert_eq!(interface.model_load_callback, 1);
        assert_eq!(interface.texture_registry_address, 4);
        assert_eq!(interface.effector_registry_count_address, 6);
        assert_eq!(interface.unknown_bc, 42);
    }
}
