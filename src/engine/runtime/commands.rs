//! Console callbacks, command registry, tokenizer, and buffered command execution.

use crate::engine::startup::Config;
use super::config_vars::GAME_COMMANDS;
use super::*;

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
pub(super) fn console_counter() -> u64 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::_rdtsc;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::_rdtsc;
    unsafe { _rdtsc() }
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub(super) fn console_counter() -> u64 {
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


/// Fresh-state registration; handlers remain non-callable original RVAs.
pub fn register_game_commands(system: &mut CommandSystem) {
    for &(name, handler_rva) in GAME_COMMANDS {
        system.commands.insert(0, CommandEntry { name, handler_rva });
    }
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

pub(crate) fn tokenize_console_command(line: &[u8]) -> Vec<Vec<u8>> {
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

