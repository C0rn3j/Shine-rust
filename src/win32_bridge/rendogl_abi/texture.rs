//! Portable texture preparation, based on the selected 32-bit RendOGL DLL.
//! Some helpers are also used by the experimental renderer scaffold.

/// Resolve the index returned by the bridge's texture loader to its published
/// record. Index zero is valid; a null record or out-of-range index is not.
pub fn published_texture(items: &[u32], index: u32) -> Option<u32> {
    items.get(index as usize).copied().filter(|&address| address != 0)
}

#[cfg(test)]
mod published_texture_tests {
    use super::published_texture;

    #[test]
    fn resolves_zero_and_rejects_missing_records() {
        let items = [0x1234, 0, 0x5678];
        assert_eq!(published_texture(&items, 0), Some(0x1234));
        assert_eq!(published_texture(&items, 1), None);
        assert_eq!(published_texture(&items, 2), Some(0x5678));
        assert_eq!(published_texture(&items, 3), None);
        assert_eq!(published_texture(&items, u32::MAX), None);
    }
}

/// Models `RoundTextureDimensionToPowerOfTwo` (RVA 0x7d1d0).
///
/// `None` represents the DLL's nonterminating round-down loop for positive
/// dimensions above 0x40000000; it is not a value returned by the DLL.
pub fn round_dimension(dimension: i32, round_down: bool) -> Option<u32> {
    if dimension <= 0 {
        return Some(0);
    }
    let dimension = dimension as u32;
    if round_down {
        if dimension > 0x4000_0000 {
            return None;
        }
        Some(1 << (31 - dimension.leading_zeros()))
    } else {
        Some(dimension.next_power_of_two())
    }
}

/// Extracts a single byte per RGBA pixel. The DLL prioritizes green, then red,
/// blue, alpha; with no selected flag it averages RGB using integer division.
/// The array input intentionally avoids the DLL's unchecked allocation and
/// width/height multiplication; those semantics are not implemented here.
pub fn extract_channel(pixels: &[[u8; 4]], flags: u32) -> Vec<u8> {
    pixels.iter().map(|p| {
        if flags & 0x1000_0000 != 0 { p[1] }
        else if flags & 0x2000_0000 != 0 { p[0] }
        else if flags & 0x4000_0000 != 0 { p[2] }
        else if flags & 0x0800_0000 != 0 { p[3] }
        else { ((u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3) as u8 }
    }).collect()
}

/// Nearest-neighbor branch of ResampleTextureRgba (0x20059300). Horizontal
/// coordinates use its 16.16 half-step; vertical coordinates use row starts.
/// The DLL writes in groups of four even for narrower rows. This version
/// deliberately writes only the requested pixels and rejects dimensions that
/// would overflow the original signed fixed-point or row arithmetic.
pub fn resample_nearest_rgba(
    source: &[[u8; 4]], source_width: usize, source_height: usize,
    width: usize, height: usize,
) -> Result<Vec<[u8; 4]>, &'static str> {
    if source_width == 0 || source_height == 0 || width == 0 || height == 0 {
        return Err("zero texture dimension");
    }
    if source_width > 0x7fff || width > i32::MAX as usize || height > i32::MAX as usize
        || source_height > i32::MAX as usize
        || (height - 1).checked_mul(source_height).filter(|&n| n <= i32::MAX as usize).is_none()
    {
        return Err("texture dimensions exceed DLL arithmetic range");
    }
    let source_len = source_width.checked_mul(source_height).ok_or("source size overflow")?;
    if source.len() != source_len { return Err("source pixel count mismatch"); }
    let output_len = width.checked_mul(height).ok_or("destination size overflow")?;
    let step = (source_width << 16) / width;
    let mut output = Vec::new();
    output.try_reserve_exact(output_len).map_err(|_| "destination allocation failed")?;
    for y in 0..height {
        let row = y * source_height / height * source_width;
        let mut x_fixed = step / 2;
        for _ in 0..width {
            let x = x_fixed >> 16;
            output.push(*source.get(row + x).ok_or("source coordinate out of range")?);
            x_fixed = x_fixed.checked_add(step).ok_or("horizontal coordinate overflow")?;
        }
    }
    Ok(output)
}

#[derive(Debug, PartialEq, Eq)]
pub struct RgbaMipLevel {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

/// Box-filter branch of UploadRgbaTextureWithMipmaps. The original stops as
/// soon as either axis reaches one, even for rectangular images. Restrict
/// input to positive powers of two so its 2x2 reads are within each row.
pub fn box_mip_chain(source: &[[u8; 4]], mut width: usize, mut height: usize)
    -> Result<Vec<RgbaMipLevel>, &'static str>
{
    if !width.is_power_of_two() || !height.is_power_of_two() {
        return Err("mipmap dimensions must be positive powers of two");
    }
    if width.checked_mul(height) != Some(source.len()) {
        return Err("source pixel count mismatch");
    }
    let mut levels = vec![RgbaMipLevel { width, height, pixels: source.to_vec() }];
    while width > 1 && height > 1 {
        let next_width = width / 2;
        let next_height = height / 2;
        let previous = &levels.last().unwrap().pixels;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(next_width * next_height).map_err(|_| "mipmap allocation failed")?;
        for y in 0..next_height {
            for x in 0..next_width {
                let i = y * 2 * width + x * 2;
                let mut pixel = [0; 4];
                for channel in 0..4 {
                    pixel[channel] = ((u32::from(previous[i][channel])
                        + u32::from(previous[i + 1][channel])
                        + u32::from(previous[i + width][channel])
                        + u32::from(previous[i + width + 1][channel])) / 4) as u8;
                }
                pixels.push(pixel);
            }
        }
        width = next_width;
        height = next_height;
        levels.push(RgbaMipLevel { width, height, pixels });
    }
    Ok(levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_and_overflow_boundaries() {
        for (n, up, down) in [
            (i32::MIN, 0, Some(0)), (-1, 0, Some(0)), (0, 0, Some(0)),
            (1, 1, Some(1)), (2, 2, Some(2)), (3, 4, Some(2)),
            (1023, 1024, Some(512)), (1024, 1024, Some(1024)),
            (0x4000_0000, 0x4000_0000, Some(0x4000_0000)),
            (0x4000_0001, 0x8000_0000, None),
            (i32::MAX, 0x8000_0000, None),
        ] {
            assert_eq!(round_dimension(n, false), Some(up));
            assert_eq!(round_dimension(n, true), down);
        }
    }

    #[test]
    fn channel_priority_and_average() {
        let pixels = [[3, 8, 11, 42], [255, 254, 253, 0]];
        for (flags, expected) in [
            (0, [7, 254]), (0x0800_0000, [42, 0]),
            (0x4000_0000, [11, 253]), (0x2000_0000, [3, 255]),
            (0x1000_0000, [8, 254]), (0x7800_0000, [8, 254]),
            (0x6800_0000, [3, 255]), (0x4800_0000, [11, 253]),
        ] {
            assert_eq!(extract_channel(&pixels, flags), expected);
        }
        assert!(extract_channel(&[], 0).is_empty());
    }

    #[test]
    fn nearest_resampling_is_bounded_and_uses_dll_coordinates() {
        let source: Vec<[u8; 4]> = (0..12).map(|n| [n, 0, 0, 255]).collect();
        let output = resample_nearest_rgba(&source, 4, 3, 3, 2).unwrap();
        assert_eq!(output.iter().map(|p| p[0]).collect::<Vec<_>>(), [0, 1, 3, 4, 5, 7]);
        assert!(resample_nearest_rgba(&source, 4, 3, 0, 2).is_err());
        assert!(resample_nearest_rgba(&source, 3, 3, 4, 4).is_err());
        assert!(resample_nearest_rgba(&source, 0x8000, 1, 4, 4).is_err());
    }

    #[test]
    fn box_mips_stop_at_first_unit_axis() {
        let source: Vec<[u8; 4]> = (0..32).map(|n| [n, 255 - n, n * 2, 255]).collect();
        let levels = box_mip_chain(&source, 8, 4).unwrap();
        assert_eq!(levels.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>(),
            [(8, 4), (4, 2), (2, 1)]);
        assert_eq!(levels[1].pixels[0], [4, 250, 9, 255]);
        assert_eq!(levels[2].pixels[0], [13, 241, 27, 255]);
        assert!(box_mip_chain(&source, 3, 4).is_err());
        assert!(box_mip_chain(&source, 8, 8).is_err());
    }
}
