//! Platform timer, CPU probe, localization, profile loading, fast-sqrt, and command-line helpers.

use std::io;
use std::path::PathBuf;
use crate::engine::startup::{self, Config};
use super::StartupError;

/// Compute seconds per timestamp-counter tick using the original low-word
/// wrapping subtraction. Invalid measurements fail instead of dividing by zero.
pub fn seconds_per_tick(start: u32, end: u32, elapsed_seconds: f64) -> Option<f64> {
    let ticks = end.wrapping_sub(start);
    if ticks == 0 || !elapsed_seconds.is_finite() || elapsed_seconds <= 0.0 {
        return None;
    }
    let result = elapsed_seconds / f64::from(ticks);
    (result.is_finite() && result > 0.0).then_some(result)
}

/// Approximate the original 100 ms calibration with Rust's monotonic clock.
/// This retains a value in the native scaffold, not the DLL's global.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub fn calibrate_timer() -> Result<f64, StartupError> {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::{__cpuid, _rdtsc};
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::{__cpuid, _rdtsc};
    if __cpuid(0).eax < 1 || __cpuid(1).edx & (1 << 4) == 0 {
        return Err(StartupError::TimerCalibrationUnavailable);
    }
    let clock = std::time::Instant::now();
    // RDTSC availability was checked above; the native scaffold runs on x86.
    let start = unsafe { _rdtsc() } as u32;
    std::thread::sleep(std::time::Duration::from_millis(100));
    let end = unsafe { _rdtsc() } as u32;
    seconds_per_tick(start, end, clock.elapsed().as_secs_f64())
        .ok_or(StartupError::TimerCalibrationUnavailable)
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub fn calibrate_timer() -> Result<f64, StartupError> {
    // Non-x86 targets have no RDTSC; use monotonic nanoseconds via console_counter().
    Ok(1e-9)
}

/// CPU signature and feature bits used by the original legacy detector.
#[derive(Debug, PartialEq, Eq)]
pub struct CpuFeatures {
    pub signature: u32,
    pub flags: u32,
}

pub fn decode_cpu_features(eax: u32, edx: u32) -> CpuFeatures {
    CpuFeatures {
        signature: eax & 0x3fff,
        flags: if edx & (1 << 23) != 0 { 2 } else { 0 }
            | if edx & (1 << 25) != 0 { 8 } else { 0 },
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub fn probe_cpu_features() -> Result<CpuFeatures, StartupError> {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::__cpuid;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::__cpuid;
    // The original also assumes CPUID is available; leaf availability is
    // checked here so an unsupported leaf is never interpreted as leaf 1.
    if __cpuid(0).eax < 1 { return Err(StartupError::CpuProbeUnavailable); }
    let leaf = __cpuid(1);
    Ok(decode_cpu_features(leaf.eax, leaf.edx))
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub fn probe_cpu_features() -> Result<CpuFeatures, StartupError> {
    // Non-x86 targets have no CPUID and do not use x86 MMX/SSE paths in ShineNative.
    Ok(CpuFeatures { signature: 0, flags: 0 })
}

/// Native-owned model of the observed constructor state. The original creates
/// a Windows log window and publishes a vtable; neither is represented here.
#[derive(Debug, PartialEq, Eq)]
pub struct NativeApp {
    pub working_directory: PathBuf,
    pub cleared_app_fields: [u32; 5],
}

pub fn construct_app(working_directory: io::Result<PathBuf>) -> Result<NativeApp, StartupError> {
    let working_directory = working_directory.map_err(|error| StartupError::WorkingDirectoryFailed(error.kind()))?;
    Ok(NativeApp { working_directory, cleared_app_fields: [0; 5] })
}

/// Owned state for the first, deliberately partial app-initializer operations.
#[derive(Debug, PartialEq, Eq)]
pub struct AppInitialization {
    pub arguments: Vec<Vec<u8>>,
    pub package_path: Vec<u8>,
}

/// Models the original initializer's argument-global reassignment and the
/// package-registration call, whose target is a return-zero stub in this DLL.
/// No archive is opened and the original logging window is not implemented.
pub fn begin_app_initialization(original_args: &[Vec<u8>]) -> AppInitialization {
    let mut arguments = vec![Vec::new()];
    arguments.extend(original_args.iter().take(49).cloned());
    AppInitialization { arguments, package_path: b"../Data/Shine.spk".to_vec() }
}

/// Owned candidate for the conventional MSVCRT 32-bit rand sequence.
/// It does not seed the host CRT or model per-thread CRT state.
#[derive(Debug, PartialEq, Eq)]
pub struct MsvcrtRandom {
    state: u32,
}

impl MsvcrtRandom {
    pub fn seeded(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next_value(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(214013).wrapping_add(2531011);
        (self.state >> 16) & 0x7fff
    }
}

/// Owned subset of the name table. The on-disk static array begins with
/// ID 0 "None" (flags 1) and the next entry's name is empty.
#[derive(Debug, PartialEq, Eq)]
pub struct NameEntry {
    pub name: Vec<u8>,
    pub flags: u32,
}

#[derive(Debug)]
pub struct NameTable {
    pub entries: Vec<NameEntry>,
}

impl Default for NameTable {
    fn default() -> Self {
        Self { entries: vec![NameEntry { name: b"None".to_vec(), flags: 1 }] }
    }
}

impl NameTable {
    /// Modes: 0 lookup only, 1 insert, 2 insert with flag 1. IDs are stable
    /// until removal; removal and the DLL's free-ID reuse are not modeled.
    pub fn find_or_add(&mut self, name: &[u8], mode: u8) -> Result<u32, StartupError> {
        if name.is_empty() || name.len() >= 64 || !name.is_ascii() || name.contains(&0) || mode > 2 {
            return Err(StartupError::UnsupportedName(name.to_vec()));
        }
        if let Some(index) = self.entries.iter().position(|entry| entry.name.eq_ignore_ascii_case(name)) {
            return Ok(index as u32);
        }
        if mode == 0 {
            return Ok(0);
        }
        if self.entries.len() >= 65536 {
            return Err(StartupError::UnsupportedName(name.to_vec()));
        }
        let id = self.entries.len() as u32;
        self.entries.push(NameEntry { name: name.to_vec(), flags: u32::from(mode == 2) });
        Ok(id)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Localization {
    pub language: Vec<u8>,
    pub values: Vec<Option<Vec<u8>>>,
}

/// Load the supported text subset and store selected strings by interned ID.
/// Missing files use the scaffold's empty-config policy. MSVCRT's locale-
/// dependent comparison of differing non-ASCII duplicates is not modeled.
pub fn initialize_localization(
    profile: &Config,
    input: Result<&[u8], io::ErrorKind>,
    names: &mut NameTable,
) -> Result<Localization, StartupError> {
    let bytes = match input {
        Ok(bytes) => bytes,
        Err(io::ErrorKind::NotFound) => &[],
        Err(kind) => return Err(StartupError::LocalizationReadFailed(kind)),
    };
    let strings = Config::parse_text(bytes).map_err(StartupError::UnsupportedLocalizationLine)?;
    let language = profile.get(b"Engine", b"Language").unwrap_or(b"English");
    let mut result = Localization { language: language.to_vec(), values: Vec::new() };
    for (key, value) in strings.entries(language) {
        let id = names.find_or_add(key, 1)? as usize;
        if result.values.len() <= id {
            result.values.resize_with(id + 1, || None);
        }
        let slot = &mut result.values[id];
        if let Some(previous) = slot {
            if previous.as_slice() == value {
                continue;
            }
            if !previous.is_ascii() || !value.is_ascii() {
                return Err(StartupError::UnsupportedLocalizationComparison(key.to_vec()));
            }
            if previous.eq_ignore_ascii_case(value) {
                continue;
            }
        }
        *slot = Some(value.to_vec());
    }
    Ok(result)
}

#[cfg(windows)]
pub(super) fn startup_clock() -> u32 {
    #[link(name = "winmm")]
    unsafe extern "system" { fn timeGetTime() -> u32; }
    unsafe { timeGetTime() }
}

#[cfg(not(windows))]
pub(super) fn startup_clock() -> u32 {
    // Portable fallback, not an emulation of Windows' uptime-based clock.
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default().as_millis() as u32
}

/// Model ShineRun's byte-oriented splitting of WinMain's command line.
pub fn split_winmain_command_line(command: &[u8]) -> Vec<Vec<u8>> {
    let mut buffer = command.to_vec();
    let offsets = startup::split_command_line(&mut buffer);
    offsets.into_iter().map(|offset| buffer[offset..].iter().copied()
        .take_while(|&byte| byte != 0).collect()).collect()
}

/// Model the copied argument list and -safe expansion, retaining owned bytes.
/// The returned list includes the engine's empty argv[0].
pub fn initialize_arguments(args: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut result = vec![Vec::new()];
    result.extend(args.iter().take(49).cloned());
    let refs = result.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let extra = startup::safe_options(&refs);
    result.extend(extra.iter().map(|arg| arg.to_vec()));
    result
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

/// Owned fresh-state subset of the [Users] table, indexed by interned name ID.
pub fn load_profile_list(
    input: Result<&[u8], io::ErrorKind>,
    names: &mut NameTable,
) -> Result<Vec<Option<Vec<u8>>>, StartupError> {
    let bytes = match input {
        Ok(bytes) => bytes,
        Err(io::ErrorKind::NotFound) => &[],
        Err(kind) => return Err(StartupError::ProfilesReadFailed(kind)),
    };
    let config = Config::parse_text(bytes).map_err(StartupError::UnsupportedProfilesLine)?;
    let mut values: Vec<Option<Vec<u8>>> = Vec::new();
    for (key, value) in config.entries(b"Users") {
        let id = names.find_or_add(key, 1)? as usize;
        if values.len() <= id {
            values.resize_with(id + 1, || None);
        }
        let slot = &mut values[id];
        if let Some(previous) = slot {
            if previous.as_slice() == value { continue; }
            if !previous.is_ascii() || !value.is_ascii() {
                return Err(StartupError::UnsupportedProfileListComparison(key.to_vec()));
            }
            if previous.eq_ignore_ascii_case(value) { continue; }
        }
        *slot = Some(value.to_vec());
    }
    Ok(values)
}


/// Models the two `0x8000`-entry fast-sqrt mantissa lookup tables initialized near the end
/// of `CRealShineApp_mfInitialize` (`DAT_1048cc44` and `DAT_1046cc44`).
pub fn build_fast_sqrt_tables() -> (Vec<u32>, Vec<u32>) {
    let mut low = Vec::with_capacity(0x8000);
    let mut high = Vec::with_capacity(0x8000);
    for i in 0..0x8000u32 {
        let f_low = f32::from_bits((i | 0x003f_8000) << 8).sqrt();
        let f_high = f32::from_bits((i | 0x0040_0000) << 8).sqrt();
        low.push(f_low.to_bits() & 0x007f_ffff);
        high.push(f_high.to_bits() & 0x007f_ffff);
    }
    (low, high)
}



/// `strstr` against the full raw ANSI command line, including the executable.
/// The DLL recognizes only these two exact spellings, not mixed case.
pub fn raw_command_line_disables_tcp(raw: &[u8]) -> bool {
    let raw = raw.split(|&byte| byte == 0).next().unwrap_or_default();
    raw.windows(6).any(|part| part == b"-notcp" || part == b"-NOTCP")
}

#[cfg(windows)]
pub(super) fn raw_process_command_line() -> Option<Vec<u8>> {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetCommandLineA() -> *const std::ffi::c_char; }
    let ptr = unsafe { GetCommandLineA() };
    if ptr.is_null() { None } else {
        Some(unsafe { std::ffi::CStr::from_ptr(ptr) }.to_bytes().to_vec())
    }
}

#[cfg(not(windows))]
pub(super) fn raw_process_command_line() -> Option<Vec<u8>> { None }

