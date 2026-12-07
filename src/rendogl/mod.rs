//! Experimental renderer replacement. No renderer object or vtable exists yet.
//!
//! The engine's loader is intercepted before it can load a renderer DLL.
//! Keep the failure explicit until the factory, initialization and ownership
//! contracts are understood well enough to return a usable object.

pub mod texture;
pub mod font;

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
}
