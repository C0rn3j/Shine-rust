//! Shared SPCK v1 reader for the runtime and standalone compiler.
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub enum ResourceError {
    InvalidHeader,
    InvalidDirectory,
    InvalidName,
    InvalidPayload,
    UnsupportedCompression(u32),
    UnsupportedTextureFormat(u32),
    MissingPalette,
    InvalidCompressedData,
    UninitializedDictionary,
    OutputLimit,
}

/// Engine LZSS decoder (ShineEng 0x1014dbf0). The final 18 bytes of the DLL's
/// global dictionary are not reset between calls. Reject reads from those
/// bytes until this stream has written them, rather than depending on stale
/// state. Decode exactly the stored length and require the advertised output
/// size; malformed/truncated streams never write past a caller's allocation.
pub fn decode_lzss(input: &[u8], expected: usize, limit: usize) -> Result<Vec<u8>, ResourceError> {
    if expected > limit {
        return Err(ResourceError::OutputLimit);
    }
    let mut dictionary = [0u8; 4096];
    dictionary[..0xfee].fill(b' ');
    let mut known = [false; 4096];
    known[..0xfee].fill(true);
    let mut cursor = 0xfeeusize;
    let mut pos = 0usize;
    let mut output = Vec::new();
    output
        .try_reserve_exact(expected)
        .map_err(|_| ResourceError::OutputLimit)?;
    while pos < input.len() {
        let flags = input[pos];
        pos += 1;
        for bit in 0..8 {
            if pos == input.len() {
                break;
            }
            if flags & (1 << bit) != 0 {
                if output.len() == expected {
                    return Err(ResourceError::InvalidCompressedData);
                }
                let byte = input[pos];
                pos += 1;
                output.push(byte);
                dictionary[cursor] = byte;
                known[cursor] = true;
                cursor = (cursor + 1) & 0xfff;
            } else {
                let lo = input[pos] as usize;
                let hi = *input
                    .get(pos + 1)
                    .ok_or(ResourceError::InvalidCompressedData)? as usize;
                pos += 2;
                let index = lo | ((hi & 0xf0) << 4);
                let count = (hi & 0x0f) + 3;
                if output
                    .len()
                    .checked_add(count)
                    .filter(|&n| n <= expected)
                    .is_none()
                {
                    return Err(ResourceError::InvalidCompressedData);
                }
                for i in 0..count {
                    let source = (index + i) & 0xfff;
                    if !known[source] {
                        return Err(ResourceError::UninitializedDictionary);
                    }
                    let byte = dictionary[source];
                    output.push(byte);
                    dictionary[cursor] = byte;
                    known[cursor] = true;
                    cursor = (cursor + 1) & 0xfff;
                }
            }
        }
    }
    if output.len() != expected {
        return Err(ResourceError::InvalidCompressedData);
    }
    Ok(output)
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResourceEntry<'a> {
    pub name: &'a [u8],
    pub stored_size: u32,
    pub file_offset: u32,
    pub metadata: u32,
    pub compression: u32,
}

#[derive(Debug)]
pub struct ResourceArchive<'a> {
    bytes: &'a [u8],
    entries: Vec<ResourceEntry<'a>>,
}

pub(super) fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

impl<'a> ResourceArchive<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ResourceError> {
        if bytes.len() < 20 || &bytes[..4] != b"SPCK" || word(bytes, 4) != 1 {
            return Err(ResourceError::InvalidHeader);
        }
        let count = word(bytes, 12) as i32;
        if count <= 0 || count as usize > bytes.len() / 88 {
            return Err(ResourceError::InvalidDirectory);
        }
        let mut offset = word(bytes, 16) as i32;
        let mut visited = HashSet::new();
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(count as usize)
            .map_err(|_| ResourceError::InvalidDirectory)?;
        for _ in 0..count {
            if offset < 0 || !visited.insert(offset) {
                return Err(ResourceError::InvalidDirectory);
            }
            let start = offset as usize;
            let end = start
                .checked_add(88)
                .ok_or(ResourceError::InvalidDirectory)?;
            let record = bytes
                .get(start..end)
                .ok_or(ResourceError::InvalidDirectory)?;
            let name_end = record[..64]
                .iter()
                .position(|&b| b == 0)
                .ok_or(ResourceError::InvalidName)?;
            let size = word(record, 64);
            let payload = word(record, 68) as i32;
            if payload < 0
                || (payload as usize)
                    .checked_add(size as usize)
                    .filter(|&end| end <= bytes.len())
                    .is_none()
            {
                return Err(ResourceError::InvalidPayload);
            }
            entries.push(ResourceEntry {
                name: &record[..name_end],
                stored_size: size,
                file_offset: payload as u32,
                metadata: word(record, 80),
                compression: word(record, 84),
            });
            offset = word(record, 72) as i32;
        }
        if offset >= 0 {
            return Err(ResourceError::InvalidDirectory);
        }
        Ok(Self { bytes, entries })
    }

    pub fn entries(&self) -> &[ResourceEntry<'a>] {
        &self.entries
    }

    /// The original uses _stricmp; ASCII folding is implemented here, while
    /// locale-dependent non-ASCII case folding remains unverified.
    pub fn find(&self, name: &[u8]) -> Option<&ResourceEntry<'a>> {
        self.entries
            .iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
    }

    pub fn read_uncompressed(&self, name: &[u8]) -> Result<Option<&'a [u8]>, ResourceError> {
        let Some(entry) = self.find(name) else {
            return Ok(None);
        };
        if entry.compression != 0 {
            return Err(ResourceError::UnsupportedCompression(entry.compression));
        }
        let start = entry.file_offset as usize;
        Ok(Some(&self.bytes[start..start + entry.stored_size as usize]))
    }

    /// Return owned data for direct or LZSS-compressed entries, enforcing an
    /// explicit decoded-size cap for both paths.
    pub fn read(&self, name: &[u8], limit: usize) -> Result<Option<Vec<u8>>, ResourceError> {
        let Some(entry) = self.find(name) else {
            return Ok(None);
        };
        let start = entry.file_offset as usize;
        let stored = &self.bytes[start..start + entry.stored_size as usize];
        match entry.compression {
            0 => {
                if stored.len() > limit {
                    return Err(ResourceError::OutputLimit);
                }
                Ok(Some(stored.to_vec()))
            }
            2 => {
                if stored.len() < 4 {
                    return Err(ResourceError::InvalidCompressedData);
                }
                let decoded = word(stored, 0) as usize;
                Ok(Some(decode_lzss(&stored[4..], decoded, limit)?))
            }
            other => Err(ResourceError::UnsupportedCompression(other)),
        }
    }
}
