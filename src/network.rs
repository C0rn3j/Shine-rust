//! Portable networking policy for the eventual engine rewrite.
//!
//! The launcher applies the default to the loaded baseline DLL in memory.

/// Default replacement for the legacy master hostname.
///
/// TODO: Make this configurable once network configuration and its lifetime
/// are implemented; do not make a hardcoded hostname the permanent interface.
pub const DEFAULT_MASTER_HOST: &str = "htt.rys.rs";

/// Exact baseline string, including its terminator; also the replacement space.
pub const LEGACY_MASTER_HOST: &[u8; 16] = b"hiredteam.cm.ru\0";

/// Return a zero-padded replacement only when it fits the original string.
pub fn master_host_patch(host: &str) -> Option<[u8; 16]> {
    let bytes = host.as_bytes();
    if bytes.is_empty() || bytes.len() >= LEGACY_MASTER_HOST.len() || bytes.contains(&0) {
        return None;
    }
    let mut patch = [0; 16];
    patch[..bytes.len()].copy_from_slice(bytes);
    Some(patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewritten_master_default() {
        assert_eq!(DEFAULT_MASTER_HOST, "htt.rys.rs");
        assert_eq!(&master_host_patch(DEFAULT_MASTER_HOST).unwrap(), b"htt.rys.rs\0\0\0\0\0\0");
        assert!(master_host_patch("").is_none());
        assert!(master_host_patch("1234567890123456").is_none());
        assert!(master_host_patch("bad\0host").is_none());
        assert!(master_host_patch("123456789012345").is_some());
    }
}
