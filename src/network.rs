//! Portable networking policy for the eventual engine rewrite.
//!
//! This is not yet connected to the original DLL or a network transport.

/// Default replacement for the legacy master hostname.
///
/// TODO: Make this configurable once network configuration and its lifetime
/// are implemented; do not make a hardcoded hostname the permanent interface.
pub const DEFAULT_MASTER_HOST: &str = "htt.rys.rs";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewritten_master_default() {
        assert_eq!(DEFAULT_MASTER_HOST, "htt.rys.rs");
    }
}
