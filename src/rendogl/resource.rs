//! Bounded reader for the engine's SPCK version-1 resource archives.
//! Disk records are distinct from the engine's 0x60-byte runtime records.
//! This is not yet connected to the engine filesystem or renderer registry.

use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub enum ResourceError {
    InvalidHeader,
    InvalidDirectory,
    InvalidName,
    InvalidPayload,
    UnsupportedCompression(u32),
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

fn word(bytes: &[u8], offset: usize) -> u32 {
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
        entries.try_reserve_exact(count as usize).map_err(|_| ResourceError::InvalidDirectory)?;
        for _ in 0..count {
            if offset < 0 || !visited.insert(offset) {
                return Err(ResourceError::InvalidDirectory);
            }
            let start = offset as usize;
            let end = start.checked_add(88).ok_or(ResourceError::InvalidDirectory)?;
            let record = bytes.get(start..end).ok_or(ResourceError::InvalidDirectory)?;
            let name_end = record[..64].iter().position(|&b| b == 0).ok_or(ResourceError::InvalidName)?;
            let size = word(record, 64);
            let payload = word(record, 68) as i32;
            if payload < 0 || (payload as usize).checked_add(size as usize)
                .filter(|&end| end <= bytes.len()).is_none() {
                return Err(ResourceError::InvalidPayload);
            }
            entries.push(ResourceEntry {
                name: &record[..name_end], stored_size: size, file_offset: payload as u32,
                metadata: word(record, 80), compression: word(record, 84),
            });
            offset = word(record, 72) as i32;
        }
        if offset >= 0 { return Err(ResourceError::InvalidDirectory); }
        Ok(Self { bytes, entries })
    }

    pub fn entries(&self) -> &[ResourceEntry<'a>] { &self.entries }

    /// The original uses _stricmp; ASCII folding is implemented here, while
    /// locale-dependent non-ASCII case folding remains unverified.
    pub fn find(&self, name: &[u8]) -> Option<&ResourceEntry<'a>> {
        self.entries.iter().find(|entry| entry.name.eq_ignore_ascii_case(name))
    }

    pub fn read_uncompressed(&self, name: &[u8]) -> Result<Option<&'a [u8]>, ResourceError> {
        let Some(entry) = self.find(name) else { return Ok(None); };
        if entry.compression != 0 { return Err(ResourceError::UnsupportedCompression(entry.compression)); }
        let start = entry.file_offset as usize;
        Ok(Some(&self.bytes[start..start + entry.stored_size as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive() -> Vec<u8> {
        let mut bytes = vec![0u8; 20 + 88 + 3];
        bytes[..4].copy_from_slice(b"SPCK");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&1u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&20i32.to_le_bytes());
        bytes[20..25].copy_from_slice(b"WHITE");
        bytes[84..88].copy_from_slice(&3u32.to_le_bytes());
        bytes[88..92].copy_from_slice(&108u32.to_le_bytes());
        bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
        bytes[108..].copy_from_slice(b"abc");
        bytes
    }

    #[test]
    fn reads_entries_and_rejects_malformed_archives() {
        let mut bytes = archive();
        let parsed = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(parsed.read_uncompressed(b"white"), Ok(Some(&b"abc"[..])));
        assert_eq!(parsed.read_uncompressed(b"missing"), Ok(None));
        bytes[104..108].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(ResourceArchive::parse(&bytes).unwrap().read_uncompressed(b"WHITE"),
            Err(ResourceError::UnsupportedCompression(2)));
        bytes[92..96].copy_from_slice(&20i32.to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
        bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
        bytes[88..92].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidPayload)));
        assert!(matches!(ResourceArchive::parse(&bytes[..30]), Err(ResourceError::InvalidDirectory)));
    }

    #[test]
    fn validates_linked_directory_and_returns_first_matching_name() {
        let mut bytes = vec![0u8; 20 + 88 * 2 + 2];
        bytes[..4].copy_from_slice(b"SPCK");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&2i32.to_le_bytes());
        bytes[16..20].copy_from_slice(&20i32.to_le_bytes());
        for (start, name, payload, next) in [
            (20usize, &b"Name"[..], 196u32, 108i32),
            (108usize, &b"NAME"[..], 197u32, -1i32),
        ] {
            bytes[start..start + name.len()].copy_from_slice(name);
            bytes[start + 64..start + 68].copy_from_slice(&1u32.to_le_bytes());
            bytes[start + 68..start + 72].copy_from_slice(&payload.to_le_bytes());
            bytes[start + 72..start + 76].copy_from_slice(&next.to_le_bytes());
        }
        bytes[196..].copy_from_slice(b"ab");
        let parsed = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(parsed.read_uncompressed(b"name"), Ok(Some(&b"a"[..])));
        bytes[180..184].copy_from_slice(&20i32.to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
        bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
    }

    #[test]
    fn real_common_archive_when_supplied() {
        let Some(path) = std::env::var_os("SHINE_TEST_COMMON_STX") else { return; };
        let bytes = std::fs::read(path).unwrap();
        let archive = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(archive.entries().len(), 3);
        assert_eq!(archive.read_uncompressed(b"palette").unwrap().unwrap().len(), 1024);
        assert_eq!(archive.read_uncompressed(b"white").unwrap().unwrap().len(), 4204);
        assert_eq!(archive.read_uncompressed(b"notext").unwrap().unwrap().len(), 12396);
    }
}
