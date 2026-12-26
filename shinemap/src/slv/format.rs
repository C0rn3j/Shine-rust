//! SBSP versions share the same draw and lighting code. Like RendOGL
//! (20010150), expand texture records to the 64-byte name layout in memory.
use super::{ResourceArchive, lump, open, replace_lump, word};

pub(crate) const TEX_SIZE: usize = 104;
const OLD_SIZE: usize = 76;
const MAX_TEXTURES: usize = 32768;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    V50,
    V51,
}

impl Format {
    // CreateObjectLights: 00438470 compares bytes, while 00442060
    // calls CompareStringsIgnoreCase. Keep the first matching entity.
    pub(crate) fn light_target(self, name: &[u8]) -> std::borrow::Cow<'_, [u8]> {
        if self == Self::V51 && name.iter().any(u8::is_ascii_uppercase) {
            std::borrow::Cow::Owned(name.to_ascii_lowercase())
        } else {
            std::borrow::Cow::Borrowed(name)
        }
    }

    pub fn version(self) -> u32 {
        match self {
            Self::V50 => 50,
            Self::V51 => 51,
        }
    }

    pub(super) fn header(self) -> Vec<u8> {
        let mut bytes = b"SBSP".to_vec();
        bytes.extend(self.version().to_le_bytes());
        bytes
    }

    pub(crate) fn parse(header: &[u8]) -> Result<Self, String> {
        match header {
            b"SBSP\x32\0\0\0" => Ok(Self::V50),
            b"SBSP\x33\0\0\0" => Ok(Self::V51),
            _ => Err("expected SBSP version 50 or 51".into()),
        }
    }

    pub(super) fn read(file: &ResourceArchive<'_>) -> Result<Self, String> {
        Self::parse(&lump(file, "SHeader", 8)?)
    }

    fn stride(self) -> usize {
        match self {
            Self::V50 => OLD_SIZE,
            Self::V51 => TEX_SIZE,
        }
    }

    fn validate(self, data: &[u8]) -> Result<(), String> {
        let size = self.stride();
        if !data.len().is_multiple_of(size) || data.len() / size > MAX_TEXTURES {
            return Err(format!("invalid v{} STexInfo size", self.version()));
        }
        let end = if self == Self::V50 { 72 } else { TEX_SIZE };
        for (i, t) in data.chunks_exact(size).enumerate() {
            if !t[40..end].contains(&0) {
                return Err(format!("STexInfo {i}: unterminated material name"));
            }
        }
        Ok(())
    }

    // LIGHT updates only the value word, preserving disk names and v50
    // links. Conversion must reject links it cannot represent.
    pub(crate) fn copy_baked_values(self, disk: &mut [u8], expanded: &[u8]) {
        for (dst, src) in disk
            .chunks_exact_mut(self.stride())
            .zip(expanded.as_chunks::<TEX_SIZE>().0)
        {
            dst[36..40].copy_from_slice(&src[36..40]);
        }
    }

    pub(crate) fn expand(self, data: &[u8], converting: bool) -> Result<Vec<u8>, String> {
        self.validate(data)?;
        if self == Self::V51 {
            return Ok(data.to_vec());
        }
        let mut out = Vec::with_capacity(data.len() / OLD_SIZE * TEX_SIZE);
        for (i, t) in data.as_chunks::<OLD_SIZE>().0.iter().enumerate() {
            if converting && word(t, 72) != u32::MAX {
                return Err(format!(
                    "STexInfo {i}: v51 cannot preserve a linked texture"
                ));
            }
            out.extend(&t[..72]);
            out.extend([0; 32]);
        }
        Ok(out)
    }

    pub(super) fn narrow(data: &[u8]) -> Result<Vec<u8>, String> {
        Self::V51.validate(data)?;
        let mut out = Vec::with_capacity(data.len() / TEX_SIZE * OLD_SIZE);
        for (i, t) in data.as_chunks::<TEX_SIZE>().0.iter().enumerate() {
            if !t[40..72].contains(&0) {
                return Err(format!(
                    "STexInfo {i}: material name exceeds 31 bytes for v50; use --format 51"
                ));
            }
            if t[72..].iter().any(|&v| v != 0) {
                return Err(format!(
                    "STexInfo {i}: v50 would discard nonzero material name padding"
                ));
            }
            out.extend(&t[..72]);
            out.extend((-1i32).to_le_bytes());
        }
        Ok(out)
    }
}

/// Convert only the header and texture table. Keep unrelated SPCK payloads,
/// metadata and directory ordering, including entries unknown to ShineMap.
pub fn convert(bytes: &[u8], target: Format) -> Result<Vec<u8>, String> {
    let file = open(bytes)?;
    let source = Format::read(&file)?;
    if file
        .entries()
        .iter()
        .filter(|e| e.name.eq_ignore_ascii_case(b"STexInfo"))
        .count()
        != 1
    {
        return Err("expected exactly one STexInfo entry".into());
    }
    let data = lump(&file, "STexInfo", MAX_TEXTURES * source.stride())?;
    if source == target {
        source.validate(&data)?;
        return Ok(bytes.to_vec());
    }
    let table = match source {
        Format::V50 => source.expand(&data, true)?,
        Format::V51 => Format::narrow(&data)?,
    };
    let header = replace_lump(bytes, &file, b"SHeader", &target.header())?;
    let result = if table.is_empty() {
        header
    } else {
        replace_lump(&header, &open(&header)?, b"STexInfo", &table)?
    };
    let check = open(&result)?;
    if Format::read(&check)? != target || lump(&check, "STexInfo", table.len())? != table {
        return Err("SBSP conversion readback mismatch".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_lossy_or_malformed_tables() {
        let mut old = [0; OLD_SIZE];
        assert!(
            Format::V50
                .expand(&old, true)
                .unwrap_err()
                .contains("linked")
        );
        old[72..].fill(0xff);
        old[40..72].fill(b'x');
        assert!(Format::V50.expand(&old, true).is_err());
        let mut new = [0; TEX_SIZE];
        new[103] = 1;
        assert!(Format::narrow(&new).unwrap_err().contains("padding"));
        assert!(Format::narrow(&new[..103]).is_err());
    }
}
