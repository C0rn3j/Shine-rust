//! Framing for renderer `.ofs` font metrics. Glyph semantics are unresolved.
//!
//! This is a safe parser for well-formed files, not a byte-for-byte clone of
//! the DLL's unchecked file reads or its handling of negative counts.

#[derive(Debug, PartialEq, Eq)]
pub enum FontMetricsError {
    MissingCount,
    InvalidCount(i32),
    Truncated,
}

/// Parse the four slash-separated decimal components used by the font
/// formatter's \b (byte color) and \c (0..7 color) escape sequences.
/// Other scanf %i forms and partially specified colors are not modeled.
pub fn parse_color_escape(kind: u8, value: &[u8]) -> Option<[f32; 4]> {
    let divisor = match kind {
        b'b' => 255.0,
        b'c' => 7.0,
        _ => return None,
    };
    let text = std::str::from_utf8(value).ok()?;
    let mut parts = text.split('/');
    let mut color = [0.0; 4];
    for channel in &mut color {
        *channel = parts.next()?.trim().parse::<i32>().ok()? as f32 / divisor;
    }
    if parts.next().is_some() { return None; }
    Some(color)
}

#[derive(Debug, PartialEq, Eq)]
pub struct FontMetrics {
    /// Opaque eight-byte records in file order.
    pub glyphs: Vec<[u8; 8]>,
}

impl FontMetrics {
    /// Reads the signed little-endian count and up to 255 eight-byte records.
    /// Trailing bytes are ignored, as the DLL reads only the stated records.
    pub fn parse(bytes: &[u8]) -> Result<Self, FontMetricsError> {
        let header: [u8; 4] = bytes.get(..4)
            .ok_or(FontMetricsError::MissingCount)?.try_into().unwrap();
        let count = i32::from_le_bytes(header);
        if !(0..=255).contains(&count) {
            return Err(FontMetricsError::InvalidCount(count));
        }
        let records = bytes.get(4..4 + count as usize * 8)
            .ok_or(FontMetricsError::Truncated)?;
        let glyphs = records.chunks_exact(8)
            .map(|record| record.try_into().unwrap()).collect();
        Ok(Self { glyphs })
    }

    /// Signed word read by the DLL from the first metric at byte offset 6.
    /// Empty files have no first metric; the DLL's empty-case behavior is
    /// not modeled.
    pub fn first_metric_word_6(&self) -> Option<i16> {
        self.glyphs.first().map(|glyph| i16::from_le_bytes([glyph[6], glyph[7]]))
    }
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FontGlyph32 {
    pub x: i16,
    pub y: i16,
    pub width: i16,
    pub height: i16,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FontSlot32 {
    pub slot_index: i32,
    pub name: [u8; 64],
    pub effector: u32,
    pub inv_tex_width: f32,
    pub inv_tex_height: f32,
    pub line_height: i32,
    pub glyph_spacing: i32,
    pub glyph_count: i32,
    pub space_advance: i32,
    pub glyphs: [FontGlyph32; 255],
}

impl Default for FontSlot32 {
    fn default() -> Self {
        Self {
            slot_index: 0,
            name: [0; 64],
            effector: 0,
            inv_tex_width: 0.0,
            inv_tex_height: 0.0,
            line_height: 0,
            glyph_spacing: 2,
            glyph_count: 0,
            space_advance: 4,
            glyphs: [FontGlyph32::default(); 255],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_color_escapes_include_loading_screen_shadow() {
        assert_eq!(parse_color_escape(b'b', b"0/0/0/185"),
            Some([0.0, 0.0, 0.0, 185.0 / 255.0]));
        assert_eq!(parse_color_escape(b'c', b"7/0/3/7"),
            Some([1.0, 0.0, 3.0 / 7.0, 1.0]));
        assert_eq!(parse_color_escape(b'b', b"0/0/0"), None);
        assert_eq!(parse_color_escape(b'x', b"0/0/0/0"), None);
    }

    #[test]
    fn reads_records_and_signed_first_word() {
        let bytes = [2, 0, 0, 0, 1, 2, 3, 4, 5, 6, 0xfe, 0xff,
                     9, 8, 7, 6, 5, 4, 3, 2, 99];
        let font = FontMetrics::parse(&bytes).unwrap();
        assert_eq!(font.glyphs, vec![[1, 2, 3, 4, 5, 6, 254, 255],
                                     [9, 8, 7, 6, 5, 4, 3, 2]]);
        assert_eq!(font.first_metric_word_6(), Some(-2));
    }

    #[test]
    fn validates_count_and_length() {
        assert_eq!(FontMetrics::parse(&[]), Err(FontMetricsError::MissingCount));
        assert_eq!(FontMetrics::parse(&(-1i32).to_le_bytes()), Err(FontMetricsError::InvalidCount(-1)));
        assert_eq!(FontMetrics::parse(&256i32.to_le_bytes()), Err(FontMetricsError::InvalidCount(256)));
        assert_eq!(FontMetrics::parse(&[1, 0, 0, 0, 1]), Err(FontMetricsError::Truncated));
        assert_eq!(FontMetrics::parse(&[0; 4]).unwrap().first_metric_word_6(), None);
        let mut max = 255i32.to_le_bytes().to_vec();
        max.resize(4 + 255 * 8, 0);
        assert_eq!(FontMetrics::parse(&max).unwrap().glyphs.len(), 255);
    }

    #[test]
    fn font_slot_layout_matches_pe32() {
        assert_eq!(std::mem::size_of::<FontGlyph32>(), 8);
        assert_eq!(std::mem::size_of::<FontSlot32>(), 0x858);
        assert_eq!(std::mem::offset_of!(FontSlot32, effector), 0x44);
        assert_eq!(std::mem::offset_of!(FontSlot32, glyph_count), 0x58);
        assert_eq!(std::mem::offset_of!(FontSlot32, glyphs), 0x60);
    }
}
