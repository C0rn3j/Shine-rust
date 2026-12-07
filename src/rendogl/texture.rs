//! Portable texture preparation, based on the selected 32-bit RendOGL DLL.
//! These helpers are not connected to the renderer scaffold yet.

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
}
