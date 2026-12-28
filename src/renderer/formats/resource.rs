//! Bounded reader for the engine's SPCK version-1 resource archives.
//! Disk records are distinct from the engine's 0x60-byte runtime records.
//! This is not yet connected to the engine filesystem or renderer registry.

#[path = "../../../shared/spck.rs"]
mod spck;
pub use spck::{ResourceArchive, ResourceEntry, ResourceError, decode_lzss};

mod shader_effects;
mod textures;
mod wall_scripts;
mod world_specs;
#[cfg(test)]
mod tests;

pub use shader_effects::*;
pub(crate) use shader_effects::{
    WAVE_SINE, rotate_layer_uv, rotation_components, scroll_offset, stretch_factor, turbulent_uv,
};
pub use textures::*;
pub use wall_scripts::*;
pub use world_specs::*;
