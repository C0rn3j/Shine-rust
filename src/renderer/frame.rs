//! Selected draw-buffer and presentation decisions from the DLL's frame slots.
//! These do not implement BeginFrame/EndFrame or their engine ABI.

pub const GL_BACK_LEFT: u32 = 0x0402;
pub const GL_BACK_RIGHT: u32 = 0x0403;
pub const GL_FRONT: u32 = 0x0404;
pub const GL_BACK: u32 = 0x0405;

/// BeginOpenGLFrame at 0x2005732b: negative stereo separation selects the
/// back-left buffer, positive selects back-right, and zero uses the configured
/// front/back name. On x87 unordered comparisons (NaN), C0 is set and the
/// original takes the back-left branch. `_stricmp` locale behavior for
/// non-ASCII names is not reproduced.
pub fn draw_buffer(stereo_separation: f32, configured: &[u8]) -> u32 {
    if stereo_separation.is_nan() || stereo_separation < 0.0 {
        GL_BACK_LEFT
    } else if stereo_separation > 0.0 {
        GL_BACK_RIGHT
    } else if configured.eq_ignore_ascii_case(b"GL_FRONT") {
        GL_FRONT
    } else {
        GL_BACK
    }
}

/// EndOpenGLFrameAndSwapBuffers checks the configured name independently of
/// stereo separation. It skips the swap only for the GL_FRONT name.
pub fn should_swap(configured: &[u8]) -> bool {
    !configured.eq_ignore_ascii_case(b"GL_FRONT")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_buffer_matches_observed_branches() {
        for zero in [0.0, -0.0] {
            assert_eq!(draw_buffer(zero, b"gl_front"), GL_FRONT);
            assert_eq!(draw_buffer(zero, b"GL_BACK"), GL_BACK);
            assert_eq!(draw_buffer(zero, b"unknown"), GL_BACK);
        }
        for value in [-1.0, f32::NEG_INFINITY, f32::NAN] {
            assert_eq!(draw_buffer(value, b"GL_FRONT"), GL_BACK_LEFT);
        }
        for value in [1.0, f32::INFINITY] {
            assert_eq!(draw_buffer(value, b"GL_FRONT"), GL_BACK_RIGHT);
        }
        assert!(!should_swap(b"gl_front"));
        assert!(should_swap(b"GL_BACK"));
        assert!(should_swap(b"invalid"));
    }
}
