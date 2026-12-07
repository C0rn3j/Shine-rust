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

#[cfg(test)]
mod tests {
    use super::*;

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
}
