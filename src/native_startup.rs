//! First native startup boundary, not a complete engine implementation.

use std::{fmt, io};
use crate::startup::Config;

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
    ProfilesReadFailed(io::ErrorKind),
    UnsupportedProfilesLine(usize),
    UnsupportedProfileFilename(Vec<u8>),
    ProfileReadFailed(io::ErrorKind),
    UnsupportedProfileLine(usize),
    MissingCommandLineInitialization(Vec<u8>),
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllocationFailed => write!(f, "native allocation of 0x9c bytes failed"),
            Self::ProfilesReadFailed(kind) => write!(f, "cannot read Profiles.ini: {kind:?}; no game was launched"),
            Self::UnsupportedProfilesLine(line) => write!(f, "unsupported Profiles.ini record at line {line}; no game was launched"),
            Self::UnsupportedProfileFilename(name) => write!(f, "unsupported profile filename bytes {name:02x?}; no game was launched"),
            Self::ProfileReadFailed(kind) => write!(f, "cannot read selected profile: {kind:?}; no game was launched"),
            Self::UnsupportedProfileLine(line) => write!(f, "unsupported selected profile record at line {line}; no game was launched"),
            Self::MissingCommandLineInitialization(name) => write!(f, "startup stopped at InitializeCommandLineArguments (ShineEng RVA 0x124ad0), selected profile filename bytes {name:02x?}: not implemented; no game was launched"),
        }
    }
}

/// Load the selected profile into the same restricted configuration model.
/// Only simple ASCII basenames are accepted until Windows ANSI and path
/// semantics are implemented; the DLL itself does not impose this restriction.
pub fn load_selected_profile(name: &[u8]) -> Result<Config, StartupError> {
    if name.is_empty() || !name.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')) {
        return Err(StartupError::UnsupportedProfileFilename(name.to_vec()));
    }
    let path = std::str::from_utf8(name).expect("ASCII filename");
    let contents = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(StartupError::ProfileReadFailed(error.kind())),
    };
    Config::parse_text(&contents).map_err(StartupError::UnsupportedProfileLine)
}

/// Select the second configuration filename from the supported text subset.
/// An absent file behaves as an empty configuration. Other read failures and
/// unsupported records fail closed rather than pretending to match the DLL.
pub fn select_profile(input: Result<&[u8], io::ErrorKind>) -> Result<Vec<u8>, StartupError> {
    let input = match input {
        Ok(bytes) => bytes,
        Err(io::ErrorKind::NotFound) => &[],
        Err(kind) => return Err(StartupError::ProfilesReadFailed(kind)),
    };
    let config = Config::parse_text(input).map_err(StartupError::UnsupportedProfilesLine)?;
    let mut name = config.get(b"CurProfile", b"Profile").unwrap_or(b"Shine").to_vec();
    name.extend_from_slice(b".ini");
    Ok(name)
}

/// Execute a bounded portion of RunShineEngine with native storage.
/// The zero-filled Vec is an adapter, not an emulation of the engine heap;
/// the config model is not the original object layout or complete parser.
pub fn attempt() -> Result<(), StartupError> {
    let allocate = || allocate_wrapper(0x9c, |size| {
        let mut bytes = Vec::<u8>::new();
        bytes.try_reserve_exact(size as usize).ok()?;
        bytes.resize(size as usize, 0);
        Some(bytes)
    }).ok_or(StartupError::AllocationFailed);
    let profile_storage = allocate()?;
    let profiles = std::fs::read("Profiles.ini");
    let name = select_profile(profiles.as_deref().map_err(|error| error.kind()))?;
    let _selected_storage = allocate()?;
    let _selected_profile = load_selected_profile(&name)?;
    drop(profile_storage);
    Err(StartupError::MissingCommandLineInitialization(name))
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
        assert_eq!(select_profile(Err(io::ErrorKind::NotFound)), Ok(b"Shine.ini".to_vec()));
        assert_eq!(select_profile(Ok(b"[CurProfile]\nProfile=Alice\n")), Ok(b"Alice.ini".to_vec()));
        assert_eq!(select_profile(Ok(b"[CurProfile]\nProfile=\n")), Err(StartupError::UnsupportedProfilesLine(2)));
        assert_eq!(select_profile(Err(io::ErrorKind::PermissionDenied)), Err(StartupError::ProfilesReadFailed(io::ErrorKind::PermissionDenied)));
        assert!(matches!(load_selected_profile(b"../bad.ini"), Err(StartupError::UnsupportedProfileFilename(_))));
        assert!(matches!(load_selected_profile(b"\xe9.ini"), Err(StartupError::UnsupportedProfileFilename(_))));
    }
}
