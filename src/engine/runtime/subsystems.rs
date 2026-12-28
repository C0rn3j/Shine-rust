//! Network, server rules/state, intro movies, CD audio, HUD, bots, menu, and shutdown subsystems.

use crate::engine::startup::{self, Config};
use super::config_vars::{SERVER_RULE_VARIABLES, SERVER_VARIABLES, build_unsectioned_variables};
use super::*;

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
#[allow(dead_code)]
pub(super) fn mark_intro_played_in_ini(profile_name: &[u8]) {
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

