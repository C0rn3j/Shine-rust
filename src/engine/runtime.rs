//! First native startup boundary, not a complete engine implementation.

use std::{fmt, io, path::PathBuf};
use crate::engine::startup::{self, Config};

/// Run the native startup path with a console diagnostic on failure.
pub fn run() {
    eprintln!("Shine: experimental native {} startup (no game DLLs)", std::env::consts::OS);
    // Native executables use the host's already-parsed arguments. The
    // DLL-backed Windows launcher supplies WinMain's raw bytes separately.
    let args = std::env::args_os().skip(1)
        .map(|arg| arg.to_string_lossy().as_bytes().to_vec()).collect::<Vec<_>>();
    if let Err(error) = attempt(&args) {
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
    AllocationFailed(u32),
    ProfilesReadFailed(io::ErrorKind),
    UnsupportedProfilesLine(usize),
    UnsupportedProfileFilename(Vec<u8>),
    ProfileReadFailed(io::ErrorKind),
    UnsupportedProfileLine(usize),
    WorkingDirectoryFailed(io::ErrorKind),
    CpuProbeUnavailable,
    TimerCalibrationUnavailable,
    UnsupportedVideoValue(Vec<u8>),
    MissingHelpHandler,
    MissingInputBinding(Vec<u8>),
    UnsupportedName(Vec<u8>),
    LocalizationReadFailed(io::ErrorKind),
    UnsupportedLocalizationLine(usize),
    UnsupportedLocalizationComparison(Vec<u8>),
    UnsupportedProfileListComparison(Vec<u8>),
    UnsupportedRegisteredValue(Vec<u8>),
    UnsupportedConsoleValue(Vec<u8>),
    UnsupportedConsoleTimer,
    UnsupportedGameVariable(Vec<u8>),
    ConflictingServerOptions,
    UnsupportedServerCount(Vec<u8>),
    UnsupportedNetworkVariable(Vec<u8>),
    UnsupportedNetworkTimer,
    UnsupportedNetworkCapacity(usize),
    MissingNetworkMode { profile: Vec<u8>, dedicated: bool },
    MissingGameProtocol { profile: Vec<u8>, dedicated: bool },
    MissingClientInitialization { profile: Vec<u8> },
    MissingSystemDevices { profile: Vec<u8>, dedicated: bool },
    MissingMainLoop { profile: Vec<u8>, dedicated: bool },
    MissingNativeWindowOrGame { profile: Vec<u8>, dedicated: bool },
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllocationFailed(size) => write!(f, "native allocation of {size:#x} bytes failed"),
            Self::ProfilesReadFailed(kind) => write!(f, "cannot read Profiles.ini: {kind:?}; no game was launched"),
            Self::UnsupportedProfilesLine(line) => write!(f, "unsupported Profiles.ini record at line {line}; no game was launched"),
            Self::UnsupportedProfileFilename(name) => write!(f, "unsupported profile filename bytes {name:02x?}; no game was launched"),
            Self::ProfileReadFailed(kind) => write!(f, "cannot read selected profile: {kind:?}; no game was launched"),
            Self::UnsupportedProfileLine(line) => write!(f, "unsupported selected profile record at line {line}; no game was launched"),
            Self::WorkingDirectoryFailed(kind) => write!(f, "cannot capture startup working directory: {kind:?}; no game was launched"),
            Self::CpuProbeUnavailable => write!(f, "CPUID leaf 1 unavailable; no game was launched"),
            Self::TimerCalibrationUnavailable => write!(f, "timestamp-counter calibration unavailable or invalid; no game was launched"),
            Self::UnsupportedVideoValue(value) => write!(f, "unsupported video console value {value:02x?}; no game was launched"),
            Self::MissingHelpHandler => write!(f, "startup stopped at -help logging and cleanup (ShineEng RVA 0x147fe0): not implemented; no game was launched"),
            Self::MissingInputBinding(key) => write!(f, "startup stopped at input binding callback (ShineEng RVA 0x147310), key bytes {key:02x?}: not implemented; no game was launched"),
            Self::UnsupportedName(name) => write!(f, "unsupported name-table entry {name:02x?}; no game was launched"),
            Self::LocalizationReadFailed(kind) => write!(f, "cannot read Strings.ini: {kind:?}; no game was launched"),
            Self::UnsupportedLocalizationLine(line) => write!(f, "unsupported Strings.ini record at line {line}; no game was launched"),
            Self::UnsupportedLocalizationComparison(key) => write!(f, "unsupported non-ASCII localization replacement comparison for key {key:02x?}; no game was launched"),
            Self::UnsupportedProfileListComparison(key) => write!(f, "unsupported non-ASCII profile-list replacement comparison for key {key:02x?}; no game was launched"),
            Self::UnsupportedRegisteredValue(value) => write!(f, "unsupported registered console value {value:02x?}; no game was launched"),
            Self::UnsupportedConsoleValue(key) => write!(f, "unsupported console configuration value for {key:02x?}; no game was launched"),
            Self::UnsupportedConsoleTimer => write!(f, "unsupported console timestamp conversion; no game was launched"),
            Self::UnsupportedGameVariable(name) => write!(f, "unsupported game console variable value for {name:02x?}; no game was launched"),
            Self::ConflictingServerOptions => write!(f, "startup stopped at conflicting -dedicated and -listen error handler; no game was launched"),
            Self::UnsupportedServerCount(value) => write!(f, "unsupported server client count {value:02x?}; no game was launched"),
            Self::UnsupportedNetworkVariable(name) => write!(f, "unsupported network console variable value for {name:02x?}; no game was launched"),
            Self::UnsupportedNetworkTimer => write!(f, "unsupported network timestamp conversion; no game was launched"),
            Self::UnsupportedNetworkCapacity(count) => write!(f, "unsupported network connection capacity {count}; no game was launched"),
            Self::MissingNetworkMode { profile, dedicated } => write!(f, "startup stopped at network mode selection (ShineEng RVA 0x3bec), profile bytes {profile:02x?}, dedicated={dedicated}: not implemented; no game was launched"),
            Self::MissingGameProtocol { profile, dedicated } => write!(f, "startup stopped at game protocol and rule initialization (ShineEng RVA 0x530f0), profile bytes {profile:02x?}, dedicated={dedicated}: not implemented; no game was launched"),
            Self::MissingClientInitialization { profile } => write!(f, "startup stopped at client initialization (ShineEng RVA 0x1a080), profile bytes {profile:02x?}: not implemented; no game was launched"),
            Self::MissingSystemDevices { profile, dedicated } => write!(f, "startup stopped at system device opening (ShineEng RVA 0x13c280), profile bytes {profile:02x?}, dedicated={dedicated}: not implemented; no game was launched"),
            Self::MissingMainLoop { profile, dedicated } => write!(f, "startup stopped at main loop (ShineEng RVA 0x130fc0), profile bytes {profile:02x?}, dedicated={dedicated}: not implemented; no game was launched"),
            Self::MissingNativeWindowOrGame { profile, dedicated } => write!(f, "startup completed engine init, stopped before native window/renderer and game runtime (ShineEng RVA 0x466a0), profile bytes {profile:02x?}, dedicated={dedicated}: not wired; no game was launched"),
        }
    }
}

const VIDEO_VARIABLES: [&[u8]; 10] = [
    b"vid_FullScreen", b"vid_ColorDepth", b"vid_AlphaDepth", b"vid_ZDepth",
    b"vid_StencilDepth", b"vid_Gamma", b"vid_XPos", b"vid_YPos",
    b"vid_Width", b"vid_Height",
];
const VIDEO_DEFAULTS: [&[u8]; 10] = [
    b"0", b"16", b"8", b"16", b"4", b"1.2", b"0", b"0", b"640", b"480",
];
const VIDEO_FLAGS: [u32; 10] = [0, 0, 0x20, 0x20, 0x20, 0, 0, 0, 0, 0];

/// Owned startup-only registry; not the DLL's linked list or public ABI.
#[derive(Debug, PartialEq)]
pub struct VideoVariable {
    pub name: Vec<u8>,
    pub value: Vec<u8>,
    pub numeric: f32,
    pub integer: i32,
    pub flags: u32,
}

#[derive(Default, Debug)]
pub struct VideoRegistry {
    pub variables: Vec<VideoVariable>,
}

impl VideoRegistry {
    pub fn register(&mut self, profile: &Config, name: &[u8]) -> Result<(), StartupError> {
        let index = VIDEO_VARIABLES.iter().position(|candidate| *candidate == name)
            .ok_or_else(|| StartupError::UnsupportedVideoValue(name.to_vec()))?;
        if self.variables.iter().any(|variable| variable.name.eq_ignore_ascii_case(name)) {
            return Err(StartupError::UnsupportedVideoValue(name.to_vec()));
        }
        let override_value = profile.get(b"Screen", &name[4..]);
        let input = override_value.unwrap_or(VIDEO_DEFAULTS[index]);
        let value: &[u8] = if override_value.is_some() && [b"yes".as_slice(), b"true", b"on"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
            b"1"
        } else if override_value.is_some() && [b"no".as_slice(), b"false", b"off"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
            b"0"
        } else {
            input
        };
        // Restrict input to simple decimal strings. The DLL's parser also
        // accepts hex, character literals and partial/multiple-dot numbers.
        let digits = value.strip_prefix(b"-").unwrap_or(value);
        if digits.is_empty() || !digits.iter().any(u8::is_ascii_digit)
            || digits.iter().filter(|&&b| b == b'.').count() > 1
            || !digits.iter().all(|b| b.is_ascii_digit() || *b == b'.')
            || digits.len() > 8 {
            return Err(StartupError::UnsupportedVideoValue(input.to_vec()));
        }
        let numeric = std::str::from_utf8(value).ok().and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= -2_147_483_648.0 && *v < 2_147_483_648.0)
            .ok_or_else(|| StartupError::UnsupportedVideoValue(input.to_vec()))?;
        self.variables.push(VideoVariable {
            name: name.to_vec(), value: value.to_vec(), numeric, integer: numeric as i32,
            flags: VIDEO_FLAGS[index] | 2 | u32::from(override_value.is_some()),
        });
        Ok(())
    }
}
const DIRECTORY_DEFAULTS: [(&[u8], &[u8]); 16] = [
    (b"SavePath", b"../Data/Save"), (b"CachePath", b"../Data/Cache"),
    (b"SystemPath", b"../Data/System"), (b"MapsPath", b"../Data/Maps"),
    (b"ModelsPath", b"../Data/Models"), (b"TexturesPath", b"../Data/Textures"),
    (b"SoundsPath", b"../Data/Sounds"), (b"MusicPath", b"../Data/Music"),
    (b"ScriptsPath", b"../Data/Scripts"), (b"BotMapsPath", b"../Data/BotMaps"),
    (b"DemosPath", b"../Data/Demos"), (b"EffectorsPath", b"../Data/Effectors"),
    (b"HWEffectorsPath", b"../Data/HWEffectors"), (b"TerrainsPath", b"../Data/Terrains"),
    (b"VideoPath", b"../Data/Video"), (b"CDPath", b"D:"),
];

/// Callback sequencing model. The injected registry must actually implement
/// registration; a failure stops before any directory values are collected.
/// Owned values deliberately avoid the DLL's unchecked fixed-buffer copies.
pub fn system_startup_config<E>(
    profile: &Config,
    mut register: impl FnMut(&[u8]) -> Result<(), E>,
) -> Result<Vec<(Vec<u8>, Vec<u8>)>, E> {
    for variable in VIDEO_VARIABLES {
        register(variable)?;
    }
    Ok(DIRECTORY_DEFAULTS.iter().map(|(key, default)| {
        (key.to_vec(), profile.get(b"Directories", key).unwrap_or(default).to_vec())
    }).collect())
}

/// Model the app's +0x50 argument callback, dispatched from index 1 using the
/// original initializer's argument list. Help performs stateful cleanup in the
/// DLL and is therefore a boundary, not a no-op in this model.
pub fn dispatch_startup_arguments(arguments: &[Vec<u8>]) -> Result<(), StartupError> {
    for argument in arguments.iter().skip(1) {
        if argument.eq_ignore_ascii_case(b"-help") {
            return Err(StartupError::MissingHelpHandler);
        }
    }
    Ok(())
}

/// Owned value for the [Engine] RenderDevice lookup after argument dispatch.
pub fn startup_render_device(profile: &Config) -> Vec<u8> {
    profile.get(b"Engine", b"RenderDevice").unwrap_or(b"auto").to_vec()
}

const INPUT_KEY_NAMES: &[(&[u8], i32)] = &[
    (b"esc", 27), (b"leftarrow", 1002), (b"rightarrow", 1003), (b"uparrow", 1000),
    (b"downarrow", 1001), (b"space", 32), (b"tab", 9), (b"enter", 10),
    (b"backspace", 8), (b"pgup", 1004), (b"pgdn", 1005), (b"home", 1006),
    (b"end", 1007), (b"ins", 1008), (b"del", 1009), (b"alt", 1011),
    (b"ctrl", 1010), (b"shift", 1012), (b"f1", 1013), (b"f2", 1014),
    (b"f3", 1015), (b"f4", 1016), (b"f5", 1017), (b"f6", 1018),
    (b"f7", 1019), (b"f8", 1020), (b"f9", 1021), (b"f10", 1022),
    (b"f11", 1023), (b"f12", 1024), (b"mousex", 1025), (b"mousey", 1026),
    (b"mousebutl", 1027), (b"mousebutm", 1028), (b"mousebutr", 1029),
    (b"mousewheelup", 1033), (b"mousewheeldown", 1034),
    (b"pistolfire", 1031), (b"pistolselect", 1032), (b"pause", 1030),
    (b"joybut0", 1040), (b"joybut1", 1041), (b"joybut2", 1042), (b"joybut3", 1043),
    (b"joybut4", 1044), (b"joybut5", 1045), (b"joybut6", 1046), (b"joybut7", 1047),
    (b"joybut8", 1048), (b"joybut9", 1049), (b"joybut10", 1050), (b"joybut11", 1051),
    (b"joybut12", 1052), (b"joybut13", 1053), (b"joybut14", 1054), (b"joybut15", 1055),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputBinding {
    pub key_code: i32,
    pub modifier_mask: u32,
    pub key_name: Vec<u8>,
    pub command: Vec<u8>,
}

/// Native-owned approximation of the input constructor's cleared state and `[Input]` bindings.
/// The real object's PE32 vtable and allocator are not represented.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct InputState {
    pub fields: [u32; 2],
    pub binding_states: Vec<u32>,
    pub bindings: Vec<InputBinding>,
}

impl InputState {
    pub fn clear(&mut self) {
        self.fields = [0; 2];
        self.binding_states.fill(0);
        self.bindings.clear();
    }
}

fn parse_input_binding(raw_key: &[u8], raw_value: &[u8]) -> Option<InputBinding> {
    let key_lower = raw_key.to_ascii_lowercase();
    let mut modifier_mask = 0u32;
    let mut base_key = key_lower.as_slice();
    if let Some(pos) = key_lower.iter().rposition(|&b| b == b'_') {
        for part in key_lower[..pos].split(|&b| b == b'_') {
            match part {
                b"shift" => modifier_mask |= 1,
                b"ctrl" => modifier_mask |= 2,
                b"alt" => modifier_mask |= 4,
                _ => {}
            }
        }
        base_key = &key_lower[pos + 1..];
    }
    let key_code = if base_key.len() == 1 {
        i32::from(base_key[0] as i8)
    } else {
        INPUT_KEY_NAMES.iter()
            .find(|(name, _)| *name == base_key)
            .map(|(_, code)| *code)?
    };
    let mut command = raw_value.to_ascii_lowercase();
    if let Some(paren) = command.iter().position(|&b| b == b'(') {
        command.truncate(paren);
    }
    Some(InputBinding {
        key_code,
        modifier_mask,
        key_name: base_key.to_vec(),
        command,
    })
}

/// Models `InitializeInputSubsystem` (`0x1478a0`), `LoadInputBindingsFromConfig` (`0x147880`),
/// and the key-binding callback (`0x147310`).
pub fn initialize_input(profile: &Config, state: &mut InputState) -> Result<(), StartupError> {
    state.clear();
    // SPI_jnmInit is a no-op in this DLL.
    for (key, value) in profile.entries(b"Input") {
        if let Some(binding) = parse_input_binding(key, value) {
            state.bindings.push(binding);
        }
    }
    Ok(())
}

pub fn startup_input_device(profile: &Config) -> Vec<u8> {
    profile.get(b"Engine", b"InputDevice").unwrap_or(b"auto").to_vec()
}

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
fn startup_clock() -> u32 {
    #[link(name = "winmm")]
    unsafe extern "system" { fn timeGetTime() -> u32; }
    unsafe { timeGetTime() }
}

#[cfg(not(windows))]
fn startup_clock() -> u32 {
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

/// Startup metadata only: RVAs identify original callbacks, not callable pointers.
#[derive(Debug, PartialEq)]
pub struct CommandCallbacks {
    pub endian_flag: u32,
    pub callback_rvas: [u32; 6],
    pub registered: VideoVariable,
    pub command_name: &'static [u8],
    pub command_handler_rva: u32,
}

/// Fresh-state candidate for the little-endian PE32 initializer.
pub fn initialize_command_callbacks(profile: &Config) -> Result<CommandCallbacks, StartupError> {
    let override_value = profile.get(b"Host", b"registered");
    let input = override_value.unwrap_or(b"0");
    let value: &[u8] = if override_value.is_some() && [b"yes".as_slice(), b"true", b"on"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
        b"1"
    } else if override_value.is_some() && [b"no".as_slice(), b"false", b"off"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
        b"0"
    } else {
        input
    };
    let digits = value.strip_prefix(b"-").unwrap_or(value);
    if digits.is_empty() || digits.len() > 8 || !digits.iter().any(u8::is_ascii_digit)
        || digits.iter().filter(|&&b| b == b'.').count() > 1
        || !digits.iter().all(|b| b.is_ascii_digit() || *b == b'.') {
        return Err(StartupError::UnsupportedRegisteredValue(input.to_vec()));
    }
    let numeric = std::str::from_utf8(value).ok().and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= -2_147_483_648.0 && *v < 2_147_483_648.0)
        .ok_or_else(|| StartupError::UnsupportedRegisteredValue(input.to_vec()))?;
    Ok(CommandCallbacks {
        endian_flag: 0,
        callback_rvas: [0x124860, 0x124880, 0x124890, 0x1248d0, 0x1248e0, 0x124910],
        registered: VideoVariable {
            name: b"registered".to_vec(), value: value.to_vec(), numeric,
            integer: numeric as i32, flags: 2 | u32::from(override_value.is_some()),
        },
        command_name: b"path",
        command_handler_rva: 0x41f0,
    })
}

/// Owned buffers and settings initialized before the console's first interface call.
#[derive(Debug, PartialEq)]
pub struct ConsoleState {
    pub message_lines: Vec<[u8; 512]>,
    pub lines: Vec<[u8; 512]>,
    pub history: Vec<[u8; 512]>,
    pub input: [u8; 512],
    pub history_input: [u8; 512],
    pub type_bg: i32,
    pub foreground: [f32; 3],
    pub background: [f32; 3],
    pub game_string_delay: f32,
    pub game_strings: i32,
    pub font: i32,
    pub selection: i32,
    pub input_limit: usize,
}

pub fn initialize_console_prefix(profile: &Config) -> Result<ConsoleState, StartupError> {
    fn text<'a>(profile: &'a Config, key: &[u8], default: &'a [u8]) -> &'a [u8] {
        profile.get(b"Console", key).unwrap_or(default)
    }
    fn integer(profile: &Config, key: &[u8], default: i32) -> Result<i32, StartupError> {
        match profile.get(b"Console", key) {
            None => Ok(default),
            Some(value) => std::str::from_utf8(value).ok()
                .and_then(|v| v.parse::<i32>().ok())
                .ok_or_else(|| StartupError::UnsupportedConsoleValue(key.to_vec())),
        }
    }
    fn number(value: &[u8], key: &[u8]) -> Result<f32, StartupError> {
        std::str::from_utf8(value).ok().and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(|| StartupError::UnsupportedConsoleValue(key.to_vec()))
    }
    fn color(profile: &Config, key: &[u8], default: &[u8]) -> Result<[f32; 3], StartupError> {
        let parts = text(profile, key, default).split(|b| b.is_ascii_whitespace())
            .filter(|part| !part.is_empty()).collect::<Vec<_>>();
        if parts.len() != 3 { return Err(StartupError::UnsupportedConsoleValue(key.to_vec())); }
        Ok([number(parts[0], key)?, number(parts[1], key)?, number(parts[2], key)?])
    }
    let message_max = integer(profile, b"LineMessageMax", 32)?;
    let history = integer(profile, b"LinesHistory", 64)?;
    let type_bg = integer(profile, b"TypeBG", 1)?;
    let foreground = color(profile, b"ForeColor", b"1 1 1")?;
    let background = color(profile, b"BackColor", b"0.1 0.1 0.1")?;
    let font = text(profile, b"Font", b"auto");
    let delay = number(text(profile, b"GameStringDelay", b"5"), b"GameStringDelay")?;
    let game_strings = integer(profile, b"GameStrings", 5)?;
    if !font.eq_ignore_ascii_case(b"auto") {
        return Err(StartupError::UnsupportedConsoleValue(b"Font".to_vec()));
    }
    let max_lines = integer(profile, b"MaxLines", 128)?;
    let message_lines = if message_max < 1 { 1 } else if max_lines <= message_max { max_lines.wrapping_sub(1) } else { message_max };
    // Avoid the DLL's negative/overflowing allocation sizes and cap owned memory.
    if !(1..=4096).contains(&max_lines) || !(0..=4096).contains(&history)
        || !(0..=4096).contains(&message_lines) {
        return Err(StartupError::UnsupportedConsoleValue(b"buffer counts".to_vec()));
    }
    Ok(ConsoleState {
        message_lines: vec![[0; 512]; message_lines as usize],
        lines: vec![[0; 512]; max_lines as usize],
        history: vec![[0; 512]; history as usize],
        input: [0; 512], history_input: [0; 512], type_bg, foreground, background,
        game_string_delay: delay, game_strings, font: -1, selection: -1, input_limit: 511,
    })
}

#[derive(Debug, PartialEq)]
pub struct ConsoleFinish {
    pub timestamps_ms: [i32; 2],
    pub variables: Vec<VideoVariable>,
    pub predict_mode_two: bool,
}

/// Approximation of the app vtable's RDTSC-to-milliseconds conversion.
/// Restrict the result to positive i32 range; x87 rounding is not emulated.
pub fn console_timestamp(counter: u64, seconds_per_tick: f64) -> Result<i32, StartupError> {
    let ms = counter as f64 * seconds_per_tick * 1000.0;
    if !seconds_per_tick.is_finite() || seconds_per_tick <= 0.0 || !ms.is_finite()
        || !(0.0..2_147_483_648.0).contains(&ms) {
        return Err(StartupError::UnsupportedConsoleTimer);
    }
    Ok(ms.trunc() as i32)
}

pub fn finish_console(profile: &Config, timestamps_ms: [i32; 2]) -> Result<ConsoleFinish, StartupError> {
    let mut variables = Vec::new();
    for (name, key, default) in [
        (b"con_predict".as_slice(), b"predict".as_slice(), b"2".as_slice()),
        (b"con_ScreenStatFont", b"ScreenStatFont", b"0"),
        (b"con_Enable", b"Enable", b"0"),
    ] {
        let configured = profile.get(b"Console", key);
        let input = configured.unwrap_or(default);
        let value: &[u8] = if configured.is_some() && [b"yes".as_slice(), b"true", b"on"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
            b"1"
        } else if configured.is_some() && [b"no".as_slice(), b"false", b"off"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
            b"0"
        } else { input };
        let digits = value.strip_prefix(b"-").unwrap_or(value);
        if digits.is_empty() || digits.len() > 8 || !digits.iter().any(u8::is_ascii_digit)
            || digits.iter().filter(|&&b| b == b'.').count() > 1
            || !digits.iter().all(|b| b.is_ascii_digit() || *b == b'.') {
            return Err(StartupError::UnsupportedConsoleValue(name.to_vec()));
        }
        let numeric = std::str::from_utf8(value).ok().and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= -2_147_483_648.0 && *v < 2_147_483_648.0)
            .ok_or_else(|| StartupError::UnsupportedConsoleValue(name.to_vec()))?;
        variables.push(VideoVariable { name: name.to_vec(), value: value.to_vec(), numeric,
            integer: numeric as i32, flags: 2 | u32::from(configured.is_some()) });
    }
    let predict_mode_two = variables[0].numeric == 2.0;
    Ok(ConsoleFinish { timestamps_ms, variables, predict_mode_two })
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn console_counter() -> u64 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::_rdtsc;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::_rdtsc;
    unsafe { _rdtsc() }
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn console_counter() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

#[derive(Debug, PartialEq, Eq)]
pub struct CommandEntry {
    pub name: &'static [u8],
    pub handler_rva: u32,
}

/// Fresh startup command buffer and prepend-ordered registration metadata.
/// The byte buffer is zero-filled for Rust ownership; the DLL's allocator
/// contents are unspecified, and only the logical used length is initialized.
#[derive(Debug, PartialEq, Eq)]
pub struct CommandSystem {
    pub buffer: Vec<u8>,
    pub used: usize,
    pub bit_offset: u32,
    pub commands: Vec<CommandEntry>,
}

pub fn initialize_command_system(callbacks: &CommandCallbacks) -> CommandSystem {
    let mut commands = vec![CommandEntry {
        name: callbacks.command_name,
        handler_rva: callbacks.command_handler_rva,
    }];
    for (name, handler_rva) in [
        (b"ParseCommandLine".as_slice(), 0x123d80),
        (b"exec".as_slice(), 0x123fa0),
        (b"echo".as_slice(), 0x124060),
        (b"alias".as_slice(), 0x124130),
        (b"cmd".as_slice(), 0x1247b0),
        (b"wait".as_slice(), 0x123b50),
    ] {
        commands.insert(0, CommandEntry { name, handler_rva });
    }
    CommandSystem { buffer: vec![0; 0x2000], used: 0, bit_offset: 0, commands }
}

// Name/handler pairs in call order from RegisterGameCommands (10144900).
const GAME_COMMANDS: &[(&[u8], u32)] = &[
    (b"status", 0x13e300), (b"quit", 0x13e470), (b"god", 0x13e520),
    (b"notarget", 0x13e4a0), (b"fly", 0x13e5c0), (b"lev", 0x13ec50),
    (b"mapsloop", 0x13ead0), (b"nextmap", 0x13e930), (b"restart", 0x13eee0),
    (b"changelevel", 0x13efb0), (b"connect", 0x13f0c0), (b"disconnect", 0x13f160),
    (b"reconnect", 0x13f0a0), (b"name", 0x13f1c0), (b"noclip", 0x13e8b0),
    (b"version", 0x13f390), (b"say", 0x13f7d0), (b"say_team", 0x13f840),
    (b"message", 0x13f7e0), (b"teammessage", 0x13f800), (b"joinmenu", 0x13f810),
    (b"botcommand", 0x13f820), (b"taunt", 0x13f830), (b"tell", 0x13f850),
    (b"color", 0x13fa90), (b"kill", 0x13fca0), (b"pause", 0x13fcf0),
    (b"spawn", 0x13fe40), (b"begin", 0x1402c0), (b"prespawn", 0x13fdd0),
    (b"kick", 0x140390), (b"ping", 0x13e630), (b"getscore", 0x13e6b0),
    (b"load", 0x41f0), (b"save", 0x41f0), (b"give", 0x140540),
    (b"drop", 0x1407d0), (b"bind", 0x140840), (b"unbind", 0x140af0),
    (b"isbinded", 0x1409f0), (b"startdemos", 0x140be0), (b"demos", 0x140cc0),
    (b"stopdemo", 0x140cf0), (b"statmem", 0x140d10), (b"dir", 0x140d30),
    (b"Togglemenu", 0x140d20), (b"score", 0x141250), (b"weapprev", 0x141420),
    (b"weapnext", 0x141560), (b"weapon", 0x141380), (b"zoomon", 0x141690),
    (b"zoomoff", 0x1416e0), (b"getmasterdata", 0x141730), (b"stopmasterdata", 0x141770),
    (b"screenshot", 0x141790), (b"build_all_rmaps", 0x141e70), (b"buildrmap", 0x141b40),
    (b"loadrmap", 0x141fe0), (b"savermap", 0x142130), (b"RecalcJumpPads", 0x1423f0),
    (b"ClearMGMFrames", 0x142420), (b"bot", 0x1424a0), (b"bornbot", 0x142f50),
    (b"removebot", 0x143a90), (b"ai_botsdump", 0x143d80), (b"observer", 0x144040),
    (b"usemedipack", 0x1440f0), (b"vr_ResetTrackers", 0x144140), (b"setteam", 0x1440a0),
    (b"savegame", 0x1442e0), (b"loadgame", 0x1445b0), (b"ClearCache", 0x144880),
    (b"PlayIntro", 0x1448c0), (b"aviplay", 0x19c30),
];

/// Fresh-state registration; handlers remain non-callable original RVAs.
pub fn register_game_commands(system: &mut CommandSystem) {
    for &(name, handler_rva) in GAME_COMMANDS {
        system.commands.insert(0, CommandEntry { name, handler_rva });
    }
}

const GAME_VARIABLES: &[(&[u8], &[u8], u32)] = &[
    (b"maxFPS", b"90", 0), (b"Rate", b"3000", 8), (b"Snaps", b"20", 8),
    (b"FilterTime", b"0", 0), (b"ShowActivate", b"0", 0), (b"ShowTrace", b"0", 0),
    (b"Log", b"0", 0), (b"FragLimit", b"0", 4), (b"CaptureLimit", b"0", 4),
    (b"TimeLimit", b"0", 4), (b"TeamPlay", b"0", 0), (b"NoExit", b"0", 0),
    (b"Skill", b"1", 0), (b"PointsOfVictory", b"100", 4), (b"Developer", b"0", 0),
    (b"fpu_precision", b"1", 0), (b"Pausable", b"1", 0), (b"temp1", b"0", 0),
    (b"write_orgs", b"0", 0), (b"Intro_played", b"0", 0),
];

/// Fresh-state registry subset; only simple decimal or boolean overrides.
pub fn register_game_variables(profile: &Config) -> Result<Vec<VideoVariable>, StartupError> {
    register_numeric_variables(profile, b"Host", GAME_VARIABLES, false)
}

fn register_numeric_variables(profile: &Config, section: &[u8], definitions: &[(&[u8], &[u8], u32)], network: bool) -> Result<Vec<VideoVariable>, StartupError> {
    let mut variables = Vec::new();
    for &(name, default, flags) in definitions {
        let key = if network { &name[4..] } else { name };
        let configured = profile.get(section, key);
        let unsupported = || if network { StartupError::UnsupportedNetworkVariable(name.to_vec()) } else { StartupError::UnsupportedGameVariable(name.to_vec()) };
        let input = configured.unwrap_or(default);
        let value: &[u8] = if configured.is_some() && [b"yes".as_slice(), b"true", b"on"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
            b"1"
        } else if configured.is_some() && [b"no".as_slice(), b"false", b"off"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
            b"0"
        } else { input };
        let digits = value.strip_prefix(b"-").unwrap_or(value);
        if digits.is_empty() || digits.len() > 8 || !digits.iter().any(u8::is_ascii_digit)
            || digits.iter().filter(|&&b| b == b'.').count() > 1
            || !digits.iter().all(|b| b.is_ascii_digit() || *b == b'.') {
            return Err(unsupported());
        }
        let numeric = std::str::from_utf8(value).ok().and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= -2_147_483_648.0 && *v < 2_147_483_648.0)
            .ok_or_else(unsupported)?;
        variables.push(VideoVariable { name: name.to_vec(), value: value.to_vec(), numeric,
            integer: numeric as i32, flags: flags | 2 | u32::from(configured.is_some()) });
    }
    Ok(variables)
}

/// First two network registrations, before timestamp and connection allocation.
pub fn register_network_variables(profile: &Config) -> Result<Vec<VideoVariable>, StartupError> {
    register_numeric_variables(profile, b"Network", &[
        (b"net_showObjsEfficiency", b"0", 0),
        (b"net_crypt", b"1", 0),
    ], true)
}

#[derive(Debug, PartialEq)]
pub struct NetworkIdentityVariables {
    pub hostname: VideoVariable,
    pub publish_status: VideoVariable,
    /// The setter links the status variable into the modified list only on change.
    pub status_modified: bool,
}

/// Bounded hostname strings and numeric status registration for a fresh registry.
pub fn register_network_identity(profile: &Config, dedicated: bool) -> Result<NetworkIdentityVariables, StartupError> {
    let configured = profile.get(b"Host", b"hostname");
    let input = configured.unwrap_or(b"UNNAMED");
    let normalized: &[u8] = if configured.is_some() && [b"yes".as_slice(), b"true", b"on"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
        b"1"
    } else if configured.is_some() && [b"no".as_slice(), b"false", b"off"].iter().any(|v| input.eq_ignore_ascii_case(v)) {
        b"0"
    } else {
        if input.is_empty() || input.len() > 63 || !input[0].is_ascii_alphabetic()
            || !input.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b' ' | b'_' | b'-')) {
            return Err(StartupError::UnsupportedNetworkVariable(b"hostname".to_vec()));
        }
        input
    };
    let hostname_number = if normalized == b"1" { 1.0 } else { 0.0 };
    let hostname = VideoVariable { name: b"hostname".to_vec(), value: normalized.to_vec(),
        numeric: hostname_number, integer: hostname_number as i32, flags: 2 | u32::from(configured.is_some()) };
    let mut publish_status = register_numeric_variables(profile, b"Network",
        &[(b"net_publishmystatus", b"1", 0x888)], true)?.remove(0);
    let status_modified = dedicated && publish_status.value != b"1.000000";
    if dedicated {
        publish_status.value = b"1.000000".to_vec();
        publish_status.numeric = 1.0;
        publish_status.integer = 1;
    }
    Ok(NetworkIdentityVariables { hostname, publish_status, status_modified })
}

#[derive(Debug, PartialEq, Eq)]
pub struct NetworkInlineBuffer {
    pub header_offset: u32,
    pub data_offset: u32,
    pub data: Vec<u8>,
    /// Header is cleared apart from the data pointer and capacity.
    pub capacity: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum NetworkModePreparation {
    /// The zero-mode path clears four inline buffers, then calls a return stub.
    Offline { buffers: Vec<NetworkInlineBuffer> },
    /// Registration attempts precede the unrecovered transport initialization.
    Transport { registration_attempts: Vec<CommandEntry> },
}

#[derive(Debug, PartialEq, Eq)]
pub struct OnlineNetworkSetup {
    pub registration_attempts: Vec<CommandEntry>,
    pub driver_command: CommandEntry,
    pub nolan: bool,
    pub udp_port: Option<u16>,
}

fn parse_c_atoi_prefix(bytes: &[u8]) -> i32 {
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let negative = match bytes.get(i) {
        Some(b'-') => { i += 1; true }
        Some(b'+') => { i += 1; false }
        _ => false,
    };
    let mut value: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value.wrapping_mul(10).wrapping_add(i64::from(bytes[i] - b'0'));
        i += 1;
    }
    if negative { (-value) as i32 } else { value as i32 }
}

/// Models the online branch (`0x3cb3..0x3dae`), `CSocketDriver::Init` (`0x4890`),
/// and `Winsock_Init` port selection (`0x12d500`) without opening OS sockets.
pub fn prepare_online_network(arguments: &[Vec<u8>]) -> OnlineNetworkSetup {
    let NetworkModePreparation::Transport { registration_attempts } = prepare_network_mode(true) else {
        unreachable!("prepare_network_mode(true) always returns Transport");
    };
    let refs = arguments.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let nolan = startup::find_option(&refs, b"-nolan").is_some();
    let udp_port = if nolan {
        None
    } else if let Some(index) = startup::find_option(&refs, b"-udpport") {
        if index + 1 < refs.len() {
            Some(parse_c_atoi_prefix(refs[index + 1]) as u16)
        } else {
            Some(0x720f)
        }
    } else {
        Some(0x720f)
    };
    OnlineNetworkSetup {
        registration_attempts,
        driver_command: CommandEntry { name: b"net_stats", handler_rva: 0x4670 },
        nolan,
        udp_port,
    }
}

const SERVER_VARIABLES: &[(&[u8], &[u8], f32)] = &[
    (b"sv_numplayers", b"2", 2.0),
    (b"sv_Inactivity", b"0", 0.0),
    (b"sv_NoPhysics", b"0", 0.0),
    (b"sv_weaponstay", b"0", 0.0),
    (b"sv_timeout", b"200", 200.0),
    (b"sv_maxRate", b"0", 0.0),
    (b"sv_loadtimeout", b"300", 300.0),
    (b"sv_PrecacheModels", b"1", 1.0),
];

#[derive(Debug, PartialEq)]
pub struct ServerPrefixSetup {
    pub protocol_version: f64,
    pub variables: Vec<VideoVariable>,
}

const SERVER_GAME_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"new_game_test", b"0", 0.0, 0),
    (b"sv_maxvelocity", b"2000", 2000.0, 0),
    (b"sv_gravity", b"800", 800.0, 0x204),
    (b"sv_nostep", b"0", 0.0, 0),
    (b"sv_laddercontrol", b"0.33", 0.33, 0),
    (b"sv_floor_stopvelocity", b"100", 100.0, 0),
    (b"sv_Speed", b"320", 320.0, 0),
    (b"w_sonicmaxdamage", b"20", 20.0, 0),
    (b"w_sonicinitdamageradius", b"256", 256.0, 0),
    (b"w_sonicmaxquakeamplitude", b"500", 500.0, 0),
    (b"w_sonicquakewavelength", b"256", 256.0, 0),
    (b"w_sonicquake_h_waveamplitude", b"0.8", 0.8, 0),
    (b"w_sonicpreparebuhhhtime", b"0.7", 0.7, 0),
    (b"w_sonic_gamma_of_wind", b"0.95", 0.95, 0),
    (b"w_sonic_life_time", b"3", 3.0, 0),
    (b"w_sonicmaxwindspeed", b"2000", 2000.0, 0),
    (b"w_sonicmaxshockwavedamage", b"150", 150.0, 0),
    (b"w_sonicdamagecloudradius", b"160", 160.0, 0),
    (b"w_soniccloudmaxdamage", b"50", 50.0, 0),
    (b"w_ssonic_speed", b"500", 500.0, 0),
    (b"w_volume_buhh_write_debud_tga", b"0", 0.0, 0),
    (b"w_sonic_shot_size", b"20", 20.0, 0),
    (b"w_max_lead_dist", b"1800", 1800.0, 0),
    (b"w_lead_dist_factor", b"2", 2.0, 0),
    (b"w_run_spread", b"0", 0.0, 0),
    (b"tct_critical_piersing", b"20", 20.0, 0),
    (b"tct_piersing_damage", b"1", 1.0, 0),
    (b"tct_piersing_factor", b"0.03", 0.03, 0),
    (b"tct_medipack_power", b"100", 100.0, 0),
    (b"tct_medipack_piersing_factor", b"0.1", 0.1, 0),
    (b"tct_medipack_damage_factor", b"0.2", 0.2, 0),
    (b"tct_drop_of_blood", b"1", 1.0, 0),
    (b"tct_healthitem_in_tactical", b"0", 0.0, 0),
    (b"tct_self_radius_damage_factor", b"0.5", 0.5, 0),
    (b"tct_buhhh_kick_factor", b"0.5", 0.5, 0),
    (b"tct_knockback_factor", b"1.0", 1.0, 0),
    (b"tct_max_organ_damage", b"100", 100.0, 0),
    (b"tct_max_organ_piersing", b"100", 100.0, 0),
    (b"bot_damage_factor", b"1", 1.0, 0),
    (b"bodyque_time", b"10", 10.0, 0),
    (b"w_machinegun_damage", b"8", 8.0, 0),
    (b"w_machinegun_kick", b"8", 8.0, 0),
    (b"w_machinegun_hspread", b"350", 350.0, 0),
    (b"w_machinegun_vspread", b"350", 350.0, 0),
    (b"w_shotgun_damage", b"6", 6.0, 0),
    (b"w_shotgun_kick", b"8", 8.0, 0),
    (b"w_shotgun_nlead", b"12", 12.0, 0),
    (b"w_shotgun_hspread", b"500", 500.0, 0),
    (b"w_shotgun_vspread", b"500", 500.0, 0),
    (b"w_rifle_damage", b"65", 65.0, 0),
    (b"w_rifle_kick", b"20", 20.0, 0),
    (b"w_rifle_delay", b"2.12", 2.12, 0),
    (b"w_pistol_damage", b"8", 8.0, 0),
    (b"w_pistol_kick", b"8", 8.0, 0),
    (b"w_pistol_hspread", b"600", 600.0, 0),
    (b"w_pistol_vspread", b"600", 600.0, 0),
    (b"w_hyperblaster_damage", b"8", 8.0, 0),
    (b"w_hyperblaster_kick", b"4", 4.0, 0),
    (b"w_blaster_speed", b"1400", 1400.0, 0),
    (b"w_missile_damage", b"90", 90.0, 0),
    (b"w_missile_damage_radius", b"120", 120.0, 0),
    (b"w_missile_size", b"4", 4.0, 0),
    (b"w_missile_speed", b"950", 950.0, 0),
    (b"w_grenade_damage", b"120", 120.0, 0),
    (b"w_grenade_damage_radius", b"120", 120.0, 0),
    (b"w_grenade_size", b"8", 8.0, 0),
    (b"w_grenade_speed", b"700", 700.0, 0),
    (b"w_grenade_delay", b"2.2", 2.2, 0),
    (b"ai_create_debug_markers", b"0", 0.0, 0),
    (b"ai_write_bot_log", b"0", 0.0, 0),
    (b"ai_trace_stats", b"0", 0.0, 0),
    (b"ai_accuracy_correct", b"1", 1.0, 0),
    (b"ai_create_MGM_links", b"0", 0.0, 0),
    (b"ai_fasttrace", b"1", 1.0, 0),
    (b"ai_write_bot_errors", b"0", 0.0, 0),
    (b"ai_write_bot_output", b"0", 0.0, 0),
    (b"ai_event_logout", b"1", 1.0, 0),
    (b"ai_sentence_logout", b"1", 1.0, 0),
    (b"ai_objective_logout", b"1", 1.0, 0),
    (b"ai_ophistory", b"0", 0.0, 0),
    (b"ai_besttrace", b"1", 1.0, 0),
    (b"i_Respawn_Armor", b"20", 20.0, 0),
    (b"i_Team_Weapon", b"30", 30.0, 0),
    (b"i_Respawn_Health", b"30", 30.0, 0),
    (b"i_Respawn_Ammo", b"30", 30.0, 0),
    (b"i_Respawn_Holdable", b"60", 60.0, 0),
    (b"i_Respawn_Megalealth", b"120", 120.0, 0),
    (b"i_Respawn_MediPack", b"30", 30.0, 0),
    (b"i_Respawn_PowerUp", b"120", 120.0, 0),
    (b"i_Respawn_Weapon", b"30", 30.0, 0),
    (b"i_Respawn_RLauncher", b"10", 10.0, 0),
    (b"i_Respawn_Sonic", b"90", 90.0, 0),
    (b"sv_ambient_volume", b"0.5", 0.5, 0x10),
];

const PLAYER_PHYSICS_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"pl_jump_speed", b"300", 300.0, 0),
    (b"pl_Friction", b"6", 6.0, 4),
    (b"pl_maxspeed", b"320", 320.0, 0),
    (b"pl_maxairspeed", b"320", 320.0, 0),
    (b"pl_WaterFriction", b"1", 1.0, 4),
    (b"pl_FlightFriction", b"3", 3.0, 4),
    (b"pl_StopSpeed", b"100", 100.0, 4),
    (b"pl_DuckScale", b"0.25", 0.25, 4),
    (b"pl_SwimScale", b"0.5", 0.5, 4),
    (b"pl_WadeScale", b"0.7", 0.7, 4),
    (b"pl_maxladderspeed", b"250", 250.0, 4),
    (b"pl_maxladder_h_speed", b"50", 50.0, 4),
    (b"pl_ladder_h_deccel", b"150", 150.0, 4),
    (b"pl_Accelerate", b"10", 10.0, 4),
    (b"pl_AirAccelerate", b"2", 2.0, 4),
    (b"pl_WaterAccelerate", b"4", 4.0, 4),
    (b"pl_FlyAccelerate", b"8", 8.0, 4),
    (b"tct_min_leg_damage", b"30", 30.0, 0),
    (b"tct_max_leg_damage", b"100", 100.0, 0),
    (b"tct_min_jump_speed", b"120", 120.0, 0),
    (b"pl_smooth_move", b"1", 1.0, 4),
    (b"pl_waterjump_factor", b"0.1", 0.1, 0),
    (b"VirtuSphere", b"0", 0.0, 0),
    (b"VirtuSphere_smooth_move", b"1", 1.0, 0),
    (b"VirtuSphere_go_forward", b"0", 0.0, 0),
];

const SERVER_RULE_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"sv_GameType", b"DM", 0.0, 0x40),
    (b"sv_RuleProfile", b"Custom", 0.0, 0x40),
    (b"sv_RuleTask", b"None", 0.0, 0x40),
    (b"sv_RuleTaskNum", b"0", 0.0, 0),
    (b"sv_RuleModGame", b"Arcade", 0.0, 0x40),
    (b"sv_ScoreBlue", b"0", 0.0, 0x1244),
    (b"sv_ScoreRed", b"0", 0.0, 0x1244),
    (b"sv_DomStat", b"0", 0.0, 0x1244),
    (b"sv_DomPoints", b"0", 0.0, 0x1244),
    (b"g_allowPowerups", b"1", 1.0, 0x1000),
    (b"g_dropableItems", b"1", 1.0, 0x1000),
    (b"g_fallingDamage", b"1", 1.0, 0x1000),
    (b"g_forceRespawn", b"0", 0.0, 0x1000),
    (b"g_friendlyFire", b"1", 1.0, 0x1000),
    (b"g_sameMap", b"0", 0.0, 0x1000),
    (b"g_weaponsStay", b"0", 0.0, 0x1000),
    (b"g_usedefaultMGMsounds", b"1", 1.0, 0),
    (b"g_DefaultDoorRunSound", b"elevator/fast_platf_go.wav", 0.0, 0),
    (b"g_DefaultDoorStartSound", b"elevator/fast_platf_start.wav", 0.0, 0),
    (b"g_DefaultDoorStopSound", b"elevator/fast_platf_end.wav", 0.0, 0),
    (b"g_DefaultDoorStaiSound", b"", 0.0, 0),
    (b"g_DefaultDoorBlockSound", b"", 0.0, 0),
];

fn build_unsectioned_variables(defs: &[(&[u8], &[u8], f32, u32)]) -> Vec<VideoVariable> {
    defs.iter().map(|&(name, default, numeric, flags)| VideoVariable {
        name: name.to_vec(),
        value: default.to_vec(),
        numeric,
        integer: numeric as i32,
        flags: flags | 2,
    }).collect()
}

/// Models `RegisterGameVariableBatch_1004a740`.
pub fn register_server_game_variables() -> Vec<VideoVariable> {
    build_unsectioned_variables(SERVER_GAME_VARIABLES)
}

/// Models `RegisterVariablesOnce_1011e730`.
pub fn register_player_physics_variables() -> Vec<VideoVariable> {
    build_unsectioned_variables(PLAYER_PHYSICS_VARIABLES)
}

#[derive(Debug, PartialEq, Eq)]
pub struct ServerRuleSet {
    pub game_type: u32,
    pub script_name: &'static str,
    pub loaded: bool,
    pub sections: usize,
}

#[derive(Debug, PartialEq)]
pub struct ServerRulesSetup {
    pub variables: Vec<VideoVariable>,
    pub rule_sets: Vec<ServerRuleSet>,
}

fn count_rule_script_sections(bytes: &[u8]) -> usize {
    let text = String::from_utf8_lossy(bytes);
    text.lines().filter(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with(".ModGame") || trimmed.starts_with(".RuleProfile")
    }).count()
}

/// Models `InitializeServerRuleSets` (`0x4e8e0`) and `ServerRulesLoadScript` (`0x4f560`),
/// loading `Data/Scripts/<Rule>.scr` when present and continuing cleanly if absent.
pub fn initialize_server_rules(data_dir: &std::path::Path) -> ServerRulesSetup {
    let specs: &[(u32, &str)] = &[
        (2, "DMRules.scr"),
        (3, "CTFRules.scr"),
        (1, "SingleRules.scr"),
        (4, "TeamRules.scr"),
        (5, "CTFRules.scr"),
        (6, "CTFRules.scr"),
    ];
    let rule_sets = specs.iter().map(|&(game_type, script_name)| {
        let path = data_dir.join("Scripts").join(script_name);
        match std::fs::read(&path) {
            Ok(bytes) => ServerRuleSet {
                game_type,
                script_name,
                loaded: true,
                sections: count_rule_script_sections(&bytes),
            },
            Err(_) => ServerRuleSet {
                game_type,
                script_name,
                loaded: false,
                sections: 0,
            },
        }
    }).collect();
    ServerRulesSetup {
        variables: build_unsectioned_variables(SERVER_RULE_VARIABLES),
        rule_sets,
    }
}

#[derive(Debug, PartialEq)]
pub struct ServerStateSetup {
    pub prefix: ServerPrefixSetup,
    pub game_variables: Vec<VideoVariable>,
    pub physics_variables: Vec<VideoVariable>,
    pub rules: ServerRulesSetup,
    pub record_5c_count: usize,
    pub slot_indices: Vec<u32>,
    pub entity_slots: Vec<u32>,
}

/// Models the full `InitializeGameProtocolAndRuleState` (`0x530f0`) and
/// `ResetGameStateTables_10056f40` (`0x56f40`) startup sequence.
pub fn initialize_server_state(data_dir: &std::path::Path) -> ServerStateSetup {
    let prefix = initialize_server_prefix();
    let game_variables = register_server_game_variables();
    let physics_variables = register_player_physics_variables();
    let rules = initialize_server_rules(data_dir);
    let slot_indices = (1..=0x400u32).collect();
    let entity_slots = vec![0u32; 0x400];
    ServerStateSetup {
        prefix,
        game_variables,
        physics_variables,
        rules,
        record_5c_count: 0x400,
        slot_indices,
        entity_slots,
    }
}

/// Models `InitializeGameProtocolAndRuleState` (`0x530f0`) prefix.
pub fn initialize_server_prefix() -> ServerPrefixSetup {
    let variables = SERVER_VARIABLES.iter().map(|&(name, default, numeric)| VideoVariable {
        name: name.to_vec(),
        value: default.to_vec(),
        numeric,
        integer: numeric as i32,
        flags: 2,
    }).collect();
    ServerPrefixSetup { protocol_version: 7.0, variables }
}

const SCREEN_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"fov", b"90", 90.0, 0x1000),
    (b"viewsize", b"100", 100.0, 0x1000),
    (b"scr_showpause", b"1", 1.0, 0x1000),
    (b"scr_centertime", b"10", 10.0, 0),
    (b"scr_printspeed", b"8", 8.0, 0),
    (b"scr_drawinterface", b"1", 1.0, 0x1000),
    (b"scr_printrenderstatus", b"0", 0.0, 0),
    (b"scr_drawfps", b"0", 0.0, 0x1000),
    (b"scr_GraphVelocity", b"0", 0.0, 0),
    (b"scr_GraphFrameTime", b"0", 0.0, 0),
    (b"scr_GraphNet", b"0", 0.0, 0),
    (b"scr_GraphNetScale", b"1000", 1000.0, 0),
];

#[derive(Debug, PartialEq)]
pub struct ScreenSetup {
    pub variables: Vec<VideoVariable>,
    pub commands: Vec<CommandEntry>,
    pub initialized: u32,
    pub state: u32,
}

const CLIENT_CG_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"cg_NoMarks", b"0", 0.0, 0),
    (b"cg_MarkTime", b"200", 200.0, 0),
    (b"cg_Blood", b"1", 1.0, 0),
    (b"cg_Gibs", b"1", 1.0, 0),
    (b"cg_NoFootSteps", b"0", 0.0, 0),
    (b"cg_ErrorDecay", b"0.1", 0.1, 0),
    (b"cg_NoPredict", b"0", 0.0, 0),
    (b"cg_NoPredictItems", b"0", 0.0, 8),
    (b"cg_ShowEvents", b"0", 0.0, 0),
    (b"cg_IconItems", b"0", 0.0, 0x1000),
    (b"cg_cartridgeCaseTime", b"3.5", 3.5, 0x1000),
    (b"cg_BrassTrail", b"1", 1.0, 0x1000),
    (b"cg_SmokeTrail", b"1", 1.0, 0x1000),
    (b"cg_NoSplash", b"0", 0.0, 0x1000),
    (b"cg_NoShadows", b"0", 0.0, 0x1000),
    (b"cg_ShowInfo", b"0", 0.0, 0x1000),
    (b"cg_NoSound", b"0", 0.0, 0),
    (b"cg_NoStepSounds", b"0", 0.0, 0x1000),
];

const CLIENT_VIEW_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"v_writeavi", b"0", 0.0, 0),
    (b"v_ThirdPerson", b"0", 0.0, 0x1000),
    (b"v_ThirdPersonAngle", b"0", 0.0, 0x1000),
    (b"v_ThirdPersonRange", b"50", 50.0, 0x1000),
    (b"v_DrawGun", b"1", 1.0, 0x1000),
    (b"v_fov", b"90", 90.0, 0x1000),
    (b"v_zoomfov", b"22", 22.0, 0x1000),
    (b"v_mViewKolbasa_aphases_accel", b"0.7", 0.7, 0x1000),
    (b"v_mViewKolbasa_avel_accel", b"4.0", 4.0, 0x1000),
    (b"v_mViewKolbasa_aconst_deccel", b"0.0002", 0.0002, 0x1000),
    (b"v_mViewKolbasa_a_deccel", b"4.95", 4.95, 0x1000),
    (b"v_RunPitch", b"0.002", 0.002, 0x1000),
    (b"v_RunRoll", b"0.005", 0.005, 0x1000),
    (b"v_BobPitch", b"0.002", 0.002, 0x1000),
    (b"v_BobRoll", b"0.002", 0.002, 0x1000),
    (b"v_BobUp", b"0.005", 0.005, 0x1000),
    (b"v_Gun_X", b"0", 0.0, 0x1000),
    (b"v_Gun_Y", b"0", 0.0, 0x1000),
    (b"v_Gun_Z", b"0", 0.0, 0x1000),
];

const CLIENT_MOVEMENT_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"cl_upspeed", b"80", 80.0, 0x1000),
    (b"cl_forwardspeed", b"80", 80.0, 0x1000),
    (b"cl_backspeed", b"80", 80.0, 0x1000),
    (b"cl_sidespeed", b"100", 100.0, 0x1000),
    (b"cl_movespeedkey", b"2.0", 2.0, 0x1000),
    (b"cl_yawspeed", b"140", 140.0, 0x1000),
    (b"cl_pitchspeed", b"150", 150.0, 0x1000),
    (b"cl_anglespeedkey", b"1.5", 1.5, 0x1000),
    (b"cl_alwaysrun", b"0", 0.0, 0x1000),
];

const CLIENT_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"cl_Name", b"player", 0.0, 0x1000),
    (b"cl_Color", b"0", 0.0, 0x1000),
    (b"cl_Model", b"players/soldier", 0.0, 0x1008),
    (b"cl_Menu", b"0", 0.0, 0x1008),
    (b"cl_Console", b"0", 0.0, 0x1008),
    (b"cl_TimeNudge", b"0", 0.0, 0x1000),
    (b"cl_TimeOut", b"180", 180.0, 0x1000),
    (b"cl_ShowNet", b"0", 0.0, 0),
    (b"cl_AutoSwitch", b"0", 0.0, 0x1008),
    (b"cl_IdentityTarget", b"1", 1.0, 0x1000),
    (b"cl_CrosshaireType", b"1", 1.0, 0x1000),
    (b"cl_CrosshaireSize", b"0", 0.0, 0x1000),
    (b"cl_PacketDup", b"1", 1.0, 0),
    (b"cl_MaxPackets", b"30", 30.0, 0),
    (b"cl_Stereo_Separation", b"0", 0.0, 0),
];

#[derive(Debug, PartialEq)]
pub struct ClientSetup {
    pub buffer_capacity: usize,
    pub cg_variables: Vec<VideoVariable>,
    pub view_variables: Vec<VideoVariable>,
    pub movement_variables: Vec<VideoVariable>,
    pub client_variables: Vec<VideoVariable>,
    pub commands: Vec<CommandEntry>,
    pub initialized: u32,
}

const SOUND_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
    (b"s_NoSound", b"0", 0.0, 0),
    (b"s_NoMusic", b"0", 0.0, 0),
    (b"s_Frequency", b"22050", 22050.0, 0),
    (b"s_MusFrequency", b"22050", 22050.0, 0),
    (b"s_Bits", b"16", 16.0, 0),
    (b"s_MusBits", b"16", 16.0, 0),
    (b"s_SfxVolume", b"0.8", 0.8, 0),
    (b"s_MusVolume", b"0.8", 0.8, 0),
    (b"s_CDVolume", b"1", 1.0, 0),
    (b"s_Channels", b"32", 32.0, 0),
    (b"s_StereoMusic", b"1", 1.0, 0),
];

#[derive(Debug, PartialEq, Eq)]
pub enum AudioBackend {
    Auto,
    A3d,
    DirectSound3D,
    DirectSound,
    WaveMap,
    Unsupported(Vec<u8>),
}

#[derive(Debug, PartialEq)]
pub struct SoundConfigSetup {
    pub variables: Vec<VideoVariable>,
    pub configured_device: Vec<u8>,
    pub backend: AudioBackend,
}

/// Models `SoundRegisterConsoleVariablesOnce` (`0x470d0`) and the backend-selection
/// prefix of `SoundInitializeConfiguredBackend` (`0x47200`).
pub fn initialize_sound_config(profile: &Config) -> SoundConfigSetup {
    let variables = build_unsectioned_variables(SOUND_VARIABLES);
    let configured_device = profile
        .get(b"Engine", b"AudioDevice")
        .unwrap_or(b"auto")
        .to_vec();
    let backend = if configured_device.len() >= 4 && configured_device[..4].eq_ignore_ascii_case(b"auto") {
        AudioBackend::Auto
    } else if configured_device.len() >= 3 && configured_device[..3].eq_ignore_ascii_case(b"a3d") {
        AudioBackend::A3d
    } else if configured_device.len() >= 13 && configured_device[..13].eq_ignore_ascii_case(b"directsound3d") {
        AudioBackend::DirectSound3D
    } else if configured_device.len() >= 11 && configured_device[..11].eq_ignore_ascii_case(b"directsound") {
        AudioBackend::DirectSound
    } else if configured_device.len() >= 7 && configured_device[..7].eq_ignore_ascii_case(b"wavemap") {
        AudioBackend::WaveMap
    } else {
        AudioBackend::Unsupported(configured_device.clone())
    };
    SoundConfigSetup {
        variables,
        configured_device,
        backend,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct SystemDeviceSelection {
    pub render_device: Vec<u8>,
    pub standard_video: bool,
    pub no_mouse: bool,
    pub no_joy: bool,
}

/// Models the configuration/flag selection before opening Keyboard, 3D Render, and Mouse
/// devices at `0x13c280` (`OpenSystemDevices`).
pub fn select_system_devices(profile: &Config, arguments: &[Vec<u8>]) -> SystemDeviceSelection {
    let refs = arguments.iter().map(Vec::as_slice).collect::<Vec<_>>();
    SystemDeviceSelection {
        render_device: startup_render_device(profile),
        standard_video: startup::find_option(&refs, b"-stdvid").is_some(),
        no_mouse: startup::find_option(&refs, b"-nomouse").is_some(),
        no_joy: startup::find_option(&refs, b"-nojoy").is_some(),
    }
}

/// Models the `Intro_played` check at the end of `CRealShineApp_mfInitialize`.
pub fn select_intro_movies(profile: &Config, dedicated: bool) -> &'static [&'static str] {
    if dedicated {
        return &[];
    }
    let played = profile
        .get(b"Player", b"Intro_played")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0);
    if played == 0 {
        &["aviplay intronmg.avi full", "aviplay introhtt.avi full"]
    } else {
        &[]
    }
}

pub fn mark_intro_played_in_ini_text(raw: &[u8]) -> Vec<u8> {
    let line_ending: &[u8] = if raw.windows(2).any(|w| w == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut out = Vec::with_capacity(raw.len() + 32);
    let mut in_player = false;
    let mut saw_player = false;
    let mut replaced = false;

    for raw_line in raw.split(|&b| b == b'\n') {
        if raw_line.is_empty() && out.ends_with(line_ending) {
            continue;
        }
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        let trimmed = trim_ascii_whitespace(line);
        if trimmed.starts_with(b"[") && trimmed.ends_with(b"]") {
            if in_player && !replaced {
                out.extend_from_slice(b"Intro_played = 1");
                out.extend_from_slice(line_ending);
                replaced = true;
            }
            in_player = trimmed.eq_ignore_ascii_case(b"[Player]");
            if in_player {
                saw_player = true;
            }
            out.extend_from_slice(line);
            out.extend_from_slice(line_ending);
            continue;
        }
        if in_player {
            if let Some(eq_pos) = trimmed.iter().position(|&b| b == b'=') {
                let key = trim_ascii_whitespace(&trimmed[..eq_pos]);
                if key.eq_ignore_ascii_case(b"Intro_played") {
                    out.extend_from_slice(b"Intro_played = 1");
                    out.extend_from_slice(line_ending);
                    replaced = true;
                    continue;
                }
            }
        }
        out.extend_from_slice(line);
        out.extend_from_slice(line_ending);
    }

    if !replaced {
        if !saw_player {
            out.extend_from_slice(b"[Player]");
            out.extend_from_slice(line_ending);
        }
        out.extend_from_slice(b"Intro_played = 1");
        out.extend_from_slice(line_ending);
    }
    out
}

fn trim_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let Some((&b, rest)) = bytes.split_first() {
        if b.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&b, rest)) = bytes.split_last() {
        if b.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn mark_intro_played_in_ini(profile_name: &[u8]) {
    let Ok(path_str) = std::str::from_utf8(profile_name) else {
        return;
    };
    let path = std::path::Path::new(path_str);
    if let Ok(raw) = std::fs::read(path) {
        let updated = mark_intro_played_in_ini_text(&raw);
        let _ = std::fs::write(path, updated);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CdAudioConfig {
    pub disabled: bool,
    pub command: Option<CommandEntry>,
    pub track_count: usize,
}

/// Models `MciInitializeCdAudio` (`0x12ca90`) `-nocdaudio` check and `cd` command registration
/// without opening Win32 MCI/mixer devices.
pub fn initialize_cd_audio_config(arguments: &[Vec<u8>]) -> CdAudioConfig {
    let refs = arguments.iter().map(Vec::as_slice).collect::<Vec<_>>();
    if startup::find_option(&refs, b"-nocdaudio").is_some() {
        return CdAudioConfig {
            disabled: true,
            command: None,
            track_count: 0,
        };
    }
    CdAudioConfig {
        disabled: false,
        command: Some(CommandEntry { name: b"cd", handler_rva: 0x12ce80 }),
        track_count: 100,
    }
}

const HUD_WEAPON_ICONS: &[&str] = &[
    "iweapon\\pistol.tga",
    "iweapon\\machineGun.tga",
    "iweapon\\shotgun.tga",
    "iweapon\\glauncher.tga",
    "iweapon\\rifle.tga",
    "iweapon\\rlauncher.tga",
    "iweapon\\hyperblaster.tga",
    "iweapon\\elektra.tga",
    "iweapon\\sonic.tga",
];

const HUD_CHARACTER_ICONS: &[&str] = &[
    "interface/baster_hi.tga",
    "interface/cat_hi.tga",
    "interface/fatman_hi.tga",
    "interface/KC_301F_hi.tga",
    "interface/lr300_hi.tga",
    "interface/mario_hi.tga",
    "interface/paul_hi.tga",
    "interface/RD_600M_hi.tga",
    "interface/Rock_Ray_hi.tga",
    "interface/ron_hi.tga",
];

#[derive(Debug, PartialEq, Eq)]
pub struct HudResourcePlan {
    pub base_texture: &'static str,
    pub crosshair_outer: &'static str,
    pub crosshair_inner: &'static str,
    pub weapon_icons: &'static [&'static str],
    pub character_icons: &'static [&'static str],
    pub initialized: u32,
}

/// Models `ClientInitializeHud` (`0x1fab0`), `ClientInitializeHudResources` (`0x1fa20`),
/// `ClientLoadWeaponHudIcons` (`0x239d0`), and `CommandMenuInitializeLabelsAndIcons` (`0x24de0`).
pub fn plan_hud_resources() -> HudResourcePlan {
    HudResourcePlan {
        base_texture: "Interface/iface",
        crosshair_outer: "crosshairs/outer_ring32_1.tga",
        crosshair_inner: "crosshairs/cross.tga",
        weapon_icons: HUD_WEAPON_ICONS,
        character_icons: HUD_CHARACTER_ICONS,
        initialized: 1,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameTimer {
    pub total_time: f64,
    pub last_frame_time: f64,
    pub frame_dt: f64,
}

impl Default for FrameTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameTimer {
    pub fn new() -> Self {
        Self { total_time: 0.0, last_frame_time: 0.0, frame_dt: 0.0 }
    }

    /// Models `FUN_1013d430` (`CRealShineApp` frame-interval gate & `dt` clamp):
    /// returns `Some(clamped_dt)` if a frame should run, or `None` if throttled.
    pub fn step(
        &mut self,
        raw_dt: f64,
        dedicated: bool,
        cap_active: bool,
        max_fps: f32,
        override_fps: i32,
    ) -> Option<f64> {
        self.total_time += raw_dt;
        let min_step = if dedicated { 0.02f32 as f64 } else { 0.01f32 as f64 };
        if cap_active && (self.total_time - self.last_frame_time) < min_step {
            return None;
        }
        let mut uncapped_min = false;
        let target_fps = if override_fps != 0 {
            f64::from(override_fps)
        } else if max_fps == 0.0 {
            uncapped_min = true;
            0.0
        } else {
            f64::from(max_fps)
        };
        if !uncapped_min && (self.total_time - self.last_frame_time) < (1.0 / target_fps) {
            return None;
        }
        let mut dt = self.total_time - self.last_frame_time;
        self.last_frame_time = self.total_time;
        if dt > 0.2 {
            dt = 0.2;
        }
        if uncapped_min && dt < 0.01 {
            dt = 0.01;
        }
        self.frame_dt = dt;
        Some(dt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownStage {
    ClientClose,
    SoundClose,
    CdAudioClose,
    ServerClose,
    NetworkClose,
    ConsoleClose,
    NameClose,
    SystemDevicesClose,
}

/// Models the subsystem teardown order in `CRealShineApp::~CRealShineApp` (`0x13b7d0`).
pub fn plan_shutdown_sequence(client_enabled: bool) -> Vec<ShutdownStage> {
    let mut stages = Vec::new();
    if client_enabled {
        stages.push(ShutdownStage::ClientClose);
        stages.push(ShutdownStage::SoundClose);
        stages.push(ShutdownStage::CdAudioClose);
    }
    stages.extend_from_slice(&[
        ShutdownStage::ServerClose,
        ShutdownStage::NetworkClose,
        ShutdownStage::ConsoleClose,
        ShutdownStage::NameClose,
        ShutdownStage::SystemDevicesClose,
    ]);
    stages
}

/// Models `UpdateUiStateAfterMovie` (`0x46040`), returning `(menu_state, set_menu_called)`.
pub fn update_ui_state_after_movie(client_active: bool, game_state: u32, flag_10198dd0: bool, current_state: u32) -> (u32, bool) {
    if !client_active {
        return (1, false);
    }
    if game_state == 4 {
        return (0, false);
    }
    if !flag_10198dd0 || current_state == 3 {
        return (1, true);
    }
    (1, false)
}

/// Models `EnumerateStartupConfigEntries` (`0x13cc10`) and its callback (`0x13cb10`):
/// collects `[StartUp]` `command=...` entries with trailing newlines for command-buffer queueing.
pub fn enumerate_startup_commands(profile: &Config) -> Vec<Vec<u8>> {
    profile.entries(b"StartUp")
        .filter(|(key, _)| key.eq_ignore_ascii_case(b"command"))
        .map(|(_, value)| {
            let mut cmd = value.to_vec();
            cmd.push(b'\n');
            cmd
        })
        .collect()
}

/// Models `RegisterMapNoAreasVariable` (`0x127c00`).
pub fn register_map_noareas_variable() -> VideoVariable {
    VideoVariable {
        name: b"map_noareas".to_vec(),
        value: b"0".to_vec(),
        numeric: 0.0,
        integer: 0,
        flags: 0x1002,
    }
}

/// Models one bot definition record loaded by `UILoadBotDefinitions` (`0x2db30`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotDefinition {
    pub name: Vec<u8>,
    pub run_name: Vec<u8>,
    pub desc: Vec<u8>,
    pub picture: Vec<u8>,
    pub easy: Vec<u8>,
    pub medium: Vec<u8>,
    pub hard: Vec<u8>,
}

/// Models `UILoadBotDefinitions` (`0x2db30`), reading `bots.ini` (`[Bots] TotalBots`
/// capped at 10 `Bot%i` sections).
pub fn load_bot_definitions(bots_ini: Option<&[u8]>) -> (i32, Vec<BotDefinition>) {
    let config = bots_ini
        .and_then(|bytes| Config::parse_text(bytes).ok())
        .unwrap_or_else(|| Config::parse_text(b"").expect("empty config"));
    let total_bots = config
        .get(b"Bots", b"TotalBots")
        .map(parse_c_atoi_prefix)
        .unwrap_or(0);
    let count = total_bots.clamp(0, 10) as usize;
    let mut bots = Vec::with_capacity(count);
    for idx in 0..count {
        let section = format!("Bot{idx}");
        let section_bytes = section.as_bytes();
        bots.push(BotDefinition {
            name: config.get(section_bytes, b"Name").unwrap_or_default().to_vec(),
            run_name: config.get(section_bytes, b"RunName").unwrap_or_default().to_vec(),
            desc: config.get(section_bytes, b"Desc").unwrap_or_default().to_vec(),
            picture: config.get(section_bytes, b"Picture").unwrap_or_default().to_vec(),
            easy: config.get(section_bytes, b"Easy").unwrap_or_default().to_vec(),
            medium: config.get(section_bytes, b"Medium").unwrap_or_default().to_vec(),
            hard: config.get(section_bytes, b"Hard").unwrap_or_default().to_vec(),
        });
    }
    (total_bots, bots)
}

/// Models `UIInitializeMenuSystem` (`0x38a80`) layout constants, console receiver, and bot list.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuSystemState {
    pub initialized: bool,
    pub cs: i32,
    pub os: i32,
    pub co: i32,
    pub oo: i32,
    pub qs: i32,
    pub qo: i32,
    pub console_name: Vec<u8>,
    pub receiver_size: usize,
    pub receiver_tint: [f32; 4],
    pub total_bots: i32,
    pub bots: Vec<BotDefinition>,
}

/// Models `UIInitializeMenuSystem` (`0x38a80`): loads `Interface.ini` `[Standart]` layout
/// integers, reads `[p41] Name` (default `Comnsole`), and loads bot definitions from `bots.ini`.
pub fn initialize_menu_system(
    interface_ini: Option<&[u8]>,
    bots_ini: Option<&[u8]>,
    profile: &Config,
) -> MenuSystemState {
    let interface = interface_ini
        .map(Config::parse_text_lenient)
        .unwrap_or_else(|| Config::parse_text_lenient(b""));
    let read_std = |key: &[u8], default: i32| -> i32 {
        interface
            .get(b"Standart", key)
            .map(parse_c_atoi_prefix)
            .unwrap_or(default)
    };
    let console_name = profile
        .get(b"p41", b"Name")
        .unwrap_or(b"Comnsole")
        .to_vec();
    let (total_bots, bots) = load_bot_definitions(bots_ini);
    MenuSystemState {
        initialized: true,
        cs: read_std(b"CS", 0x3c),
        os: read_std(b"OS", 0x3c),
        co: read_std(b"CO", 0x47),
        oo: read_std(b"OO", 0x8d),
        qs: read_std(b"QS", 0x3c),
        qo: read_std(b"QO", 0x47),
        console_name,
        receiver_size: 0x688,
        receiver_tint: [1.0, 1.0, 1.0, 1.0],
        total_bots,
        bots,
    }
}

/// Models `CommandBufferExecutePending` (`0x123c80`): splits buffered commands at unquoted
/// `;` or `\n`, removes each executed prefix from `buffer`, and stops early if `handler`
/// returns `false` (matching `DAT_10348d84 != 0`).
pub fn execute_pending_commands<F>(buffer: &mut Vec<u8>, mut handler: F) -> usize
where
    F: FnMut(&[u8]) -> bool,
{
    let mut executed = 0usize;
    while !buffer.is_empty() {
        let mut in_quotes = false;
        let mut split_at = buffer.len();
        for (idx, &byte) in buffer.iter().enumerate() {
            if byte == b'"' {
                in_quotes = !in_quotes;
            }
            if (!in_quotes && byte == b';') || byte == b'\n' {
                split_at = idx;
                break;
            }
        }
        let command = buffer[..split_at].to_vec();
        if split_at == buffer.len() {
            buffer.clear();
        } else {
            buffer.drain(..=split_at);
        }
        executed += 1;
        if !handler(&command) {
            break;
        }
    }
    executed
}

/// Outcome of `execute_command_text` (`0x1245a0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandExecutionOutcome {
    Empty,
    ExecutedCommand { name: Vec<u8>, argc: usize },
    ExpandedAlias { name: Vec<u8>, body: Vec<u8> },
    UpdatedCvar { name: Vec<u8>, value: Vec<u8> },
    QueriedCvar { name: Vec<u8> },
    UnknownCommand(Vec<u8>),
}

fn tokenize_console_command(line: &[u8]) -> Vec<Vec<u8>> {
    let mut args = Vec::new();
    let mut i = 0;
    while i < line.len() {
        while i < line.len() && line[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= line.len() {
            break;
        }
        if line[i] == b'"' {
            i += 1;
            let start = i;
            while i < line.len() && line[i] != b'"' {
                i += 1;
            }
            args.push(line[start..i].to_vec());
            if i < line.len() {
                i += 1;
            }
        } else {
            let start = i;
            while i < line.len() && !line[i].is_ascii_whitespace() {
                i += 1;
            }
            args.push(line[start..i].to_vec());
        }
    }
    args
}

/// Models `CommandExecuteText` (`0x1245a0`): tokenizes `line`, checks `commands`
/// case-insensitively, then `aliases` (prepending the alias body into `command_buffer`),
/// then `cvars` (updating when an argument is supplied), or returns `UnknownCommand`.
pub fn execute_command_text(
    line: &[u8],
    commands: &[&[u8]],
    aliases: &[(&[u8], &[u8])],
    cvars: &mut [(Vec<u8>, Vec<u8>)],
    command_buffer: &mut Vec<u8>,
) -> CommandExecutionOutcome {
    let tokens = tokenize_console_command(line);
    if tokens.is_empty() {
        return CommandExecutionOutcome::Empty;
    }
    let name = &tokens[0];
    if let Some(&cmd) = commands.iter().find(|c| c.eq_ignore_ascii_case(name)) {
        return CommandExecutionOutcome::ExecutedCommand {
            name: cmd.to_vec(),
            argc: tokens.len(),
        };
    }
    if let Some(&(alias, body)) = aliases.iter().find(|(a, _)| a.eq_ignore_ascii_case(name)) {
        let mut prepended = body.to_vec();
        if !command_buffer.is_empty() {
            prepended.push(b'\n');
            prepended.extend_from_slice(command_buffer);
        }
        *command_buffer = prepended;
        return CommandExecutionOutcome::ExpandedAlias {
            name: alias.to_vec(),
            body: body.to_vec(),
        };
    }
    if let Some((cvar_name, cvar_val)) = cvars.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        if let Some(new_val) = tokens.get(1) {
            *cvar_val = new_val.clone();
            return CommandExecutionOutcome::UpdatedCvar {
                name: cvar_name.clone(),
                value: new_val.clone(),
            };
        }
        return CommandExecutionOutcome::QueriedCvar {
            name: cvar_name.clone(),
        };
    }
    CommandExecutionOutcome::UnknownCommand(name.clone())
}

/// Game mode identifier checked by `GameRulesUpdateMatchStateAndLimits` (`0x516a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    Deathmatch = 2,
    Ctf = 3,
    TeamDeathmatch = 4,
    CaptureHold = 5,
    CaptureHoldAlt = 6,
}

/// Match score and limit state tracked by `GameRulesUpdateMatchStateAndLimits` (`0x516a0`).
#[derive(Debug, Clone, PartialEq)]
pub struct MatchRulesState {
    pub mode: MatchMode,
    pub intermission_ready: bool,
    pub match_end_start_time: f32,
    pub current_time: f32,
    pub round_start_time: f32,
    pub frag_limit: i32,
    pub capture_limit: i32,
    pub hold_limit: i32,
    pub time_limit_minutes: f32,
    pub player_scores: Vec<(i16, i32)>,
    pub best_dm_score: i32,
    pub blue_score: i32,
    pub red_score: i32,
    pub frag_or_capture_limit_hit: bool,
    pub time_limit_hit: bool,
    pub intermission_started: bool,
}

impl Default for MatchRulesState {
    fn default() -> Self {
        Self {
            mode: MatchMode::Deathmatch,
            intermission_ready: false,
            match_end_start_time: 0.0,
            current_time: 0.0,
            round_start_time: 0.0,
            frag_limit: 0,
            capture_limit: 0,
            hold_limit: 0,
            time_limit_minutes: 0.0,
            player_scores: Vec::new(),
            best_dm_score: 0,
            blue_score: 0,
            red_score: 0,
            frag_or_capture_limit_hit: false,
            time_limit_hit: false,
            intermission_started: false,
        }
    }
}

/// Models `GameRulesUpdateMatchStateAndLimits` (`0x516a0`): checks delayed intermission
/// trigger (`>= 10.0s`), aggregates Deathmatch max score or Blue/Red team scores, and
/// evaluates `frag_limit`, `capture_limit`, `hold_limit`, and `time_limit_minutes * 60.0`.
pub fn update_match_state_and_limits(rules: &mut MatchRulesState, server_time: f32) {
    rules.current_time = server_time;
    if rules.intermission_ready {
        return;
    }
    if rules.match_end_start_time != 0.0 {
        if (rules.current_time - rules.match_end_start_time) >= 10.0 {
            rules.match_end_start_time = 0.0;
            rules.intermission_started = true;
        }
        return;
    }
    rules.frag_or_capture_limit_hit = false;
    rules.time_limit_hit = false;
    match rules.mode {
        MatchMode::Deathmatch => {
            let mut max_score = -99999i32;
            for &(_, score) in &rules.player_scores {
                if score > max_score {
                    max_score = score;
                }
            }
            rules.best_dm_score = max_score;
            if rules.frag_limit != 0 && max_score >= rules.frag_limit {
                rules.frag_or_capture_limit_hit = true;
            }
        }
        MatchMode::TeamDeathmatch | MatchMode::Ctf | MatchMode::CaptureHold | MatchMode::CaptureHoldAlt => {
            let mut blue = 0i32;
            let mut red = 0i32;
            for &(team, score) in &rules.player_scores {
                if team == 1 {
                    blue += score;
                } else if team == 2 {
                    red += score;
                }
            }
            rules.blue_score = blue;
            rules.red_score = red;
            let limit = match rules.mode {
                MatchMode::TeamDeathmatch => rules.frag_limit,
                MatchMode::Ctf => rules.capture_limit,
                MatchMode::CaptureHold | MatchMode::CaptureHoldAlt => rules.hold_limit,
                MatchMode::Deathmatch => 0,
            };
            if limit != 0 && (blue >= limit || red >= limit) {
                rules.frag_or_capture_limit_hit = true;
            }
        }
    }
    if rules.time_limit_minutes != 0.0
        && (server_time - rules.round_start_time) >= rules.time_limit_minutes * 60.0
    {
        rules.time_limit_hit = true;
    }
}

/// Server-side entity slot tracked by `ServerRunObjectFrame` (`0x56d80`).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerObjectEntry {
    pub active: bool,
    pub pending_destroy: bool,
    pub is_primary_owner: bool,
    pub spawn_time: f32,
    pub movetype: i32,
    pub remove_on_ttl: bool,
    pub think_count: u32,
}

/// Models `ServerRunObjectFrame` (`0x56d80`): destroys objects marked `pending_destroy`,
/// clamps `movetype = 0x20` when `server_time - spawn_time > 0.3` (destroying when
/// `remove_on_ttl` is set), and invokes `think` on surviving non-`remove_on_ttl` objects.
/// Returns `(destroyed_count, thought_count)`.
pub fn run_server_object_frame(
    objects: &mut [ServerObjectEntry],
    server_time: f32,
) -> (usize, usize) {
    let mut destroyed = 0usize;
    let mut thought = 0usize;
    for obj in objects.iter_mut() {
        if !obj.active {
            continue;
        }
        if obj.pending_destroy {
            obj.active = false;
            obj.pending_destroy = false;
            destroyed += 1;
            continue;
        }
        if !obj.is_primary_owner {
            continue;
        }
        if server_time - obj.spawn_time > 0.3f32 {
            if obj.movetype > 0x20 {
                obj.movetype = 0x20;
            }
            if obj.remove_on_ttl {
                obj.active = false;
                destroyed += 1;
                continue;
            }
        }
        if !obj.remove_on_ttl {
            obj.think_count = obj.think_count.wrapping_add(1);
            thought += 1;
        }
    }
    (destroyed, thought)
}

/// Outcome of `update_client_server_time_from_snapshots` (`0x1a2a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotTimeOutcome {
    Inactive,
    WaitingForSignon,
    EnteredGameState,
    Updated { extrapolated_warning: bool },
    InvalidSnapshotPacket,
}

/// Snapshot-time synchronization state for `ClientUpdateServerTimeFromSnapshots` (`0x1a2a0`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientSnapshotTiming {
    pub new_snapshot_received: bool,
    pub last_packet_valid: bool,
    pub last_packet_flags: u32,
    pub last_packet_server_time: f32,
    pub old_packet_server_time: f32,
    pub snapshot_server_time: f32,
    pub prev_snapshot_time: f32,
    pub server_time_delta: f32,
    pub cl_nudge: f32,
    pub real_time: f32,
    pub time_extrapolated: bool,
}

impl Default for ClientSnapshotTiming {
    fn default() -> Self {
        Self {
            new_snapshot_received: false,
            last_packet_valid: true,
            last_packet_flags: 0,
            last_packet_server_time: 0.0,
            old_packet_server_time: 0.0,
            snapshot_server_time: 0.0,
            prev_snapshot_time: 0.0,
            server_time_delta: 0.0,
            cl_nudge: 0.0,
            real_time: 0.0,
            time_extrapolated: false,
        }
    }
}

/// Models `ClientUpdateServerTimeFromSnapshots` (`0x1a2a0`): transitions `game_state` from
/// `3 -> 4` on the first non-flagged snapshot, clamps `snapshot_server_time` monotonically,
/// and flags `time_extrapolated` when `last_packet_server_time - 0.01 <= server_time_delta + client_time`.
pub fn update_client_server_time_from_snapshots(
    client_mode: i32,
    game_state: &mut i32,
    client_time: f32,
    demo_base_time: &mut f32,
    timing: &mut ClientSnapshotTiming,
) -> SnapshotTimeOutcome {
    if client_mode != 2 {
        timing.snapshot_server_time = 0.0;
        return SnapshotTimeOutcome::Inactive;
    }
    if *game_state == 3 {
        if !timing.new_snapshot_received {
            return SnapshotTimeOutcome::WaitingForSignon;
        }
        timing.new_snapshot_received = false;
        if (timing.last_packet_flags & 1) == 0 {
            *game_state = 4;
            timing.prev_snapshot_time = timing.last_packet_server_time;
            *demo_base_time = timing.last_packet_server_time;
            timing.server_time_delta = timing.last_packet_server_time - timing.real_time;
            return SnapshotTimeOutcome::EnteredGameState;
        }
        return SnapshotTimeOutcome::WaitingForSignon;
    }
    if *game_state == 4 {
        if !timing.last_packet_valid {
            return SnapshotTimeOutcome::InvalidSnapshotPacket;
        }
        timing.old_packet_server_time = timing.last_packet_server_time;
        let mut t = (timing.server_time_delta - timing.cl_nudge) + client_time;
        if t < timing.prev_snapshot_time {
            t = timing.prev_snapshot_time;
        }
        timing.snapshot_server_time = t;
        timing.prev_snapshot_time = t;
        let extrapolated_warning =
            timing.last_packet_server_time - 0.01f32 <= timing.server_time_delta + client_time;
        if extrapolated_warning {
            timing.time_extrapolated = true;
        }
        return SnapshotTimeOutcome::Updated { extrapolated_warning };
    }
    SnapshotTimeOutcome::Inactive
}

/// Client game frame state tracked by `ClientGameUpdateFrame` (`0xc460`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientGameState {
    pub loaded: bool,
    pub active: bool,
    pub snapshot_valid: bool,
    pub disconnect_pending: u32,
    pub stereo_enabled: bool,
    pub stereo_separation: f32,
    pub last_dt: f32,
    pub frame_count: u32,
    pub render_passes: u32,
}

impl Default for ClientGameState {
    fn default() -> Self {
        Self {
            loaded: false,
            active: false,
            snapshot_valid: false,
            disconnect_pending: 0,
            stereo_enabled: false,
            stereo_separation: 0.0,
            last_dt: 0.0,
            frame_count: 0,
            render_passes: 0,
        }
    }
}

/// Models `ClientGameUpdateFrame` (`0xc460`): gates `active` on `loaded && game_state == 4
/// && client_mode == 2 && snapshot_valid`, queues disconnect when `disconnect_pending == 0x1b`,
/// computes stereo render pass count (`1` or `2`), and increments `frame_count`.
pub fn update_client_game_frame(
    state: &mut ClientGameState,
    client_mode: i32,
    game_state: i32,
    dt: f32,
    command_buffer: &mut Vec<u8>,
) {
    state.last_dt = dt;
    let mut active = state.loaded && game_state == 4 && client_mode == 2;
    if active && !state.snapshot_valid {
        active = false;
    }
    state.active = active;
    if !active && client_mode == 2 && state.disconnect_pending == 0x1b {
        state.disconnect_pending = 0;
        if !command_buffer.is_empty() && !command_buffer.ends_with(b"\n") {
            command_buffer.push(b'\n');
        }
        command_buffer.extend_from_slice(b"disconnect\n");
    }
    state.render_passes = if state.stereo_enabled { 2 } else { 1 };
    state.frame_count = state.frame_count.wrapping_add(1);
}

/// Server simulation frame state tracked by `ServerRunFrame` (`0x54430`).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerFrameState {
    pub active_clients: usize,
    pub pause_flag: bool,
    pub menu_open: bool,
    pub frozen: bool,
    pub server_time: f32,
    pub prev_server_time: f32,
    pub server_dt: f32,
    pub tick_count: u32,
    pub last_master_publish: f32,
    pub rules: MatchRulesState,
}

impl Default for ServerFrameState {
    fn default() -> Self {
        Self {
            active_clients: 0,
            pause_flag: false,
            menu_open: false,
            frozen: false,
            server_time: 0.0,
            prev_server_time: 0.0,
            server_dt: 0.0,
            tick_count: 0,
            last_master_publish: 0.0,
            rules: MatchRulesState::default(),
        }
    }
}

/// Outcome of `run_server_frame` (`0x54430`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerFrameOutcome {
    pub paused: bool,
    pub simulated_world: bool,
    pub published_master_status: bool,
}

/// Models `ServerRunFrame` (`0x54430`): computes pause state (`active_clients < 2 &&
/// (pause_flag || menu_open)`), advances `server_time` and `tick_count`, runs
/// `update_match_state_and_limits`, and publishes master status every `300.0` seconds.
pub fn run_server_frame(state: &mut ServerFrameState, dt: f32) -> ServerFrameOutcome {
    let paused = state.active_clients < 2 && (state.pause_flag || state.menu_open);
    if !paused {
        state.prev_server_time = state.server_time;
        state.server_time += dt;
        state.server_dt = dt;
        state.tick_count = state.tick_count.wrapping_add(1);
    }
    let simulated_world = !paused && !state.frozen;
    update_match_state_and_limits(&mut state.rules, state.server_time);
    let published_master_status = if state.server_time - state.last_master_publish >= 300.0 {
        state.last_master_publish = state.server_time;
        true
    } else {
        false
    };
    ServerFrameOutcome {
        paused,
        simulated_world,
        published_master_status,
    }
}

/// Active input routing mode (`DAT_10176be4`) for `InputDispatchQueuedEvents` (`0x5ccc0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Gameplay,
    Console,
    Menu,
    CommandMenu,
}

/// Queued input event stored in the 256-entry ring buffer of `InputDispatchQueuedEvents` (`0x5ccc0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuedInputEvent {
    KeyDown { key: u32, modifiers: u32 },
    KeyUp { key: u32, modifiers: u32 },
    MouseMove { dx: i32, dy: i32 },
    MouseButtonDown { x: i32, y: i32, button: u32, modifiers: u32 },
    MouseButtonUp { x: i32, y: i32, button: u32, modifiers: u32 },
    WheelDown { x: i32, y: i32, wheel: u32 },
    WheelUp { x: i32, y: i32, wheel: u32 },
    Char { ch: u32 },
}

/// Action emitted by `dispatch_queued_input_events` (`0x5ccc0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchedInputAction {
    ConsoleKey(u32),
    ToggleConsole,
    CommandMenuKey { key: u32, modifiers: u32, pressed: bool },
    MenuKey { key: u32, modifiers: u32 },
    MenuChar(u32),
    MenuPointerMove { x: i32, y: i32 },
    MenuPointerPress { x: i32, y: i32, button: u32 },
    MenuPointerRelease { x: i32, y: i32, button: u32 },
    MouseMotionAxes { dx: i32, dy: i32 },
    Binding { slot: usize, pressed: bool },
    AlternateBinding { slot: usize, x: i32, y: i32, pressed: bool },
}

/// 256-slot input event ring buffer modeled after `InputDispatchQueuedEvents` (`0x5ccc0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEventQueue {
    pub events: Vec<QueuedInputEvent>,
    pub mode: InputMode,
    pub dedicated: bool,
    pub menu_state: i32,
    pub console_toggle_key: Option<u32>,
    pub inhibit_digit_keys: bool,
}

impl Default for InputEventQueue {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            mode: InputMode::Gameplay,
            dedicated: false,
            menu_state: 0,
            console_toggle_key: None,
            inhibit_digit_keys: false,
        }
    }
}

/// Models `InputDispatchQueuedEvents` (`0x5ccc0`): drains up to 256 queued events and
/// routes them according to `mode` (`Console`, `CommandMenu`, `Menu`, or `Gameplay`)
/// and binding modifier masks (`mod_mask == 0 || (mod_mask & 8) != 0 || (mod_mask & 7) == modifiers`).
pub fn dispatch_queued_input_events(
    queue: &mut InputEventQueue,
    bindings: &[(usize, u32)],
) -> Vec<DispatchedInputAction> {
    if queue.dedicated {
        queue.events.clear();
        return Vec::new();
    }
    if queue.menu_state >= 1 && queue.menu_state != 4 {
        return Vec::new();
    }
    let mut actions = Vec::new();
    let drained: Vec<_> = queue.events.drain(..queue.events.len().min(0x100)).collect();
    for event in drained {
        match queue.mode {
            InputMode::Console => {
                if let QueuedInputEvent::KeyDown { key, .. } = event {
                    if queue.console_toggle_key == Some(key) {
                        actions.push(DispatchedInputAction::ToggleConsole);
                    } else {
                        actions.push(DispatchedInputAction::ConsoleKey(key));
                    }
                }
            }
            InputMode::CommandMenu => match event {
                QueuedInputEvent::KeyDown { key, modifiers } => {
                    actions.push(DispatchedInputAction::CommandMenuKey { key, modifiers, pressed: true });
                }
                QueuedInputEvent::KeyUp { key, modifiers } => {
                    actions.push(DispatchedInputAction::CommandMenuKey { key, modifiers, pressed: false });
                }
                _ => {}
            },
            InputMode::Menu => match event {
                QueuedInputEvent::KeyDown { key, modifiers } => {
                    actions.push(DispatchedInputAction::MenuKey { key, modifiers });
                }
                QueuedInputEvent::Char { ch } => {
                    actions.push(DispatchedInputAction::MenuChar(ch));
                }
                QueuedInputEvent::MouseMove { dx, dy } => {
                    actions.push(DispatchedInputAction::MenuPointerMove { x: dx, y: dy });
                }
                QueuedInputEvent::MouseButtonDown { x, y, button, .. } => {
                    actions.push(DispatchedInputAction::MenuPointerPress { x, y, button });
                }
                QueuedInputEvent::MouseButtonUp { x, y, button, .. } => {
                    actions.push(DispatchedInputAction::MenuPointerRelease { x, y, button });
                }
                QueuedInputEvent::WheelDown { x, y, wheel } => {
                    actions.push(DispatchedInputAction::MenuPointerPress { x, y, button: wheel });
                }
                _ => {}
            },
            InputMode::Gameplay => match event {
                QueuedInputEvent::KeyDown { key, modifiers } => {
                    if !queue.inhibit_digit_keys || !(0x31..=0x39).contains(&key) {
                        let slot = key as usize;
                        for &(b_slot, mod_mask) in bindings {
                            if b_slot == slot && (mod_mask == 0 || (mod_mask & 8) != 0 || (mod_mask & 7) == modifiers) {
                                actions.push(DispatchedInputAction::Binding { slot, pressed: true });
                            }
                        }
                    }
                }
                QueuedInputEvent::KeyUp { key, .. } => {
                    let slot = key as usize;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::Binding { slot, pressed: false });
                    }
                }
                QueuedInputEvent::MouseMove { dx, dy } => {
                    actions.push(DispatchedInputAction::MouseMotionAxes { dx, dy });
                }
                QueuedInputEvent::MouseButtonDown { button, modifiers, .. } => {
                    let slot = button as usize + 0x403;
                    for &(b_slot, mod_mask) in bindings {
                        if b_slot == slot && (mod_mask == 0 || (mod_mask & 8) != 0 || (mod_mask & 7) == modifiers) {
                            actions.push(DispatchedInputAction::Binding { slot, pressed: true });
                        }
                    }
                }
                QueuedInputEvent::MouseButtonUp { button, .. } => {
                    let slot = button as usize + 0x403;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::Binding { slot, pressed: false });
                    }
                }
                QueuedInputEvent::WheelDown { x, y, wheel } => {
                    let slot = wheel as usize + 0x406;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::AlternateBinding { slot, x, y, pressed: true });
                    }
                }
                QueuedInputEvent::WheelUp { x, y, wheel } => {
                    let slot = wheel as usize + 0x406;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::AlternateBinding { slot, x, y, pressed: false });
                    }
                }
                QueuedInputEvent::Char { .. } => {}
            },
        }
    }
    actions
}

/// Scheduled callback entry for `NetworkRunScheduledCallbacks` (`0x2d20`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduledNetCallback {
    pub due_time: f64,
    pub id: u32,
}

/// Models `NetworkRunScheduledCallbacks` (`0x2d20`): fires all callbacks whose
/// `due_time <= now` in order, removes them from `callbacks`, and reports whether
/// `NetworkPollMasterListScheduled` should run (`master_poll_enabled && !server_active`).
pub fn run_scheduled_network_callbacks(
    now: f64,
    callbacks: &mut Vec<ScheduledNetCallback>,
    master_poll_enabled: bool,
    server_active: bool,
) -> (Vec<u32>, bool) {
    let mut fired = Vec::new();
    let mut remaining = Vec::with_capacity(callbacks.len());
    for cb in callbacks.drain(..) {
        if cb.due_time <= now {
            fired.push(cb.id);
        } else {
            remaining.push(cb);
        }
    }
    *callbacks = remaining;
    (fired, master_poll_enabled && !server_active)
}

/// Outcome of `run_client_frame_and_poll_server` (`0x1a8a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientFrameOutcome {
    Updated { timed_out_warning: bool },
    TimedOutDisconnect,
}

/// Client frame state tracked by `ClientRunFrameAndPollServer` (`0x1a8a0`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientFrameState {
    pub client_mode: i32,
    pub game_state: i32,
    pub client_time: f32,
    pub last_server_packet_time: f32,
    pub timeout_threshold: f32,
    pub timeout_count: i32,
    pub demo_playback: bool,
    pub demo_frame: i32,
    pub demo_base_time: f32,
    pub demo_time: f32,
    pub frame_count: u32,
}

impl Default for ClientFrameState {
    fn default() -> Self {
        Self {
            client_mode: 0,
            game_state: 0,
            client_time: 0.0,
            last_server_packet_time: 0.0,
            timeout_threshold: 10.0,
            timeout_count: 0,
            demo_playback: false,
            demo_frame: 0,
            demo_base_time: 0.0,
            demo_time: 0.0,
            frame_count: 0,
        }
    }
}

/// Models `ClientRunFrameAndPollServer` (`0x1a8a0`): advances `client_time`, tracks
/// server timeout warnings (disconnecting after more than 5 consecutive timeouts),
/// updates demo playback timestamps (`demo_frame * 0.05 + demo_base_time`), and
/// increments `frame_count`.
pub fn run_client_frame_and_poll_server(
    state: &mut ClientFrameState,
    dt: f32,
) -> ClientFrameOutcome {
    state.client_time += dt;
    let mut timed_out_warning = false;
    if state.client_mode == 2
        && state.game_state >= 3
        && (state.client_time - state.last_server_packet_time) > state.timeout_threshold
    {
        state.timeout_count += 1;
        if state.timeout_count > 5 {
            return ClientFrameOutcome::TimedOutDisconnect;
        }
        timed_out_warning = true;
    } else {
        state.timeout_count = 0;
    }
    if state.demo_playback && state.game_state == 4 {
        state.demo_frame += 1;
        state.demo_time = (state.demo_frame as f32) * 0.05 + state.demo_base_time;
    }
    state.frame_count = state.frame_count.wrapping_add(1);
    ClientFrameOutcome::Updated { timed_out_warning }
}

/// Video display mode state tracked by `VideoApplyChangedDisplayMode` (`0x13dc40`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoDisplayModeState {
    pub width: i32,
    pub height: i32,
    pub bpp: i32,
    pub fullscreen: bool,
    pub fullscreen_dirty: bool,
    pub width_dirty: bool,
    pub height_dirty: bool,
    pub bpp_dirty: bool,
}

impl Default for VideoDisplayModeState {
    fn default() -> Self {
        Self {
            width: 640,
            height: 480,
            bpp: 16,
            fullscreen: false,
            fullscreen_dirty: false,
            width_dirty: false,
            height_dirty: false,
            bpp_dirty: false,
        }
    }
}

/// Models `VideoApplyChangedDisplayMode` (`0x13dc40`): normalizes pending width, height,
/// and color-depth changes (enforcing `512x384` minimum, valid bpp `15|16|24|32`, and
/// standard fullscreen resolutions) and clears the dirty bits. Returns `true` when a
/// mode change was applied.
pub fn apply_changed_display_mode(state: &mut VideoDisplayModeState) -> bool {
    let mut mask = 0u8;
    if state.fullscreen_dirty {
        state.fullscreen_dirty = false;
        mask |= 1;
    }
    if state.width_dirty {
        state.width_dirty = false;
        mask |= 2;
    }
    if state.height_dirty {
        state.height_dirty = false;
        mask |= 4;
    }
    if state.bpp_dirty {
        state.bpp_dirty = false;
        mask |= 8;
    }
    if mask == 0 {
        return false;
    }
    let mut width = state.width;
    let mut height = state.height;
    let mut bpp = state.bpp;
    if (mask & 8) == 0 && width < 0x200 {
        width = 0x200;
        height = 0x180;
    }
    if (mask & 8) != 0 {
        if bpp < 15 {
            bpp = 15;
        } else if bpp > 32 {
            bpp = 32;
        } else if bpp != 15 && bpp != 16 && bpp != 24 && bpp != 32 {
            bpp = 16;
        }
    }
    if state.fullscreen {
        (width, height) = if width < 640 {
            (512, 384)
        } else if width < 800 {
            (640, 480)
        } else if width < 1024 {
            (800, 600)
        } else if width < 1280 {
            (1024, 768)
        } else if width < 1600 {
            (1280, 1024)
        } else {
            (1600, 1200)
        };
    }
    state.width = width;
    state.height = height;
    state.bpp = bpp;
    true
}

/// Playback transition emitted by `MciUpdateVolumeAndPlayback` (`0x12c940`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MciAction {
    None,
    Pause,
    Resume,
}

/// CD audio playback/volume state tracked by `MciUpdateVolumeAndPlayback` (`0x12c940`).
#[derive(Debug, Clone, PartialEq)]
pub struct MciPlaybackState {
    pub initialized: bool,
    pub last_volume: f32,
    pub mixer_enabled: bool,
    pub min_volume: f32,
}

/// Models `MciUpdateVolumeAndPlayback` (`0x12c940`): pauses or resumes CD playback when
/// `target_volume` crosses zero and updates `last_volume` (clamping to `min_volume` when
/// mixer control is enabled). Returns `(action, mixer_volume_updated)`.
pub fn update_mci_volume_and_playback(
    state: &mut MciPlaybackState,
    target_volume: f32,
) -> (MciAction, Option<f32>) {
    if !state.initialized || target_volume == state.last_volume {
        return (MciAction::None, None);
    }
    let was_zero = state.last_volume == 0.0;
    let action = if target_volume == 0.0 {
        if !was_zero {
            MciAction::Pause
        } else {
            MciAction::None
        }
    } else if was_zero {
        MciAction::Resume
    } else {
        MciAction::None
    };
    let mut applied = target_volume;
    state.last_volume = applied;
    if !state.mixer_enabled {
        return (action, None);
    }
    if applied < state.min_volume {
        applied = state.min_volume;
        state.last_volume = applied;
    }
    (action, Some(applied))
}

/// Per-frame state maintained by `CRealShineApp::Frame` (`0x13d710`).
#[derive(Debug, Clone, PartialEq)]
pub struct EngineFrameState {
    pub timer: FrameTimer,
    pub input_queue: InputEventQueue,
    pub command_buffer: Vec<u8>,
    pub display_mode: VideoDisplayModeState,
    pub net_callbacks: Vec<ScheduledNetCallback>,
    pub server: ServerFrameState,
    pub client: ClientFrameState,
    pub mci: MciPlaybackState,
    pub total_time: f64,
    pub frame_count: u32,
    pub server_active: bool,
    pub dedicated: bool,
}

/// Models one tick of `CRealShineApp::Frame` (`0x13d710`): steps `FrameTimer`, dispatches
/// queued input events, drains pending commands, applies display-mode changes, runs
/// scheduled network callbacks, runs `ServerRunFrame` when active, updates total time,
/// runs `ClientRunFrameAndPollServer` when not dedicated, updates MCI volume, and
/// increments `frame_count`. Returns `true` if a frame executed.
pub fn run_engine_frame<F>(
    state: &mut EngineFrameState,
    elapsed_seconds: f64,
    cap_active: bool,
    max_fps: f32,
    override_fps: i32,
    target_cd_volume: f32,
    command_handler: F,
) -> bool
where
    F: FnMut(&[u8]) -> bool,
{
    let Some(dt) = state.timer.step(elapsed_seconds, state.dedicated, cap_active, max_fps, override_fps) else {
        return false;
    };
    dispatch_queued_input_events(&mut state.input_queue, &[]);
    execute_pending_commands(&mut state.command_buffer, command_handler);
    apply_changed_display_mode(&mut state.display_mode);
    run_scheduled_network_callbacks(state.total_time, &mut state.net_callbacks, false, state.server_active);
    if state.server_active {
        run_server_frame(&mut state.server, dt as f32);
    }
    state.total_time += dt;
    if !state.dedicated {
        run_client_frame_and_poll_server(&mut state.client, dt as f32);
    }
    update_mci_volume_and_playback(&mut state.mci, target_cd_volume);
    state.frame_count = state.frame_count.wrapping_add(1);
    true
}

/// Render layer plan produced by `plan_render_frame_layers` (`0x466a0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLayerPlan {
    pub rendered: bool,
    pub render_view: bool,
    pub warmup_step: Option<u32>,
    pub avi_capture: bool,
    pub draw_interface: bool,
    pub draw_overlay_2d: bool,
    pub draw_console: bool,
    pub draw_menu: bool,
    pub draw_pause_overlay: bool,
}

/// Client render-layer state tracked by `ClientRenderFrameLayers` (`0x466a0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientRenderLayersState {
    pub renderer_ready: bool,
    pub skip_if_movie: bool,
    pub view_enabled: bool,
    pub hud_enabled: bool,
    pub overlay_2d_enabled: bool,
    pub avi_recording: bool,
    pub warmup_frames: u32,
    pub paused: bool,
}

/// Models `ClientRenderFrameLayers` (`0x466a0`): checks renderer readiness and movie skip
/// flag, selects view (`0x1`), interface (`0x4`), console (`0x2`), menu (`0x8`), and
/// pause-vs-timed overlay passes, and advances the 3-frame view warmup counter.
pub fn plan_render_frame_layers(
    state: &mut ClientRenderLayersState,
    layer_mask: u32,
) -> RenderLayerPlan {
    if !state.renderer_ready || (state.skip_if_movie && (layer_mask & 1) == 0) {
        return RenderLayerPlan {
            rendered: false,
            render_view: false,
            warmup_step: None,
            avi_capture: false,
            draw_interface: false,
            draw_overlay_2d: false,
            draw_console: false,
            draw_menu: false,
            draw_pause_overlay: false,
        };
    }
    state.skip_if_movie = false;
    let render_view = (layer_mask & 1) != 0 && state.view_enabled;
    let mut warmup_step = None;
    let mut avi_capture = false;
    if render_view {
        if state.avi_recording {
            avi_capture = true;
        } else if state.warmup_frames < 3 {
            warmup_step = Some(state.warmup_frames);
            state.warmup_frames += 1;
        }
    }
    let draw_interface = (layer_mask & 4) != 0 && state.view_enabled && state.hud_enabled;
    let draw_overlay_2d = (layer_mask & 4) != 0 && state.view_enabled && state.overlay_2d_enabled;
    RenderLayerPlan {
        rendered: true,
        render_view,
        warmup_step,
        avi_capture,
        draw_interface,
        draw_overlay_2d,
        draw_console: (layer_mask & 2) != 0,
        draw_menu: (layer_mask & 8) != 0,
        draw_pause_overlay: state.paused,
    }
}

/// Main loop state tracked by `CRealShineApp::Run` (`0x130fc0`).
#[derive(Debug, Clone, PartialEq)]
pub struct MainLoopState {
    pub quit_requested: bool,
    pub active: bool,
    pub minimized: bool,
    pub paused: bool,
    pub fullscreen: bool,
    pub last_tick_seconds: f64,
    pub idle_waits: u32,
    pub frames_run: u32,
}

impl Default for MainLoopState {
    fn default() -> Self {
        Self {
            quit_requested: false,
            active: true,
            minimized: false,
            paused: false,
            fullscreen: false,
            last_tick_seconds: 0.0,
            idle_waits: 0,
            frames_run: 0,
        }
    }
}

/// Models `CRealShineApp::Run` (`0x130fc0`): pumps OS events each iteration, yields via
/// `idle_wait` (`0x130fa0`) when dedicated or inactive/minimized, and advances
/// `run_engine_frame` (`0x13d710`) while active or windowed, stopping on `quit_requested`
/// or `max_iterations`.
pub fn run_main_loop<P, C, F>(
    loop_state: &mut MainLoopState,
    engine_state: &mut EngineFrameState,
    max_iterations: Option<usize>,
    mut pump_events: P,
    mut clock_seconds: C,
    mut command_handler: F,
) where
    P: FnMut(&mut MainLoopState, &mut EngineFrameState),
    C: FnMut() -> f64,
    F: FnMut(&[u8]) -> bool,
{
    loop_state.last_tick_seconds = clock_seconds();
    let mut iterations = 0usize;
    while !loop_state.quit_requested {
        if max_iterations.is_some_and(|limit| iterations >= limit) {
            break;
        }
        iterations += 1;
        pump_events(loop_state, engine_state);
        if loop_state.quit_requested {
            break;
        }
        let should_yield = engine_state.dedicated
            || (loop_state.paused && !loop_state.active)
            || loop_state.minimized
            || !loop_state.active;
        if should_yield {
            loop_state.idle_waits = loop_state.idle_waits.wrapping_add(1);
        }
        if engine_state.dedicated || loop_state.active || !loop_state.fullscreen {
            let now = clock_seconds();
            let dt = (now - loop_state.last_tick_seconds).max(0.0);
            loop_state.last_tick_seconds = now;
            if run_engine_frame(engine_state, dt, false, 0.0, 0, 0.0, &mut command_handler) {
                loop_state.frames_run = loop_state.frames_run.wrapping_add(1);
            }
        }
    }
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

/// Models `ClientInitialize` (`0x1a080`), `ClientStateInitialize` (`0xc970`),
/// and `InitializeClientVariableBatchAndRecords` (`0x1c000`).
pub fn initialize_client() -> ClientSetup {
    ClientSetup {
        buffer_capacity: 0x400,
        cg_variables: build_unsectioned_variables(CLIENT_CG_VARIABLES),
        view_variables: build_unsectioned_variables(CLIENT_VIEW_VARIABLES),
        movement_variables: build_unsectioned_variables(CLIENT_MOVEMENT_VARIABLES),
        client_variables: build_unsectioned_variables(CLIENT_VARIABLES),
        commands: vec![
            CommandEntry { name: b"record", handler_rva: 0x1b2b0 },
            CommandEntry { name: b"recordclient", handler_rva: 0x1b520 },
            CommandEntry { name: b"stop", handler_rva: 0x1b220 },
            CommandEntry { name: b"play", handler_rva: 0x1b790 },
            CommandEntry { name: b"timedemo", handler_rva: 0x1bb30 },
        ],
        initialized: 1,
    }
}

/// Models `CScreen::Init` (`0x45b40`): twelve unsectioned screen console
/// variables, `sizeup`/`sizedown` commands, and `[esi]=1, [esi+4]=0`.
pub fn initialize_screen() -> ScreenSetup {
    let variables = SCREEN_VARIABLES.iter().map(|&(name, default, numeric, flags)| VideoVariable {
        name: name.to_vec(),
        value: default.to_vec(),
        numeric,
        integer: numeric as i32,
        flags: flags | 2,
    }).collect();
    ScreenSetup {
        variables,
        commands: vec![
            CommandEntry { name: b"sizeup", handler_rva: 0x45f70 },
            CommandEntry { name: b"sizedown", handler_rva: 0x45f90 },
        ],
        initialized: 1,
        state: 0,
    }
}

/// Models both statically recovered branches given the DLL's already-resolved
/// mode value. Handler RVAs are metadata, not callable function pointers.
pub fn prepare_network_mode(winsock_available: bool) -> NetworkModePreparation {
    if winsock_available {
        NetworkModePreparation::Transport { registration_attempts: vec![
            CommandEntry { name: b"serlist", handler_rva: 0x2e60 },
            CommandEntry { name: b"listen", handler_rva: 0x2a90 },
            CommandEntry { name: b"maxplayers", handler_rva: 0x2b20 },
        ] }
    } else {
        let buffers = [(0x990, 0x9b0, 0x100), (0xab0, 0xad0, 0x100),
            (0xbd0, 0xbf0, 0x2000), (0x2bf0, 0x2c10, 0x2000)]
            .into_iter().map(|(header_offset, data_offset, capacity)| NetworkInlineBuffer {
                header_offset, data_offset, data: vec![0; capacity as usize], capacity,
            }).collect();
        NetworkModePreparation::Offline { buffers }
    }
}

/// `strstr` against the full raw ANSI command line, including the executable.
/// The DLL recognizes only these two exact spellings, not mixed case.
pub fn raw_command_line_disables_tcp(raw: &[u8]) -> bool {
    let raw = raw.split(|&byte| byte == 0).next().unwrap_or_default();
    raw.windows(6).any(|part| part == b"-notcp" || part == b"-NOTCP")
}

#[cfg(windows)]
fn raw_process_command_line() -> Option<Vec<u8>> {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetCommandLineA() -> *const std::ffi::c_char; }
    let ptr = unsafe { GetCommandLineA() };
    if ptr.is_null() { None } else {
        Some(unsafe { std::ffi::CStr::from_ptr(ptr) }.to_bytes().to_vec())
    }
}

#[cfg(not(windows))]
fn raw_process_command_line() -> Option<Vec<u8>> { None }

#[derive(Debug, PartialEq, Eq)]
pub struct NetworkConnectionRecord {
    /// Index of the previous allocation, corresponding to the DLL's link at +0.
    pub next: Option<usize>,
    /// The DLL writes one at +0x20; other payload bytes are unknown.
    pub initial_marker: u32,
}

#[derive(Debug, PartialEq)]
pub struct NetworkConnectionSetup {
    pub timestamp_seconds: f64,
    pub records: Vec<NetworkConnectionRecord>,
    pub head: Option<usize>,
    /// Owned zeroed adapter; the original allocator's payload is unspecified.
    pub buffer: Vec<u8>,
    pub buffer_used: usize,
    pub buffer_bit_offset: u32,
}

/// Fresh-state network setup after the first two cvars. Record payloads and
/// allocator behavior are deliberately not emulated.
pub fn initialize_network_connections(counter: u64, seconds_per_tick: f64, capacity: usize)
    -> Result<NetworkConnectionSetup, StartupError>
{
    if !seconds_per_tick.is_finite() || seconds_per_tick <= 0.0 {
        return Err(StartupError::UnsupportedNetworkTimer);
    }
    let timestamp_seconds = ((counter as u32 as f64)
        + ((counter >> 32) as f64) * 4_294_967_296.0) * seconds_per_tick;
    if !timestamp_seconds.is_finite() {
        return Err(StartupError::UnsupportedNetworkTimer);
    }
    if capacity > 33 {
        return Err(StartupError::UnsupportedNetworkCapacity(capacity));
    }
    let mut records = Vec::new();
    records.try_reserve_exact(capacity).map_err(|_| StartupError::AllocationFailed((capacity * 0x2a1a0) as u32))?;
    let mut head = None;
    for index in 0..capacity {
        records.push(NetworkConnectionRecord { next: head, initial_marker: 1 });
        head = Some(index);
    }
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(0x2000).map_err(|_| StartupError::AllocationFailed(0x2000))?;
    buffer.resize(0x2000, 0);
    Ok(NetworkConnectionSetup { timestamp_seconds, records, head, buffer, buffer_used: 0, buffer_bit_offset: 0 })
}

#[derive(Debug, PartialEq, Eq)]
pub struct ServerSlots {
    pub client_enabled: bool,
    pub max_clients: usize,
    pub allocated_slots: usize,
    pub storage: Vec<u8>,
}

/// Fresh-state slot setup. Argument zero is the executable placeholder.
pub fn initialize_server_slots(arguments: &[Vec<u8>]) -> Result<ServerSlots, StartupError> {
    fn find(arguments: &[Vec<u8>], option: &[u8]) -> Option<usize> {
        arguments.iter().enumerate().skip(1)
            .find_map(|(i, arg)| arg.eq_ignore_ascii_case(option).then_some(i))
    }
    fn count(value: &[u8]) -> Result<i32, StartupError> {
        let trimmed = value.iter().position(|byte| !byte.is_ascii_whitespace())
            .map(|index| &value[index..]).unwrap_or(&[]);
        let (negative, digits) = match trimmed.first() {
            Some(b'-') => (true, &trimmed[1..]),
            Some(b'+') => (false, &trimmed[1..]),
            _ => (false, trimmed),
        };
        let digits = digits.iter().take_while(|byte| byte.is_ascii_digit()).copied().collect::<Vec<_>>();
        if digits.is_empty() { return Ok(0); }
        let number = std::str::from_utf8(&digits).ok().and_then(|v| v.parse::<i64>().ok())
            .and_then(|v| if negative { v.checked_neg() } else { Some(v) })
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| StartupError::UnsupportedServerCount(value.to_vec()))?;
        Ok(number)
    }
    let dedicated = find(arguments, b"-dedicated");
    let listen = find(arguments, b"-listen");
    if dedicated.is_some() && listen.is_some() { return Err(StartupError::ConflictingServerOptions); }
    let option = dedicated.or(listen);
    let requested = match option.and_then(|index| arguments.get(index + 1)) {
        Some(value) => count(value)?, None => 16,
    };
    let max_clients = if requested <= 0 { 16 } else { requested.min(32) as usize };
    let allocated_slots = max_clients.max(4);
    let length = allocated_slots * 0xf6f8;
    let mut storage = Vec::new();
    storage.try_reserve_exact(length).map_err(|_| StartupError::AllocationFailed(length as u32))?;
    storage.resize(length, 0);
    Ok(ServerSlots { client_enabled: dedicated.is_none(), max_clients, allocated_slots, storage })
}

#[derive(Debug, PartialEq, Eq)]
pub struct GlobalStartupBuffer {
    pub data: Vec<u8>,
    pub allow_overflow: bool,
    pub used: usize,
    pub bit_offset: u32,
}

/// Owned adapter: the DLL initializes offsets, not the allocator's payload.
pub fn initialize_global_startup_buffer() -> Result<GlobalStartupBuffer, StartupError> {
    let mut data = Vec::new();
    data.try_reserve_exact(100_000).map_err(|_| StartupError::AllocationFailed(100_000))?;
    data.resize(100_000, 0);
    Ok(GlobalStartupBuffer { data, allow_overflow: false, used: 0, bit_offset: 0 })
}

#[derive(Debug, PartialEq, Eq)]
pub struct NetworkStartupPrefix {
    pub record: bool,
    pub listening: bool,
    pub connection_capacity: usize,
}

/// Fresh-state setup before the first network console variable registration.
pub fn network_startup_prefix(arguments: &[Vec<u8>], slots: &ServerSlots) -> NetworkStartupPrefix {
    let has_option = |option: &[u8]| arguments.iter().skip(1).any(|arg| arg.eq_ignore_ascii_case(option));
    NetworkStartupPrefix {
        record: has_option(b"-record"),
        listening: has_option(b"-listen") || !slots.client_enabled,
        connection_capacity: slots.allocated_slots + usize::from(slots.client_enabled),
    }
}

/// Execute a bounded portion of RunShineEngine with native storage.
/// The zero-filled Vec is an adapter, not an emulation of the engine heap;
/// the config model is not the original object layout or complete parser.
pub fn attempt(args: &[Vec<u8>]) -> Result<(), StartupError> {
    attempt_with_raw_command_line(args, raw_process_command_line().as_deref())
}

/// Caller-supplied raw command line represents the process-level loader input;
/// it must not be reconstructed from the parsed engine arguments.
pub fn attempt_with_raw_command_line(args: &[Vec<u8>], raw_command_line: Option<&[u8]>) -> Result<(), StartupError> {
    let allocate = || allocate_wrapper(0x9c, |size| {
        let mut bytes = Vec::<u8>::new();
        bytes.try_reserve_exact(size as usize).ok()?;
        bytes.resize(size as usize, 0);
        Some(bytes)
    }).ok_or(StartupError::AllocationFailed(0x9c));
    let profile_storage = allocate()?;
    let profiles = std::fs::read("Profiles.ini");
    let name = select_profile(profiles.as_deref().map_err(|error| error.kind()))?;
    let _selected_storage = allocate()?;
    let selected_profile = load_selected_profile(&name)?;
    drop(profile_storage);
    let expanded_args = initialize_arguments(args);
    let refs = expanded_args.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let dedicated = startup::find_option(&refs, b"-dedicated").is_some();
    let _app_storage = allocate_wrapper(0x48, |size| {
        let mut bytes = Vec::<u8>::new();
        bytes.try_reserve_exact(size as usize).ok()?;
        bytes.resize(size as usize, 0);
        Some(bytes)
    }).ok_or(StartupError::AllocationFailed(0x48))?;
    let _app = construct_app(std::env::current_dir())?;
    let initializer = begin_app_initialization(args);
    let _cpu = probe_cpu_features()?;
    let seconds_per_tick = calibrate_timer()?;
    let mut registry = VideoRegistry::default();
    let _directories = system_startup_config(&selected_profile, |variable| registry.register(&selected_profile, variable))?;
    dispatch_startup_arguments(&initializer.arguments)?;
    let _render_device = startup_render_device(&selected_profile);
    // The concrete app's slot +8 points to 101479e0, a return-1 stub.
    let mut input = InputState::default();
    initialize_input(&selected_profile, &mut input)?;
    let _input_device = startup_input_device(&selected_profile);
    // Slot +0x14 is a return-one stub. The caller then samples the clock.
    let _random = MsvcrtRandom::seeded(startup_clock());
    let mut names = NameTable::default();
    let _shine = names.find_or_add(b"Shine", 1)?;
    // This bounded table starts from a single static ID and only inserts
    // unique names, satisfying the modeled validation invariants.
    let strings = std::fs::read("Strings.ini");
    let _localization = initialize_localization(&selected_profile, strings.as_deref().map_err(|error| error.kind()), &mut names)?;
    let profiles = std::fs::read("Profiles.ini");
    let _profile_list = load_profile_list(profiles.as_deref().map_err(|error| error.kind()), &mut names)?;
    let command_callbacks = initialize_command_callbacks(&selected_profile)?;
    let _console = initialize_console_prefix(&selected_profile)?;
    let first = console_timestamp(console_counter(), seconds_per_tick)?;
    let second = console_timestamp(console_counter(), seconds_per_tick)?;
    let _console_finish = finish_console(&selected_profile, [first, second])?;
    let mut command_system = initialize_command_system(&command_callbacks);
    register_game_commands(&mut command_system);
    let _game_variables = register_game_variables(&selected_profile)?;
    let slots = initialize_server_slots(&initializer.arguments)?;
    // The app then stores zero and the high word of 1.0 at fields +0x28/+0x2c.
    let _global_buffer = initialize_global_startup_buffer()?;
    let network = network_startup_prefix(&initializer.arguments, &slots);
    let _network_variables = register_network_variables(&selected_profile)?;
    let _network_connections = initialize_network_connections(console_counter(), seconds_per_tick, network.connection_capacity)?;
    let _network_identity = register_network_identity(&selected_profile, dedicated)?;
    if raw_command_line.is_some_and(raw_command_line_disables_tcp) {
        let _offline = prepare_network_mode(false);
    } else {
        let _online = prepare_online_network(&initializer.arguments);
    }
    // SPI_jnmInit (0x100041f0) is a return-only stub.
    let _server = initialize_server_state(std::path::Path::new("Data"));
    if !dedicated {
        let _screen = initialize_screen();
        let _client = initialize_client();
    }
    // CheckHiredTeamDisc (0x1013d370) is intentionally bypassed, matching SHINE_SKIP_CD_CHECK.
    let _startup_commands = enumerate_startup_commands(&selected_profile);
    let _device_selection = select_system_devices(&selected_profile, &initializer.arguments);
    if !dedicated {
        let _sound = initialize_sound_config(&selected_profile);
        let _cd_audio = initialize_cd_audio_config(&initializer.arguments);
    }
    let _map_noareas = register_map_noareas_variable();
    if !dedicated {
        let _hud = plan_hud_resources();
        let interface_ini = std::fs::read("Interface.ini").ok();
        let bots_ini = std::fs::read("bots.ini").ok();
        let _menu = initialize_menu_system(
            interface_ini.as_deref(),
            bots_ini.as_deref(),
            &selected_profile,
        );
    }
    let _ui_state = update_ui_state_after_movie(!dedicated, 0, false, 0);
    let _sqrt_tables = build_fast_sqrt_tables();
    #[cfg_attr(not(any(target_os = "linux", target_os = "macos", target_os = "windows")), allow(unused_variables))]
    let intro_movies = select_intro_movies(&selected_profile, dedicated);
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    {
        let has_data = std::path::Path::new("Data").is_dir() || std::path::Path::new("../Data").is_dir();
        let wants_window = args.iter().any(|arg| arg == b"--window" || arg == b"--sdl3")
            || (!dedicated && has_data);
        if wants_window && !dedicated {
            let read_video_int_opt = |key: &[u8]| -> Option<i32> {
                selected_profile
                    .get(b"Video", key)
                    .or_else(|| selected_profile.get(b"Screen", key))
                    .map(parse_c_atoi_prefix)
            };
            let display_mode = VideoDisplayModeState {
                width: read_video_int_opt(b"Width").map_or(0, |v| v.max(512)),
                height: read_video_int_opt(b"Height").map_or(0, |v| v.max(384)),
                bpp: read_video_int_opt(b"ColorDepth").unwrap_or(16),
                fullscreen: read_video_int_opt(b"FullScreen").unwrap_or(0) != 0,
                ..VideoDisplayModeState::default()
            };
            let mut engine_state = EngineFrameState {
                timer: FrameTimer::new(),
                input_queue: InputEventQueue::default(),
                command_buffer: Vec::new(),
                display_mode,
                net_callbacks: Vec::new(),
                server: ServerFrameState::default(),
                client: ClientFrameState::default(),
                mci: MciPlaybackState {
                    initialized: false,
                    last_volume: 0.0,
                    mixer_enabled: false,
                    min_volume: 0.0,
                },
                total_time: 0.0,
                frame_count: 0,
                server_active: false,
                dedicated: false,
            };
            match crate::frontend::sdl3_window::run_native_sdl3_window("Shine 2", &mut engine_state, intro_movies) {
                Ok(frames) => {
                    if !intro_movies.is_empty() {
                        mark_intro_played_in_ini(&name);
                    }
                    eprintln!("Shine: SDL3 window closed after {frames} frames");
                    return Ok(());
                }
                Err(err) => {
                    eprintln!("Shine: SDL3 window error: {err}");
                }
            }
        }
    }
    Err(StartupError::MissingNativeWindowOrGame { profile: name, dedicated })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winsock_disable_matches_raw_command_line_substrings() {
        assert!(raw_command_line_disables_tcp(b"\"C:\\games\\-notcp.exe\""));
        assert!(raw_command_line_disables_tcp(b"shine.exe -NOTCPmore"));
        assert!(!raw_command_line_disables_tcp(b"shine.exe -NoTcp"));
        assert!(!raw_command_line_disables_tcp(b"shine.exe\0-notcp"));
        assert!(!raw_command_line_disables_tcp(b"shine.exe"));
    }

    #[test]
    fn online_network_server_prefix_and_screen_init_match_dll_constants() {
        let default_net = prepare_online_network(&[b"Shine.exe".to_vec()]);
        assert_eq!(default_net.driver_command, CommandEntry { name: b"net_stats", handler_rva: 0x4670 });
        assert!(!default_net.nolan);
        assert_eq!(default_net.udp_port, Some(29199));
        assert_eq!(default_net.registration_attempts.len(), 3);

        let custom_port = prepare_online_network(&[b"Shine.exe".to_vec(), b"-udpport".to_vec(), b"28000".to_vec()]);
        assert_eq!(custom_port.udp_port, Some(28000));

        let nolan = prepare_online_network(&[b"Shine.exe".to_vec(), b"-nolan".to_vec()]);
        assert!(nolan.nolan);
        assert_eq!(nolan.udp_port, None);

        let server = initialize_server_prefix();
        assert_eq!(server.protocol_version, 7.0);
        assert_eq!(server.variables.len(), 8);
        assert_eq!(server.variables[0].name, b"sv_numplayers");
        assert_eq!(server.variables[0].integer, 2);
        assert_eq!(server.variables[7].name, b"sv_PrecacheModels");
        assert_eq!(server.variables[7].integer, 1);

        let full_server = initialize_server_state(std::path::Path::new("missing-data-dir"));
        assert_eq!(full_server.game_variables.len(), 93);
        assert_eq!(full_server.physics_variables.len(), 25);
        assert_eq!(full_server.rules.variables.len(), 22);
        assert_eq!(full_server.rules.rule_sets.len(), 6);
        assert!(full_server.rules.rule_sets.iter().all(|r| !r.loaded));
        assert_eq!(full_server.record_5c_count, 0x400);
        assert_eq!((full_server.slot_indices[0], full_server.slot_indices[0x3ff]), (1, 0x400));
        assert_eq!(full_server.entity_slots.len(), 0x400);

        if let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
            let shipped = initialize_server_rules(std::path::Path::new(&data_dir));
            assert!(shipped.rule_sets.iter().all(|r| r.loaded && r.sections > 0));
        }

        let screen = initialize_screen();
        assert_eq!(screen.variables.len(), 12);
        assert_eq!((screen.variables[0].name.as_slice(), screen.variables[0].flags), (b"fov".as_slice(), 0x1002));
        assert_eq!(screen.commands, vec![
            CommandEntry { name: b"sizeup", handler_rva: 0x45f70 },
            CommandEntry { name: b"sizedown", handler_rva: 0x45f90 },
        ]);
        assert_eq!((screen.initialized, screen.state), (1, 0));

        let client = initialize_client();
        assert_eq!(client.buffer_capacity, 0x400);
        assert_eq!(client.cg_variables.len(), 18);
        assert_eq!(client.view_variables.len(), 19);
        assert_eq!(client.movement_variables.len(), 9);
        assert_eq!(client.client_variables.len(), 15);
        assert_eq!(client.commands.len(), 5);
        assert_eq!(client.initialized, 1);

        let startup_cfg = Config::parse_text(b"[StartUp]\nCommand=exec autoexec.cfg\nother=ignored\nCOMMAND=echo hi\n").unwrap();
        assert_eq!(
            enumerate_startup_commands(&startup_cfg),
            vec![b"exec autoexec.cfg\n".to_vec(), b"echo hi\n".to_vec()]
        );
        let map_noareas = register_map_noareas_variable();
        assert_eq!((map_noareas.name.as_slice(), map_noareas.flags), (b"map_noareas".as_slice(), 0x1002));
        let (sqrt_low, sqrt_high) = build_fast_sqrt_tables();
        assert_eq!((sqrt_low.len(), sqrt_high.len()), (0x8000, 0x8000));
        assert_eq!(sqrt_low[0], f32::from_bits(0x3f80_0000).sqrt().to_bits() & 0x007f_ffff);

        let sound_default = initialize_sound_config(&Config::parse_text(b"").unwrap());
        assert_eq!(sound_default.variables.len(), 11);
        assert_eq!(sound_default.backend, AudioBackend::Auto);
        let sound_ds = initialize_sound_config(&Config::parse_text(b"[Engine]\nAudioDevice=DirectSound3D\n").unwrap());
        assert_eq!(sound_ds.backend, AudioBackend::DirectSound3D);

        let dev = select_system_devices(
            &Config::parse_text(b"[Engine]\nRenderDevice=OpenGL\n").unwrap(),
            &[b"Shine.exe".to_vec(), b"-nomouse".to_vec()],
        );
        assert_eq!(dev.render_device, b"OpenGL");
        assert!(dev.no_mouse);
        assert!(!dev.standard_video);

        assert_eq!(select_intro_movies(&Config::parse_text(b"").unwrap(), false).len(), 2);
        assert_eq!(select_intro_movies(&Config::parse_text(b"[Player]\nIntro_played=1\n").unwrap(), false).len(), 0);
        assert_eq!(select_intro_movies(&Config::parse_text(b"").unwrap(), true).len(), 0);
        let updated_ini = mark_intro_played_in_ini_text(b"[Player]\r\nIntro_played = 0\r\nWelcomeWin = 1\r\n");
        assert_eq!(updated_ini, b"[Player]\r\nIntro_played = 1\r\nWelcomeWin = 1\r\n");

        let cd_on = initialize_cd_audio_config(&[b"Shine.exe".to_vec()]);
        assert!(!cd_on.disabled);
        assert_eq!(cd_on.track_count, 100);
        assert_eq!(cd_on.command.unwrap().name, b"cd");
        assert!(initialize_cd_audio_config(&[b"Shine.exe".to_vec(), b"-nocdaudio".to_vec()]).disabled);

        let hud = plan_hud_resources();
        assert_eq!(hud.base_texture, "Interface/iface");
        assert_eq!(hud.weapon_icons.len(), 9);
        assert_eq!(hud.character_icons.len(), 10);
        assert_eq!(hud.initialized, 1);

        assert_eq!(update_ui_state_after_movie(false, 0, true, 0), (1, false));
        assert_eq!(update_ui_state_after_movie(true, 4, false, 0), (0, false));
        assert_eq!(update_ui_state_after_movie(true, 0, false, 0), (1, true));
        assert_eq!(update_ui_state_after_movie(true, 0, true, 3), (1, true));
        assert_eq!(update_ui_state_after_movie(true, 0, true, 1), (1, false));

        let mut timer = FrameTimer::new();
        assert_eq!(timer.step(0.005, false, true, 90.0, 0), None);
        assert_eq!(timer.step(0.01, false, true, 90.0, 0), Some(0.015));
        assert_eq!(timer.step(0.5, false, true, 90.0, 0), Some(0.2));
        assert_eq!(timer.step(0.002, false, false, 0.0, 0), Some(0.01));

        assert_eq!(plan_shutdown_sequence(false).len(), 5);
        assert_eq!(plan_shutdown_sequence(true).len(), 8);
        assert_eq!(plan_shutdown_sequence(true)[0], ShutdownStage::ClientClose);
    }

    #[test]
    fn network_mode_preparations_preserve_branch_order_and_layout() {
        let NetworkModePreparation::Offline { buffers } = prepare_network_mode(false) else { panic!("wrong mode") };
        assert_eq!(buffers.iter().map(|b| (b.header_offset, b.data_offset, b.capacity))
            .collect::<Vec<_>>(), vec![(0x990, 0x9b0, 0x100), (0xab0, 0xad0, 0x100),
                (0xbd0, 0xbf0, 0x2000), (0x2bf0, 0x2c10, 0x2000)]);
        assert!(buffers.iter().all(|b| b.data.len() == b.capacity as usize && b.data.iter().all(|v| *v == 0)));
        let NetworkModePreparation::Transport { registration_attempts } = prepare_network_mode(true) else { panic!("wrong mode") };
        assert_eq!(registration_attempts, vec![
            CommandEntry { name: b"serlist", handler_rva: 0x2e60 },
            CommandEntry { name: b"listen", handler_rva: 0x2a90 },
            CommandEntry { name: b"maxplayers", handler_rva: 0x2b20 },
        ]);
    }

    #[test]
    fn network_identity_defaults_overrides_and_dedicated_setter() {
        let empty = Config::parse_text(b"").unwrap();
        let defaults = register_network_identity(&empty, false).unwrap();
        assert_eq!((defaults.hostname.value.as_slice(), defaults.hostname.numeric), (b"UNNAMED".as_slice(), 0.0));
        assert_eq!((defaults.publish_status.value.as_slice(), defaults.publish_status.flags), (b"1".as_slice(), 0x88a));
        assert!(!defaults.status_modified);
        let config = Config::parse_text(b"[Host]\nhostname=My Server\n[Network]\npublishmystatus=off\n").unwrap();
        let identity = register_network_identity(&config, true).unwrap();
        assert_eq!(identity.hostname.value, b"My Server");
        assert_eq!((identity.publish_status.value.as_slice(), identity.publish_status.flags), (b"1.000000".as_slice(), 0x88b));
        assert!(identity.status_modified);
        let same = Config::parse_text(b"[Network]\npublishmystatus=1.000000\n").unwrap();
        assert!(!register_network_identity(&same, true).unwrap().status_modified);
        let bad = Config::parse_text(b"[Host]\nhostname=12abc\n").unwrap();
        assert!(matches!(register_network_identity(&bad, false), Err(StartupError::UnsupportedNetworkVariable(_))));
    }

    #[test]
    fn network_timestamp_records_and_buffer_are_bounded() {
        let state = initialize_network_connections(0x1_0000_0002, 0.5, 3).unwrap();
        assert_eq!(state.timestamp_seconds, 2_147_483_649.0);
        assert_eq!(state.head, Some(2));
        assert_eq!(state.records.iter().map(|r| (r.next, r.initial_marker)).collect::<Vec<_>>(),
            vec![(None, 1), (Some(0), 1), (Some(1), 1)]);
        assert_eq!((state.buffer.len(), state.buffer_used, state.buffer_bit_offset), (0x2000, 0, 0));
        assert!(state.buffer.iter().all(|b| *b == 0));
        assert_eq!(initialize_network_connections(0, 1.0, 0).unwrap().head, None);
        assert!(matches!(initialize_network_connections(0, 1.0, 34), Err(StartupError::UnsupportedNetworkCapacity(34))));
        assert!(matches!(initialize_network_connections(0, f64::NAN, 1), Err(StartupError::UnsupportedNetworkTimer)));
    }

    #[test]
    fn network_variables_use_network_section_and_bounded_values() {
        let defaults = register_network_variables(&Config::parse_text(b"").unwrap()).unwrap();
        assert_eq!((defaults[0].value.as_slice(), defaults[0].flags), (b"0".as_slice(), 2));
        assert_eq!((defaults[1].value.as_slice(), defaults[1].flags), (b"1".as_slice(), 2));
        let profile = Config::parse_text(b"[Network]\nshowObjsEfficiency=yes\ncrypt=off\n[Host]\nnet_crypt=1\n").unwrap();
        let vars = register_network_variables(&profile).unwrap();
        assert_eq!((vars[0].value.as_slice(), vars[0].flags), (b"1".as_slice(), 3));
        assert_eq!((vars[1].value.as_slice(), vars[1].flags), (b"0".as_slice(), 3));
        let bad = Config::parse_text(b"[Network]\ncrypt=0x1\n").unwrap();
        assert!(matches!(register_network_variables(&bad), Err(StartupError::UnsupportedNetworkVariable(_))));
    }

    #[test]
    fn global_buffer_and_network_prefix_follow_slot_mode() {
        let buffer = initialize_global_startup_buffer().unwrap();
        assert_eq!(buffer.data.len(), 100_000);
        assert!(!buffer.allow_overflow);
        assert_eq!((buffer.used, buffer.bit_offset), (0, 0));
        let args = begin_app_initialization(&[b"-record".to_vec(), b"-listen".to_vec(), b"2".to_vec()]).arguments;
        let slots = initialize_server_slots(&args).unwrap();
        assert_eq!(network_startup_prefix(&args, &slots), NetworkStartupPrefix { record: true, listening: true, connection_capacity: 5 });
        let args = begin_app_initialization(&[b"-dedicated".to_vec(), b"2".to_vec()]).arguments;
        let slots = initialize_server_slots(&args).unwrap();
        assert_eq!(network_startup_prefix(&args, &slots), NetworkStartupPrefix { record: false, listening: true, connection_capacity: 4 });
        let args = begin_app_initialization(&[]).arguments;
        let slots = initialize_server_slots(&args).unwrap();
        assert_eq!(network_startup_prefix(&args, &slots), NetworkStartupPrefix { record: false, listening: false, connection_capacity: 17 });
    }

    #[test]
    fn server_slots_select_counts_and_zero_storage() {
        fn args(values: &[&[u8]]) -> Vec<Vec<u8>> {
            std::iter::once(Vec::new()).chain(values.iter().map(|value| value.to_vec())).collect()
        }
        let default = initialize_server_slots(&args(&[])).unwrap();
        assert_eq!((default.client_enabled, default.max_clients, default.allocated_slots), (true, 16, 16));
        let dedicated = initialize_server_slots(&args(&[b"-DEDICATED", b"2"])).unwrap();
        assert_eq!((dedicated.client_enabled, dedicated.max_clients, dedicated.allocated_slots), (false, 2, 4));
        assert_eq!(dedicated.storage.len(), 4 * 0xf6f8);
        assert!(dedicated.storage.iter().all(|byte| *byte == 0));
        assert_eq!(initialize_server_slots(&args(&[b"-listen", b"99"])).unwrap().max_clients, 32);
        assert_eq!(initialize_server_slots(&args(&[b"-listen", b"bad"])).unwrap().max_clients, 16);
        assert_eq!(initialize_server_slots(&args(&[b"-listen"])).unwrap().max_clients, 16);
        assert_eq!(initialize_server_slots(&args(&[b"-dedicated", b"4", b"-listen"])), Err(StartupError::ConflictingServerOptions));
        assert!(matches!(initialize_server_slots(&args(&[b"-listen", b"999999999999999999999"])), Err(StartupError::UnsupportedServerCount(_))));
    }

    #[test]
    fn game_variables_defaults_flags_overrides_and_boundaries() {
        let profile = Config::parse_text(b"[Host]\nRate=5000\nDeveloper=yes\nIntro_played=1\n[Player]\nIntro_played=0\n").unwrap();
        let values = register_game_variables(&profile).unwrap();
        assert_eq!(values.len(), 20);
        assert_eq!((values[0].value.as_slice(), values[0].flags), (b"90".as_slice(), 2));
        assert_eq!((values[1].value.as_slice(), values[1].flags), (b"5000".as_slice(), 11));
        assert_eq!((values[7].value.as_slice(), values[7].flags), (b"0".as_slice(), 6));
        assert_eq!(values[14].value, b"1");
        assert_eq!(values[19].value, b"1");
        let unsupported = Config::parse_text(b"[Host]\nmaxFPS=0x40\n").unwrap();
        assert!(matches!(register_game_variables(&unsupported), Err(StartupError::UnsupportedGameVariable(_))));
    }

    #[test]
    fn game_commands_are_registered_in_original_prepend_order() {
        let profile = Config::parse_text(b"").unwrap();
        let mut system = initialize_command_system(&initialize_command_callbacks(&profile).unwrap());
        register_game_commands(&mut system);
        assert_eq!(GAME_COMMANDS.len(), 74);
        assert_eq!(system.commands.len(), 81);
        assert_eq!(system.commands[0], CommandEntry { name: b"aviplay", handler_rva: 0x19c30 });
        assert_eq!(system.commands[73], CommandEntry { name: b"status", handler_rva: 0x13e300 });
        assert_eq!(system.commands[74].name, b"wait");
        for (i, entry) in system.commands.iter().enumerate() {
            assert!(!system.commands[i + 1..].iter().any(|other| other.name == entry.name));
        }
    }

    #[test]
    fn command_system_initializes_buffer_and_prepends_commands() {
        let profile = Config::parse_text(b"").unwrap();
        let callbacks = initialize_command_callbacks(&profile).unwrap();
        let state = initialize_command_system(&callbacks);
        assert_eq!(state.buffer.len(), 0x2000);
        assert_eq!((state.used, state.bit_offset), (0, 0));
        assert_eq!(state.commands.iter().map(|command| command.name).collect::<Vec<_>>(),
            vec![b"wait".as_slice(), b"cmd", b"alias", b"echo", b"exec", b"ParseCommandLine", b"path"]);
        assert_eq!(state.commands[0].handler_rva, 0x123b50);
        assert_eq!(state.commands[6].handler_rva, 0x41f0);
    }

    #[test]
    fn console_finish_registers_variables_and_checks_timer() {
        let cfg = Config::parse_text(b"[Console]\npredict=2\nEnable=yes\n").unwrap();
        let state = finish_console(&cfg, [10, 11]).unwrap();
        assert_eq!(state.timestamps_ms, [10, 11]);
        assert!(state.predict_mode_two);
        assert_eq!(state.variables[1].value, b"0");
        assert_eq!(state.variables[2].value, b"1");
        assert_eq!(state.variables[2].flags, 3);
        assert_eq!(console_timestamp(1234, 0.001), Ok(1234));
        assert_eq!(console_timestamp(u64::MAX, 1.0), Err(StartupError::UnsupportedConsoleTimer));
        let cfg = Config::parse_text(b"[Console]\npredict=0x2\n").unwrap();
        assert!(matches!(finish_console(&cfg, [0, 0]), Err(StartupError::UnsupportedConsoleValue(_))));
    }

    #[test]
    fn console_prefix_defaults_overrides_and_bounds() {
        let default = initialize_console_prefix(&Config::parse_text(b"").unwrap()).unwrap();
        assert_eq!((default.message_lines.len(), default.lines.len(), default.history.len()), (32, 128, 64));
        assert_eq!(default.foreground, [1.0; 3]);
        assert_eq!(default.background, [0.1; 3]);
        assert_eq!((default.font, default.selection, default.input_limit), (-1, -1, 511));
        assert!(default.lines.iter().all(|line| line[0] == 0));
        let cfg = Config::parse_text(b"[Console]\nMaxLines=4\nLineMessageMax=9\nLinesHistory=2\nFont=AUTO\nForeColor=0.2 0.3 0.4\n").unwrap();
        let state = initialize_console_prefix(&cfg).unwrap();
        assert_eq!((state.message_lines.len(), state.lines.len(), state.history.len()), (3, 4, 2));
        assert_eq!(state.foreground, [0.2, 0.3, 0.4]);
        let bad = Config::parse_text(b"[Console]\nMaxLines=999999\n").unwrap();
        assert!(matches!(initialize_console_prefix(&bad), Err(StartupError::UnsupportedConsoleValue(_))));
        let bad = Config::parse_text(b"[Console]\nFont=custom\n").unwrap();
        assert!(matches!(initialize_console_prefix(&bad), Err(StartupError::UnsupportedConsoleValue(_))));
        let bad = Config::parse_text(b"[Console]\nForeColor=1 2\n").unwrap();
        assert!(matches!(initialize_console_prefix(&bad), Err(StartupError::UnsupportedConsoleValue(_))));
    }

    #[test]
    fn command_callbacks_register_default_and_host_override() {
        let empty = Config::parse_text(b"").unwrap();
        let callbacks = initialize_command_callbacks(&empty).unwrap();
        assert_eq!(callbacks.endian_flag, 0);
        assert_eq!(callbacks.callback_rvas, [0x124860, 0x124880, 0x124890, 0x1248d0, 0x1248e0, 0x124910]);
        assert_eq!(callbacks.registered.value, b"0");
        assert_eq!(callbacks.registered.flags, 2);
        assert_eq!(callbacks.command_name, b"path");
        assert_eq!(callbacks.command_handler_rva, 0x41f0);
        let configured = Config::parse_text(b"[Host]\nregistered=YES\n").unwrap();
        let callbacks = initialize_command_callbacks(&configured).unwrap();
        assert_eq!(callbacks.registered.value, b"1");
        assert_eq!(callbacks.registered.integer, 1);
        assert_eq!(callbacks.registered.flags, 3);
        let unsupported = Config::parse_text(b"[Host]\nregistered=0x10\n").unwrap();
        assert_eq!(initialize_command_callbacks(&unsupported), Err(StartupError::UnsupportedRegisteredValue(b"0x10".to_vec())));
    }

    #[test]
    fn profile_list_interns_keys_and_handles_duplicates() {
        let mut names = NameTable::default();
        names.find_or_add(b"Shine", 1).unwrap();
        let values = load_profile_list(Ok(b"[Users]\nAlice=First\nALICE=FIRST\nalice=Second\nBob=File\n"), &mut names).unwrap();
        assert_eq!(values[2].as_deref(), Some(&b"Second"[..]));
        assert_eq!(values[3].as_deref(), Some(&b"File"[..]));
        let values = load_profile_list(Ok(b"[Users]\nAlice=First\nalice=FIRST\n"), &mut names).unwrap();
        assert_eq!(values[2].as_deref(), Some(&b"First"[..]));
        assert_eq!(load_profile_list(Err(io::ErrorKind::NotFound), &mut names).unwrap(), Vec::<Option<Vec<u8>>>::new());
        assert_eq!(load_profile_list(Err(io::ErrorKind::PermissionDenied), &mut names), Err(StartupError::ProfilesReadFailed(io::ErrorKind::PermissionDenied)));
        assert_eq!(load_profile_list(Ok(b"[Users]\nx=\xe9\nX=\xea\n"), &mut names), Err(StartupError::UnsupportedProfileListComparison(b"X".to_vec())));
        assert_eq!(load_profile_list(Ok(b"[Users]\nbad=\n"), &mut names), Err(StartupError::UnsupportedProfilesLine(2)));
    }

    #[test]
    fn zero_size_does_not_call_allocator() {
        assert_eq!(allocate_wrapper::<u8>(0, |_| panic!("called allocator")), None);
    }

    #[test]
    fn forwards_size_and_result_including_failure() {
        assert_eq!(allocate_wrapper(0x9c, Some), Some(0x9c));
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

    #[test]
    fn initializes_arguments_and_detects_dedicated() {
        let split = split_winmain_command_line(b" -safe \"two words\" -DEDICATED");
        let args = initialize_arguments(&split);
        assert_eq!(&args[..5], &[b"".to_vec(), b"-safe".to_vec(), b"\"two".to_vec(), b"words\"".to_vec(), b"-DEDICATED".to_vec()]);
        assert_eq!(args.len(), 11);
        let refs = args.iter().map(Vec::as_slice).collect::<Vec<_>>();
        assert_eq!(startup::find_option(&refs, b"-dedicated"), Some(4));
        assert_eq!(initialize_arguments(&vec![b"x".to_vec(); 80]).len(), 50);
        assert_eq!(initialize_arguments(&[b"-SAFE".to_vec()]).len(), 2);
    }

    #[test]
    fn app_model_captures_directory_and_initial_fields() {
        let app = construct_app(Ok(PathBuf::from("sample"))).unwrap();
        assert_eq!(app.working_directory, PathBuf::from("sample"));
        assert_eq!(app.cleared_app_fields, [0; 5]);
        assert_eq!(construct_app(Err(io::ErrorKind::NotFound.into())), Err(StartupError::WorkingDirectoryFailed(io::ErrorKind::NotFound)));
    }

    #[test]
    fn app_initializer_restores_original_arguments_and_models_stub() {
        let args = vec![b"-safe".to_vec()];
        assert_eq!(initialize_arguments(&args).len(), 8);
        let init = begin_app_initialization(&args);
        assert_eq!(init.arguments, [b"".to_vec(), b"-safe".to_vec()]);
        assert_eq!(init.package_path, b"../Data/Shine.spk");
    }

    #[test]
    fn cpu_signature_and_flags_follow_leaf_one_bits() {
        assert_eq!(decode_cpu_features(0xffffabcd, 0), CpuFeatures { signature: 0x2bcd, flags: 0 });
        assert_eq!(decode_cpu_features(0, 1 << 23), CpuFeatures { signature: 0, flags: 2 });
        assert_eq!(decode_cpu_features(0, 1 << 25), CpuFeatures { signature: 0, flags: 8 });
        assert_eq!(decode_cpu_features(0, (1 << 23) | (1 << 25)), CpuFeatures { signature: 0, flags: 10 });
    }

    #[test]
    fn calibration_uses_low_word_wrapping_and_rejects_invalid_inputs() {
        assert_eq!(seconds_per_tick(u32::MAX - 4, 5, 1.0), Some(0.1));
        assert_eq!(seconds_per_tick(1, 1, 1.0), None);
        assert_eq!(seconds_per_tick(0, 1, 0.0), None);
        assert_eq!(seconds_per_tick(0, 1, f64::NAN), None);
        assert_eq!(seconds_per_tick(0, 1, f64::INFINITY), None);
    }

    #[test]
    fn startup_config_registers_before_directory_lookup() {
        let config = Config::parse_text(b"[Directories]\nmapspath=Custom\nCDPath=E:\n").unwrap();
        let mut names = Vec::new();
        let directories = system_startup_config(&config, |name| {
            names.push(name.to_vec());
            Ok::<_, ()>(())
        }).unwrap();
        assert_eq!(names, VIDEO_VARIABLES.map(|name| name.to_vec()));
        assert_eq!(directories.len(), 16);
        assert_eq!(directories[3], (b"MapsPath".to_vec(), b"Custom".to_vec()));
        assert_eq!(directories[15], (b"CDPath".to_vec(), b"E:".to_vec()));
        assert_eq!(directories[0].1, b"../Data/Save");
        let mut calls = 0;
        let result = system_startup_config(&config, |_| { calls += 1; Err::<(), _>("unavailable") });
        assert_eq!(result, Err("unavailable"));
        assert_eq!(calls, 1);
    }

    #[test]
    fn video_registry_registers_defaults_and_screen_overrides() {
        let config = Config::parse_text(b"[Screen]\nFullscreen=YES\nWidth=800\nGamma=1.5\n").unwrap();
        let mut registry = VideoRegistry::default();
        system_startup_config(&config, |name| registry.register(&config, name)).unwrap();
        assert_eq!(registry.variables.len(), 10);
        assert_eq!(registry.variables[0].value, b"1");
        assert_eq!(registry.variables[0].flags, 3);
        assert_eq!(registry.variables[2].flags, 0x22);
        assert_eq!(registry.variables[5].numeric, 1.5);
        assert_eq!(registry.variables[8].integer, 800);
        assert_eq!(registry.variables[9].integer, 480);
        assert!(registry.register(&config, b"vid_Width").is_err());
    }

    #[test]
    fn video_registry_rejects_unmodeled_values_without_insertion() {
        let config = Config::parse_text(b"[Screen]\nFullScreen=0x1\n").unwrap();
        let mut registry = VideoRegistry::default();
        assert!(registry.register(&config, b"vid_FullScreen").is_err());
        assert!(registry.variables.is_empty());
    }

    #[test]
    fn argument_dispatch_uses_original_arguments_and_stops_for_help() {
        assert_eq!(dispatch_startup_arguments(&[]), Ok(()));
        assert_eq!(dispatch_startup_arguments(&[b"-help".to_vec()]), Ok(()));
        let init = begin_app_initialization(&[b"-safe".to_vec(), b"-HELP".to_vec()]);
        assert_eq!(dispatch_startup_arguments(&init.arguments), Err(StartupError::MissingHelpHandler));
        let init = begin_app_initialization(&[b"-dedicated".to_vec(), b"help".to_vec()]);
        assert_eq!(dispatch_startup_arguments(&init.arguments), Ok(()));
    }

    #[test]
    fn render_device_uses_engine_configuration_or_auto() {
        let empty = Config::parse_text(b"").unwrap();
        assert_eq!(startup_render_device(&empty), b"auto");
        let config = Config::parse_text(b"[Engine]\nRenderDevice=OpenGL\n").unwrap();
        assert_eq!(startup_render_device(&config), b"OpenGL");
    }

    #[test]
    fn input_initialization_clears_state_and_stops_before_binding_callback() {
        let config = Config::parse_text(b"[Input]\nLeftArrow=+left\nShift_a=cmd\nUnknownKey=noop\n").unwrap();
        let mut state = InputState { fields: [3, 5], binding_states: vec![1, 2, 3], bindings: Vec::new() };
        assert_eq!(initialize_input(&config, &mut state), Ok(()));
        assert_eq!(state.fields, [0, 0]);
        assert_eq!(state.binding_states, [0, 0, 0]);
        assert_eq!(state.bindings, vec![
            InputBinding { key_code: 1002, modifier_mask: 0, key_name: b"leftarrow".to_vec(), command: b"+left".to_vec() },
            InputBinding { key_code: i32::from(b'a' as i8), modifier_mask: 1, key_name: b"a".to_vec(), command: b"cmd".to_vec() },
        ]);
        let empty = Config::parse_text(b"[Input]\n[Engine]\nInputDevice=DirectInput\n").unwrap();
        assert_eq!(initialize_input(&empty, &mut state), Ok(()));
        assert!(state.bindings.is_empty());
        assert_eq!(startup_input_device(&empty), b"DirectInput");
        assert_eq!(startup_input_device(&Config::parse_text(b"").unwrap()), b"auto");
    }

    #[test]
    fn msvcrt_random_candidate_has_wrapping_state_and_reseeds() {
        let mut random = MsvcrtRandom::seeded(1);
        assert_eq!([random.next_value(), random.next_value(), random.next_value()], [41, 18467, 6334]);
        assert_eq!(MsvcrtRandom::seeded(1).next_value(), 41);
        assert_eq!(MsvcrtRandom::seeded(u32::MAX).next_value(), 35);
    }

    #[test]
    fn name_table_static_entry_lookup_modes_and_bounds() {
        let mut names = NameTable::default();
        assert_eq!(names.find_or_add(b"none", 0), Ok(0));
        assert_eq!(names.find_or_add(b"Shine", 1), Ok(1));
        assert_eq!(names.find_or_add(b"SHINE", 2), Ok(1));
        assert_eq!(names.entries[1].flags, 0);
        assert_eq!(names.find_or_add(b"missing", 0), Ok(0));
        assert_eq!(names.find_or_add(b"flagged", 2), Ok(2));
        assert_eq!(names.entries[2].flags, 1);
        assert!(names.find_or_add(&[b'x'; 64], 1).is_err());
        assert!(names.find_or_add(b"\xff", 1).is_err());
        assert!(names.find_or_add(b"bad\0name", 1).is_err());
        assert_eq!(names.entries.len(), 3);
    }

    #[test]
    fn localization_selects_language_and_stores_entries_by_name() {
        let default = Config::parse_text(b"").unwrap();
        let mut names = NameTable::default();
        assert_eq!(initialize_localization(&default, Err(io::ErrorKind::NotFound), &mut names).unwrap().language, b"English");
        let result = initialize_localization(&default, Ok(b"[English]\nTitle=Hello\ntitle=HELLO\nTITLE=Bonjour\n"), &mut names).unwrap();
        assert_eq!(result.values[1], Some(b"Bonjour".to_vec()));
        assert_eq!(names.entries.len(), 2);
        let profile = Config::parse_text(b"[Engine]\nLanguage=French\n").unwrap();
        assert_eq!(initialize_localization(&profile, Ok(b"[English]\nTitle=Hello\n"), &mut names).unwrap().language, b"French");
        let result = initialize_localization(&profile, Ok(b"[FRENCH]\nTitre=Salut\n"), &mut names).unwrap();
        assert_eq!(result.values[2], Some(b"Salut".to_vec()));
        assert_eq!(initialize_localization(&default, Ok(b"[English]\nbad=\n"), &mut names), Err(StartupError::UnsupportedLocalizationLine(2)));
        assert_eq!(initialize_localization(&default, Err(io::ErrorKind::PermissionDenied), &mut names), Err(StartupError::LocalizationReadFailed(io::ErrorKind::PermissionDenied)));
        assert_eq!(initialize_localization(&default, Ok(b"[English]\nx=\xe9\nX=\xea\n"), &mut names), Err(StartupError::UnsupportedLocalizationComparison(b"X".to_vec())));
    }

    #[test]
    fn shipped_localization_when_available() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../NMG/HTT/Bin/Strings.ini");
        let Ok(bytes) = std::fs::read(path) else { return };
        let profile = Config::parse_text(b"").unwrap();
        let mut names = NameTable::default();
        let strings = initialize_localization(&profile, Ok(&bytes), &mut names).unwrap();
        let id = names.find_or_add(b"Desktop", 0).unwrap() as usize;
        assert_eq!(strings.values[id].as_deref(), Some(&b"Hired Team: Trial 1.0g"[..]));
    }

    #[test]
    fn menu_system_and_bot_definitions_match_dll_defaults() {
        let interface_ini = b"[Standart]\nCS=40\nOO=200\n";
        let bots_ini = b"[Bots]\nTotalBots=12\n[Bot0]\nName=Alpha\nRunName=alpha\nDesc=Scout\nPicture=p0\nEasy=1\nMedium=2\nHard=3\n";
        let profile = Config::parse_text(b"[p41]\nName=CustomCon\n").unwrap();
        let state = initialize_menu_system(Some(interface_ini), Some(bots_ini), &profile);
        assert!(state.initialized);
        assert_eq!((state.cs, state.os, state.co, state.oo, state.qs, state.qo), (40, 60, 71, 200, 60, 71));
        assert_eq!(state.console_name, b"CustomCon");
        assert_eq!(state.receiver_size, 0x688);
        assert_eq!(state.receiver_tint, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(state.total_bots, 12);
        assert_eq!(state.bots.len(), 10);
        assert_eq!(state.bots[0].name, b"Alpha");
        assert_eq!(state.bots[0].hard, b"3");

        let default_state = initialize_menu_system(None, None, &Config::parse_text(b"").unwrap());
        assert_eq!((default_state.cs, default_state.os, default_state.co, default_state.oo, default_state.qs, default_state.qo), (60, 60, 71, 141, 60, 71));
        assert_eq!(default_state.console_name, b"Comnsole");
        assert!(default_state.bots.is_empty());
    }

    #[test]
    fn command_buffer_executes_unquoted_semicolons_and_newlines() {
        let mut buf = b"echo \"a;b\";next\nstop;after".to_vec();
        let mut ran = Vec::new();
        let count = execute_pending_commands(&mut buf, |cmd| {
            ran.push(cmd.to_vec());
            cmd != b"stop"
        });
        assert_eq!(count, 3);
        assert_eq!(ran, vec![b"echo \"a;b\"".to_vec(), b"next".to_vec(), b"stop".to_vec()]);
        assert_eq!(buf, b"after");
    }

    #[test]
    fn display_mode_mci_and_engine_frame_step_match_dll() {
        let mut mode = VideoDisplayModeState {
            width: 320,
            height: 200,
            bpp: 19,
            fullscreen: true,
            fullscreen_dirty: false,
            width_dirty: true,
            height_dirty: false,
            bpp_dirty: true,
        };
        assert!(apply_changed_display_mode(&mut mode));
        assert_eq!((mode.width, mode.height, mode.bpp), (512, 384, 16));
        assert!(!apply_changed_display_mode(&mut mode));

        let mut frame = EngineFrameState {
            timer: FrameTimer::new(),
            input_queue: InputEventQueue::default(),
            command_buffer: b"echo hi".to_vec(),
            display_mode: mode,
            net_callbacks: vec![ScheduledNetCallback { due_time: 0.0, id: 7 }],
            server: ServerFrameState::default(),
            client: ClientFrameState::default(),
            mci: MciPlaybackState {
                initialized: true,
                last_volume: 1.0,
                mixer_enabled: true,
                min_volume: 0.1,
            },
            total_time: 0.0,
            frame_count: 0,
            server_active: false,
            dedicated: true,
        };
        let mut ran = Vec::new();
        assert!(run_engine_frame(&mut frame, 0.02, false, 0.0, 0, 0.0, |cmd| {
            ran.push(cmd.to_vec());
            true
        }));
        assert_eq!(ran, vec![b"echo hi".to_vec()]);
        assert!(frame.net_callbacks.is_empty());
        assert_eq!(frame.frame_count, 1);
        assert_eq!(frame.mci.last_volume, 0.1);
        assert!(frame.total_time > 0.0);
    }

    #[test]
    fn input_dispatch_net_callbacks_and_client_frame_match_dll() {
        let mut queue = InputEventQueue {
            events: vec![
                QueuedInputEvent::KeyDown { key: 0x31, modifiers: 0 },
                QueuedInputEvent::MouseButtonDown { x: 1, y: 2, button: 0, modifiers: 2 },
                QueuedInputEvent::MouseMove { dx: 5, dy: -3 },
            ],
            inhibit_digit_keys: true,
            ..InputEventQueue::default()
        };
        let actions = dispatch_queued_input_events(&mut queue, &[(0x31, 0), (0x403, 2)]);
        assert_eq!(
            actions,
            vec![
                DispatchedInputAction::Binding { slot: 0x403, pressed: true },
                DispatchedInputAction::MouseMotionAxes { dx: 5, dy: -3 },
            ]
        );

        let mut cbs = vec![
            ScheduledNetCallback { due_time: 1.0, id: 1 },
            ScheduledNetCallback { due_time: 3.0, id: 2 },
        ];
        let (fired, poll) = run_scheduled_network_callbacks(2.0, &mut cbs, true, false);
        assert_eq!(fired, vec![1]);
        assert!(poll);
        assert_eq!(cbs.len(), 1);

        let mut client = ClientFrameState {
            client_mode: 2,
            game_state: 3,
            timeout_threshold: 0.25,
            ..ClientFrameState::default()
        };
        for _ in 0..5 {
            assert_eq!(
                run_client_frame_and_poll_server(&mut client, 0.5),
                ClientFrameOutcome::Updated { timed_out_warning: true }
            );
        }
        assert_eq!(
            run_client_frame_and_poll_server(&mut client, 0.5),
            ClientFrameOutcome::TimedOutDisconnect
        );
    }

    #[test]
    fn command_execute_server_frame_and_match_limits_match_dll() {
        let mut buf = b"tail".to_vec();
        let mut cvars = vec![(b"sv_gravity".to_vec(), b"800".to_vec())];
        assert_eq!(
            execute_command_text(b"  ", &[b"quit"], &[], &mut cvars, &mut buf),
            CommandExecutionOutcome::Empty
        );
        assert_eq!(
            execute_command_text(b"QUIT", &[b"quit"], &[], &mut cvars, &mut buf),
            CommandExecutionOutcome::ExecutedCommand { name: b"quit".to_vec(), argc: 1 }
        );
        assert_eq!(
            execute_command_text(b"jump", &[], &[(b"jump", b"+moveup")], &mut cvars, &mut buf),
            CommandExecutionOutcome::ExpandedAlias { name: b"jump".to_vec(), body: b"+moveup".to_vec() }
        );
        assert_eq!(buf, b"+moveup\ntail");
        assert_eq!(
            execute_command_text(b"SV_GRAVITY \"400\"", &[], &[], &mut cvars, &mut buf),
            CommandExecutionOutcome::UpdatedCvar { name: b"sv_gravity".to_vec(), value: b"400".to_vec() }
        );
        assert_eq!(
            execute_command_text(b"missing", &[], &[], &mut cvars, &mut buf),
            CommandExecutionOutcome::UnknownCommand(b"missing".to_vec())
        );

        let mut server = ServerFrameState {
            active_clients: 1,
            menu_open: true,
            rules: MatchRulesState {
                mode: MatchMode::TeamDeathmatch,
                frag_limit: 20,
                time_limit_minutes: 5.0,
                player_scores: vec![(1, 12), (1, 9), (2, 10)],
                ..MatchRulesState::default()
            },
            ..ServerFrameState::default()
        };
        let paused = run_server_frame(&mut server, 1.0);
        assert!(paused.paused);
        assert!(!paused.simulated_world);
        assert_eq!(server.tick_count, 0);
        assert_eq!((server.rules.blue_score, server.rules.red_score), (21, 10));
        assert!(server.rules.frag_or_capture_limit_hit);

        server.menu_open = false;
        let step = run_server_frame(&mut server, 300.0);
        assert!(!step.paused);
        assert!(step.simulated_world);
        assert!(step.published_master_status);
        assert!(server.rules.time_limit_hit);
    }

    #[test]
    fn server_object_frame_snapshot_time_and_client_game_match_dll() {
        let mut objs = vec![
            ServerObjectEntry {
                active: true,
                pending_destroy: true,
                is_primary_owner: true,
                spawn_time: 0.0,
                movetype: 10,
                remove_on_ttl: false,
                think_count: 0,
            },
            ServerObjectEntry {
                active: true,
                pending_destroy: false,
                is_primary_owner: true,
                spawn_time: 0.0,
                movetype: 0x30,
                remove_on_ttl: true,
                think_count: 0,
            },
            ServerObjectEntry {
                active: true,
                pending_destroy: false,
                is_primary_owner: true,
                spawn_time: 0.4,
                movetype: 5,
                remove_on_ttl: false,
                think_count: 0,
            },
        ];
        let (destroyed, thought) = run_server_object_frame(&mut objs, 0.5);
        assert_eq!((destroyed, thought), (2, 1));
        assert!(!objs[0].active);
        assert!(!objs[1].active);
        assert_eq!(objs[1].movetype, 0x20);
        assert_eq!(objs[2].think_count, 1);

        let mut game_state = 3;
        let mut demo_base = 0.0;
        let mut timing = ClientSnapshotTiming {
            new_snapshot_received: true,
            last_packet_server_time: 12.0,
            real_time: 2.0,
            ..ClientSnapshotTiming::default()
        };
        assert_eq!(
            update_client_server_time_from_snapshots(2, &mut game_state, 2.5, &mut demo_base, &mut timing),
            SnapshotTimeOutcome::EnteredGameState
        );
        assert_eq!((game_state, demo_base, timing.server_time_delta), (4, 12.0, 10.0));
        assert_eq!(
            update_client_server_time_from_snapshots(2, &mut game_state, 2.5, &mut demo_base, &mut timing),
            SnapshotTimeOutcome::Updated { extrapolated_warning: true }
        );
        assert_eq!(timing.snapshot_server_time, 12.5);

        let mut cg = ClientGameState {
            loaded: true,
            snapshot_valid: false,
            disconnect_pending: 0x1b,
            stereo_enabled: true,
            ..ClientGameState::default()
        };
        let mut cmd_buf = Vec::new();
        update_client_game_frame(&mut cg, 2, 4, 0.016, &mut cmd_buf);
        assert!(!cg.active);
        assert_eq!(cg.render_passes, 2);
        assert_eq!(cg.frame_count, 1);
        assert_eq!(cmd_buf, b"disconnect\n");
    }

    #[test]
    fn render_layers_and_main_loop_match_dll() {
        let mut layers = ClientRenderLayersState {
            renderer_ready: true,
            skip_if_movie: true,
            view_enabled: true,
            hud_enabled: true,
            overlay_2d_enabled: false,
            avi_recording: false,
            warmup_frames: 0,
            paused: true,
        };
        let skipped = plan_render_frame_layers(&mut layers, 0x2);
        assert!(!skipped.rendered);
        let plan = plan_render_frame_layers(&mut layers, 0x1 | 0x4 | 0x8);
        assert!(plan.rendered);
        assert!(plan.render_view);
        assert_eq!(plan.warmup_step, Some(0));
        assert!(plan.draw_interface);
        assert!(plan.draw_menu);
        assert!(plan.draw_pause_overlay);
        assert!(!layers.skip_if_movie);

        let mut loop_state = MainLoopState {
            active: false,
            fullscreen: false,
            ..MainLoopState::default()
        };
        let mut engine = EngineFrameState {
            timer: FrameTimer::new(),
            input_queue: InputEventQueue::default(),
            command_buffer: b"echo tick".to_vec(),
            display_mode: VideoDisplayModeState::default(),
            net_callbacks: Vec::new(),
            server: ServerFrameState::default(),
            client: ClientFrameState::default(),
            mci: MciPlaybackState {
                initialized: false,
                last_volume: 0.0,
                mixer_enabled: false,
                min_volume: 0.0,
            },
            total_time: 0.0,
            frame_count: 0,
            server_active: false,
            dedicated: false,
        };
        let mut now = 0.0;
        let mut ran = Vec::new();
        run_main_loop(
            &mut loop_state,
            &mut engine,
            Some(3),
            |st, _| {
                if st.frames_run == 2 {
                    st.quit_requested = true;
                }
            },
            || {
                now += 0.02;
                now
            },
            |cmd| {
                ran.push(cmd.to_vec());
                true
            },
        );
        assert_eq!(loop_state.frames_run, 2);
        assert_eq!(loop_state.idle_waits, 2);
        assert_eq!(ran, vec![b"echo tick".to_vec()]);
    }
}
