//! Experimental renderer replacement. No renderer object or vtable exists yet.
//!
//! The engine's loader is intercepted before it can load a renderer DLL.
//! Keep the failure explicit until the factory, initialization and ownership
//! contracts are understood well enough to return a usable object.

pub mod fire;
pub mod fog;

/// RendOGL square upload: interpolate between endpoints with 14-bit weights.
pub(crate) fn resize_square(src: &[[u8; 4]], w: usize, h: usize, side: usize) -> Vec<[u8; 4]> {
    const ONE: usize = 1 << 14;
    let span = (side - 1).max(1);
    let axis = |pos: usize, size: usize| {
        let u = pos * (size - 1);
        (u / span, u % span * ONE / span)
    };
    let mut dst = Vec::with_capacity(side * side);
    for y in 0..side {
        let (v, fy) = axis(y, h);
        for x in 0..side {
            let (u, fx) = axis(x, w);
            let base = v * w + u;
            let row = |i: usize, c: usize| {
                let next = i + usize::from(fx != 0);
                // IPL keeps six fractional bits between horizontal and vertical filtering.
                (src[i][c] as u32 * (ONE - fx) as u32 + src[next][c] as u32 * fx as u32) >> 8
            };
            dst.push(std::array::from_fn(|c| {
                let top = row(base, c) * (ONE - fy) as u32;
                let bottom = if fy == 0 { 0 } else { row(base + w, c) * fy as u32 };
                ((top + bottom) >> 20) as u8
            }));
        }
    }
    dst
}
pub mod formats;
pub mod frame;
pub mod gl_extensions;
pub mod lava;
pub mod projection;
pub mod water;

/// Default-on experimental switch: unset or exactly "1" enables it.
/// Other explicit values, including "0", disable it.
pub fn default_on_switch(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_none_or(|value| value == std::ffi::OsStr::new("1"))
}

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
    fn default_on_switch_allows_explicit_opt_out() {
        use std::ffi::OsStr;
        assert!(super::default_on_switch(None));
        assert!(super::default_on_switch(Some(OsStr::new("1"))));
        assert!(!super::default_on_switch(Some(OsStr::new("0"))));
        assert!(!super::default_on_switch(Some(OsStr::new(""))));
        assert!(!super::default_on_switch(Some(OsStr::new("unexpected"))));
    }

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
