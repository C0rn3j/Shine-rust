//! Bounded CPU models of RendOGL BSP lightmap preparation, not GL uploads.

pub const SIDE: usize = 128;
pub const RGB_BYTES: usize = SIDE * SIDE * 3;
pub const RGBA_BYTES: usize = SIDE * SIDE * 4;

#[derive(Debug, PartialEq, Eq)]
pub enum LightmapError {
    InvalidLength,
    UnsupportedShift,
    InvalidRectangle,
}

/// Convert complete SLighting RGB maps in the ordinary (non-debug) color mode.
/// Only shifts 0..=15 are accepted to avoid the DLL's signed overflow cases.
/// Unlike the DLL's integer division of the lump length, partial maps are rejected.
pub fn convert_static_lightmaps(
    rgb: &[u8], shift: u32, swap_red_blue: bool,
) -> Result<Vec<Vec<u8>>, LightmapError> {
    if rgb.len() % RGB_BYTES != 0 { return Err(LightmapError::InvalidLength); }
    if shift > 15 { return Err(LightmapError::UnsupportedShift); }
    Ok(rgb.chunks_exact(RGB_BYTES).map(|map| {
        let mut rgba = Vec::with_capacity(RGBA_BYTES);
        for pixel in map.chunks_exact(3) {
            let mut c = [u32::from(pixel[0]) << shift, u32::from(pixel[1]) << shift,
                u32::from(pixel[2]) << shift];
            let max = *c.iter().max().unwrap();
            if max > 255 {
                for value in &mut c { *value = *value * 255 / max; }
            }
            if swap_red_blue { c.swap(0, 2); }
            rgba.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
        rgba
    }).collect())
}

/// Skyline placement used by the SLStyles lightmap atlas loader.
#[derive(Clone, Debug)]
pub struct Skyline {
    columns: [usize; SIDE],
}

impl Default for Skyline {
    fn default() -> Self { Self { columns: [0; SIDE] } }
}

impl Skyline {
    /// Strictly positive dimensions are a safety restriction, not a DLL check.
    pub fn allocate(&mut self, width: usize, height: usize) -> Option<(usize, usize)> {
        if width == 0 || height == 0 || width > SIDE || height > SIDE { return None; }
        let mut best = SIDE;
        let mut position = None;
        for x in 0..=SIDE - width {
            let mut y = 0;
            let mut fits = true;
            for &column in &self.columns[x..x + width] {
                if column >= best { fits = false; break; }
                y = y.max(column);
            }
            if fits { best = y; position = Some((x, y)); }
        }
        let (x, y) = position?;
        if y + height > SIDE { return None; }
        self.columns[x..x + width].fill(y + height);
        Some((x, y))
    }
}

/// Copy a tightly packed style RGB rectangle into a caller-owned RGBA atlas.
/// Untouched atlas pixels retain their prior contents, as in the original.
pub fn copy_style_rectangle(
    atlas: &mut [u8], x: usize, y: usize, width: usize, height: usize,
    rgb: &[u8], swap_red_blue: bool,
) -> Result<(), LightmapError> {
    if atlas.len() != RGBA_BYTES || width == 0 || height == 0 ||
        x.checked_add(width).is_none_or(|v| v > SIDE) ||
        y.checked_add(height).is_none_or(|v| v > SIDE) ||
        width.checked_mul(height).and_then(|v| v.checked_mul(3)) != Some(rgb.len()) {
        return Err(LightmapError::InvalidRectangle);
    }
    for row in 0..height {
        for col in 0..width {
            let src = (row * width + col) * 3;
            let dst = ((y + row) * SIDE + x + col) * 4;
            let (r, b) = if swap_red_blue { (rgb[src + 2], rgb[src]) }
                else { (rgb[src], rgb[src + 2]) };
            atlas[dst..dst + 4].copy_from_slice(&[r, rgb[src + 1], b, 255]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_lightmaps_scale_and_swap() {
        let mut source = vec![0; RGB_BYTES * 2];
        source[..6].copy_from_slice(&[100, 50, 25, 255, 128, 0]);
        source[RGB_BYTES..RGB_BYTES + 3].copy_from_slice(&[1, 2, 3]);
        let maps = convert_static_lightmaps(&source, 1, true).unwrap();
        assert_eq!(&maps[0][..8], &[50, 100, 200, 255, 0, 128, 255, 255]);
        assert_eq!(&maps[1][..4], &[6, 4, 2, 255]);
        assert_eq!(convert_static_lightmaps(&[1], 0, false), Err(LightmapError::InvalidLength));
        assert_eq!(convert_static_lightmaps(&[], 16, false), Err(LightmapError::UnsupportedShift));
    }

    #[test]
    fn skyline_chooses_leftmost_lowest_and_preserves_state_on_failure() {
        let mut s = Skyline::default();
        assert_eq!(s.allocate(64, 10), Some((0, 0)));
        assert_eq!(s.allocate(64, 20), Some((64, 0)));
        assert_eq!(s.allocate(64, 118), Some((0, 10)));
        assert_eq!(s.allocate(65, 109), None);
        assert_eq!(s.allocate(64, 108), Some((64, 20)));
        assert_eq!(s.allocate(1, 1), None);
        assert_eq!(s.allocate(0, 1), None);
    }

    #[test]
    fn style_copy_checks_bounds_and_preserves_other_pixels() {
        let mut atlas = vec![7; RGBA_BYTES];
        copy_style_rectangle(&mut atlas, 127, 126, 1, 2, &[1, 2, 3, 4, 5, 6], true).unwrap();
        let p = (126 * SIDE + 127) * 4;
        assert_eq!(&atlas[p..p + 4], &[3, 2, 1, 255]);
        assert_eq!(&atlas[p + SIDE * 4..p + SIDE * 4 + 4], &[6, 5, 4, 255]);
        assert_eq!(atlas[0], 7);
        let before = atlas.clone();
        assert_eq!(copy_style_rectangle(&mut atlas, 127, 127, 2, 1, &[0; 6], false), Err(LightmapError::InvalidRectangle));
        assert_eq!(atlas, before);
    }
}
