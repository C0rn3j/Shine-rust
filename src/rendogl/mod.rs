//! Experimental renderer replacement. No renderer object or vtable exists yet.
//!
//! The engine's loader is intercepted before it can load a renderer DLL.
//! Keep the failure explicit until the factory, initialization and ownership
//! contracts are understood well enough to return a usable object.

pub mod texture;
pub mod font;
pub mod factory;
pub mod registry;
pub mod gl_state;
pub mod fog;
pub mod quad;
pub mod packed_state;
pub mod resource;
pub mod frame;
pub mod fan;
pub mod effector;
pub mod smd;
pub mod sma;
pub mod sms_animation;
pub mod fire;
pub mod slv;
pub mod slv_runtime;
pub mod slv_geometry;
pub mod skeleton;
pub mod lightmap;

/// PE32 renderer object prefix, based on the original factory and a captured
/// loader result. This is not a complete engine-compatible renderer.
#[repr(C)]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RendererPrefix32 {
    pub vtable_address: u32,
    pub video_width: i32,
    pub video_height: i32,
}

/// Indicates that the renderer scaffold cannot yet construct a renderer.
pub fn renderer_available() -> bool {
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn scaffold_does_not_claim_to_render() {
        assert!(!super::renderer_available());
    }

    #[test]
    fn renderer_prefix_matches_pe32_offsets() {
        assert_eq!(std::mem::size_of::<super::RendererPrefix32>(), 12);
        assert_eq!(std::mem::offset_of!(super::RendererPrefix32, vtable_address), 0);
        assert_eq!(std::mem::offset_of!(super::RendererPrefix32, video_width), 4);
        assert_eq!(std::mem::offset_of!(super::RendererPrefix32, video_height), 8);
    }
}
