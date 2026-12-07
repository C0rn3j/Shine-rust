//! First native startup boundary, not a complete engine implementation.

use std::fmt;

/// Run the native startup path with a console diagnostic on failure.
pub fn run() {
    eprintln!("Shine: experimental native {} startup (no game DLLs)", std::env::consts::OS);
    if let Err(error) = attempt() {
        eprintln!("Shine: {error}");
        std::process::exit(1);
    }
}

/// Portable model of the wrapper's zero-size check and allocator dispatch.
/// The real DLL passes a fixed label as well; allocator internals and failure
/// behavior are not established. This does not implement its Windows ABI.
pub fn allocate_wrapper<T>(size: u32, allocate: impl FnOnce(u32) -> Option<T>) -> Option<T> {
    if size == 0 { None } else { allocate(size) }
}

#[derive(Debug, PartialEq, Eq)]
pub enum StartupError {
    AllocationFailed,
    MissingProfileConstructor,
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllocationFailed => write!(f, "native allocation of 0x9c bytes failed"),
            Self::MissingProfileConstructor => write!(f, "startup stopped at ConfigFileConstructAndLoad (ShineEng RVA 0x14de40): not implemented; no game was launched"),
        }
    }
}

/// Execute the first known operation of RunShineEngine with native storage.
/// The zero-filled Vec is an adapter, not an emulation of the engine heap.
pub fn attempt() -> Result<(), StartupError> {
    let _profile_storage = allocate_wrapper(0x9c, |size| {
        let mut bytes = Vec::<u8>::new();
        bytes.try_reserve_exact(size as usize).ok()?;
        bytes.resize(size as usize, 0);
        Some(bytes)
    }).ok_or(StartupError::AllocationFailed)?;
    Err(StartupError::MissingProfileConstructor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_size_does_not_call_allocator() {
        assert_eq!(allocate_wrapper::<u8>(0, |_| panic!("called allocator")), None);
    }

    #[test]
    fn forwards_size_and_result_including_failure() {
        assert_eq!(allocate_wrapper(0x9c, |size| Some(size)), Some(0x9c));
        assert_eq!(allocate_wrapper::<u8>(1, |_| None), None);
    }

    #[test]
    fn startup_stops_at_first_unimplemented_operation() {
        assert_eq!(attempt(), Err(StartupError::MissingProfileConstructor));
    }
}
