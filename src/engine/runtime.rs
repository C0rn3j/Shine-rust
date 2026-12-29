//! First native startup boundary, not a complete engine implementation.

use std::{fmt, io};
use crate::engine::startup;

/// Run the native startup path with a console diagnostic on failure.
pub fn run() {
    // Native executables use the host's already-parsed arguments. The
    // DLL-backed Windows launcher supplies WinMain's raw bytes separately.
    let args = std::env::args_os().skip(1)
        .map(|arg| arg.to_string_lossy().as_bytes().to_vec()).collect::<Vec<_>>();
    run_with_args(&args);
}

/// Run the native startup path with pre-filtered arguments.
pub fn run_with_args(args: &[Vec<u8>]) {
    eprintln!("Shine: experimental native {} startup (no game DLLs)", std::env::consts::OS);
    if let Err(error) = attempt(args) {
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


mod commands;
mod config_vars;
mod game_loop;
mod platform;
mod subsystems;
#[cfg(test)]
mod tests;

pub use commands::*;
pub(crate) use commands::tokenize_console_command;
pub use config_vars::*;
pub(crate) use config_vars::game_variable_default_i32;
pub use game_loop::*;
pub use platform::*;
pub use subsystems::*;
use platform::{raw_process_command_line, startup_clock};
use commands::console_counter;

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
    let _intro_movies = select_intro_movies(&selected_profile, dedicated);
    #[cfg(all(feature = "frontend", any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let has_data = std::path::Path::new("Data").is_dir() || std::path::Path::new("../Data").is_dir();
        let wants_window = args.iter().any(|arg| arg == b"--window" || arg == b"--sdl3")
            || (!dedicated && has_data);
        if wants_window && !dedicated {
            let native_intro_movies: &[&str] = if dedicated {
                &[]
            } else {
                &["aviplay intronmg.avi full", "aviplay introhtt.avi full"]
            };
            let mut engine_state = EngineFrameState {
                timer: FrameTimer::new(),
                input_queue: InputEventQueue::default(),
                command_buffer: Vec::new(),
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
            match crate::frontend::sdl3_window::run_native_sdl3_window("Shine 2", &mut engine_state, native_intro_movies) {
                Ok(frames) => {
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

