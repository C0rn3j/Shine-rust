//! Video, directory, input, game, network, server, screen, client, and sound cvar registries.

use crate::engine::startup::Config;
use super::*;

pub(super) const VIDEO_VARIABLES: [&[u8]; 10] = [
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


// Name/handler pairs in call order from RegisterGameCommands (10144900).
pub(super) const GAME_COMMANDS: &[(&[u8], u32)] = &[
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


const GAME_VARIABLES: &[(&[u8], &[u8], u32)] = &[
    (b"maxFPS", b"90", 0), (b"Rate", b"3000", 8), (b"Snaps", b"20", 8),
    (b"FilterTime", b"0", 0), (b"ShowActivate", b"0", 0), (b"ShowTrace", b"0", 0),
    (b"Log", b"0", 0), (b"FragLimit", b"0", 4), (b"CaptureLimit", b"0", 4),
    (b"TimeLimit", b"0", 4), (b"TeamPlay", b"0", 0), (b"NoExit", b"0", 0),
    (b"Skill", b"1", 0), (b"PointsOfVictory", b"100", 4), (b"Developer", b"0", 0),
    (b"fpu_precision", b"1", 0), (b"Pausable", b"1", 0), (b"temp1", b"0", 0),
    (b"write_orgs", b"0", 0), (b"Intro_played", b"0", 0),
];

pub(crate) fn game_variable_default_i32(name: &[u8]) -> Option<i32> {
    let (_, value, _) = GAME_VARIABLES.iter().find(|(key, _, _)| key.eq_ignore_ascii_case(name))?;
    std::str::from_utf8(value).ok()?.parse().ok()
}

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


pub(super) const SERVER_VARIABLES: &[(&[u8], &[u8], f32)] = &[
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

/// `ECvarFlags` bit definitions matching `ShineEng.dll` (`0x10125bb0`, `0x10058410`).
pub const CVAR_NONE: u32 = 0;
pub const CVAR_FROM_CONFIG: u32 = 0x0001;
pub const CVAR_MODIFIED: u32 = 0x0002;
pub const CVAR_USERINFO: u32 = 0x0008;
pub const CVAR_SNAPSHOT_INFO: u32 = 0x0400;
/// Persisted in `CServer.sve` by `CServer::ServerWriteSaveGameFiles` (`0x10058410`).
/// Not yet named in Ghidra's `ECvarFlags` enum (avoiding delete+recreate #722 risk).
pub const CVAR_SAVEGAME: u32 = 0x1000;

/// Four cvars written unconditionally in `CServer.sve` header (`0x10058410` / `0x10058730`).
pub const SAVEGAME_EXPLICIT_CVARS: [&[u8]; 4] = [
    b"sv_RuleProfile",
    b"sv_gametype",
    b"sv_ruletask",
    b"sv_ruletasknum",
];

pub(super) const SERVER_RULE_VARIABLES: &[(&[u8], &[u8], f32, u32)] = &[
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

pub(super) fn build_unsectioned_variables(defs: &[(&[u8], &[u8], f32, u32)]) -> Vec<VideoVariable> {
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

