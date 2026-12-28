use std::io;

use super::{object_state, snapshot};

pub(super) const MAX_MESSAGE: usize = 0x2000;
pub(super) const MAX_ASSEMBLED: usize = 0x2000;

/// Bounded, least-significant-bit-first message cursor. A failed read does not
/// advance it. The original signed bit-count behavior is intentionally not
/// emulated here; interpret signed fields according to their actual use.
pub struct BitReader<'a> {
    data: &'a [u8],
    bit: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self { Self { data, bit: 0 } }

    pub fn read_bits(&mut self, width: u8) -> io::Result<u32> {
        let end = self.bit.checked_add(width as usize)
            .filter(|&end| width <= 32 && end <= self.data.len().saturating_mul(8))
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "truncated message bits"))?;
        let mut value = 0u32;
        for i in 0..width as usize {
            value |= (((self.data[(self.bit + i) / 8] >> ((self.bit + i) % 8)) & 1) as u32) << i;
        }
        self.bit = end;
        Ok(value)
    }

    /// String reads skip the partial byte and one additional byte, matching
    /// the original's already-advanced byte position when bit_offset != 0.
    pub fn read_string(&mut self) -> io::Result<&'a [u8]> {
        let start = self.bit.div_ceil(8) + usize::from(self.bit % 8 != 0);
        let tail = self.data.get(start..)
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "truncated string"))?;
        let length = tail.iter().position(|&b| b == 0)
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "unterminated string"))?;
        self.bit = (start + length + 1) * 8;
        Ok(&tail[..length])
    }
}

/// Prefix of opcode 6's game context. Strings are kept as bytes because the
/// original protocol does not guarantee UTF-8. Sound/effect tables and the
/// remaining context fields are not decoded by this partial parser.
#[derive(Debug, PartialEq)]
pub struct GameContextPrefix<'a> {
    pub version: f32,
    pub reset_mode: i16,
    pub max_clients: u8,
    pub game_type: u8,
    pub game_mode: u32,
    pub level_description: &'a [u8],
    pub models: Vec<&'a [u8]>,
}

pub fn parse_game_context_prefix<'a>(reader: &mut BitReader<'a>) -> io::Result<GameContextPrefix<'a>> {
    let version = f32::from_bits(reader.read_bits(32)?);
    let reset_mode = reader.read_bits(16)? as u16 as i16;
    let max_clients = reader.read_bits(8)? as u8;
    let game_type = reader.read_bits(8)? as u8;
    let game_mode = reader.read_bits(32)?;
    let level_description = reader.read_string()?;
    let mut models = Vec::new();
    loop {
        let name = reader.read_string()?;
        if name.is_empty() { break }
        models.push(name);
    }
    Ok(GameContextPrefix { version, reset_mode, max_clients, game_type, game_mode, level_description, models })
}

/// The tail is passed to RendOGL::ConfigureWorldFogAndResetLightmaps.
#[derive(Debug, PartialEq)]
pub struct GameContext<'a> {
    pub prefix: GameContextPrefix<'a>,
    pub sounds: Vec<&'a [u8]>,
    pub effects: Vec<(&'a [u8], u32)>,
    pub variables: Vec<(&'a [u8], &'a [u8])>,
    pub fog_mode: &'a [u8],
    pub fog_color: [f32; 3],
    pub fog_density_or_distance: f32,
}

pub fn parse_game_context<'a>(reader: &mut BitReader<'a>) -> io::Result<GameContext<'a>> {
    let prefix = parse_game_context_prefix(reader)?;
    let mut sounds = Vec::new();
    loop {
        let name = reader.read_string()?;
        if name.is_empty() { break }
        sounds.push(name);
    }

    // Both counts are signed in the original. Reject negative values and
    // impossible counts before allocating or iterating over untrusted input.
    let effect_count = reader.read_bits(32)? as i32;
    let remaining = reader.data.len().saturating_sub(reader.bit.div_ceil(8));
    if effect_count < 0 || effect_count as usize > remaining / 5 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid effect count"));
    }
    let mut effects = Vec::with_capacity(effect_count as usize);
    for _ in 0..effect_count {
        effects.push((reader.read_string()?, reader.read_bits(32)?));
    }
    let variable_count = reader.read_bits(16)? as u16 as i16;
    let remaining = reader.data.len().saturating_sub(reader.bit.div_ceil(8));
    if variable_count < 0 || variable_count as usize > remaining / 2 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid variable count"));
    }
    let mut variables = Vec::with_capacity(variable_count as usize);
    for _ in 0..variable_count {
        variables.push((reader.read_string()?, reader.read_string()?));
    }
    let fog_mode = reader.read_string()?;
    let mut fog_color = [0.0; 3];
    for value in &mut fog_color {
        *value = f32::from_bits(reader.read_bits(32)?);
    }
    let fog_density_or_distance = f32::from_bits(reader.read_bits(32)?);
    Ok(GameContext { prefix, sounds, effects, variables, fog_mode, fog_color, fog_density_or_distance })
}

/// Opcode 0x18 accumulates a fragment; opcode 0x19 finishes it. The caller
/// must parse any remaining commands in the current packet before the returned
/// assembled bytes, as the DLL appends them to the incoming message.
#[derive(Default)]
pub struct FragmentAssembler {
    bytes: Vec<u8>,
}

impl FragmentAssembler {
    pub fn push(&mut self, final_fragment: bool, fragment: &[u8]) -> io::Result<Option<Vec<u8>>> {
        if fragment.len() > MAX_ASSEMBLED.saturating_sub(self.bytes.len()) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "assembled message too large"));
        }
        self.bytes.extend_from_slice(fragment);
        Ok(final_fragment.then(|| std::mem::take(&mut self.bytes)))
    }
}

/// Server commands in the 7.00 protocol.
/// Text and names retain their original byte encoding.
#[derive(Debug, PartialEq)]
pub enum ServerEvent<'a> {
    Disconnect,
    ProtocolVersion(u32),
    Text { channel: u8, level: u8, text: &'a [u8] },
    Command(&'a [u8]),
    Context(GameContext<'a>),
    NamedSound { flags: u8, name: &'a [u8], volume: u8 },
    PositionalSound(PositionalSound),
    SoundControl { flags: u8, object: Option<i16>, parameter: Option<u8> },
    ServerVariables(&'a [u8]),
    ModelName(&'a [u8]),
    SoundName(&'a [u8]),
    Baseline(object_state::ObjectDelta),
    Snapshot(snapshot::Snapshot),
    ColorTable { index: u8, value: &'a [u8] },
    PlayerName { index: u8, name: &'a [u8] },
    PlayerTime { index: u8, time: f32 },
    PlayerScore { client: i16, index: u8, score: i16, ping: f32 },
    PlayerTeam { index: u8, team: u8, client: i16 },
    MissionResult { text: &'a [u8], result: i16 },
    CenterPrint { text: &'a [u8], duration: Option<f32> },
    Help,
    Pause(u8),
    Signon(u8),
}

#[derive(Debug, PartialEq)]
pub struct PositionalSound {
    pub flags: u8,
    pub sound_index: i16,
    pub object: Option<i16>,
    /// Vector meanings and additional parameter names remain unverified.
    pub vector_a: Option<[f32; 3]>,
    pub vector_b: Option<[f32; 3]>,
    pub vector_c: Option<[f32; 3]>,
    pub parameter_08: Option<u8>,
    pub parameter_20: Option<u8>,
    pub parameter_40: Option<u8>,
}

pub(super) fn read_sound_vector(reader: &mut BitReader<'_>, fixed24: bool) -> io::Result<[f32; 3]> {
    let mut vector = [0.0; 3];
    for value in &mut vector {
        let integer = reader.read_bits(16)? as u16 as i16;
        *value = if fixed24 {
            integer as f32 + reader.read_bits(8)? as f32 / 256.0
        } else {
            integer as f32 / 64.0
        };
    }
    Ok(vector)
}

/// Incremental decoder for packed server commands.
/// It deliberately refuses unsupported opcodes instead of losing alignment.
#[derive(Default)]
pub struct ServerMessageDecoder {
    fragments: FragmentAssembler,
    snapshots: snapshot::SnapshotDecoder,
}

impl ServerMessageDecoder {
    /// Decode one network payload (without its transport header). A completed
    /// fragment assembly is appended after the payload's remaining commands.
    /// Events already delivered before an error are not rolled back; discard
    /// the decoder after an error rather than retrying the same payload.
    pub fn decode(
        &mut self,
        payload: &[u8],
        mut emit: impl for<'a> FnMut(ServerEvent<'a>),
    ) -> io::Result<()> {
        if payload.len() > MAX_MESSAGE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "server message too large"));
        }
        let mut bytes = payload.to_vec();
        let mut position = 0;
        while position < bytes.len() * 8 {
            let mut reader = BitReader { data: &bytes, bit: position };
            let opcode = reader.read_bits(8)? as u8;
            let mut completed = None;
            match opcode {
                1 => {},
                0x1b => {
                    if reader.bit % 8 != 0 {
                        reader.bit = (reader.bit.div_ceil(8) + 1) * 8;
                    }
                },
                2 => emit(ServerEvent::Disconnect),
                3 => emit(ServerEvent::ProtocolVersion(reader.read_bits(32)?)),
                4 => {
                    let channel = reader.read_bits(8)? as u8;
                    let level = reader.read_bits(8)? as u8;
                    emit(ServerEvent::Text { channel, level, text: reader.read_string()? });
                }
                5 => emit(ServerEvent::Command(reader.read_string()?)),
                6 => {
                    let context = parse_game_context(&mut reader)?;
                    self.snapshots = snapshot::SnapshotDecoder::default();
                    emit(ServerEvent::Context(context));
                }
                7 => {
                    let index = reader.read_bits(8)? as u8;
                    emit(ServerEvent::ColorTable { index, value: reader.read_string()? });
                }
                8 => {
                    let index = reader.read_bits(8)? as u8;
                    emit(ServerEvent::PlayerName { index, name: reader.read_string()? });
                }
                9 => {
                    let index = reader.read_bits(8)? as u8;
                    emit(ServerEvent::PlayerTime { index, time: f32::from_bits(reader.read_bits(32)?) });
                }
                10 => {
                    let client = reader.read_bits(16)? as u16 as i16;
                    let index = reader.read_bits(8)? as u8;
                    let score = reader.read_bits(16)? as u16 as i16;
                    let ping = f32::from_bits(reader.read_bits(32)?);
                    emit(ServerEvent::PlayerScore { client, index, score, ping });
                }
                0x0b => {
                    let flags = reader.read_bits(8)? as u8;
                    let sound_index = reader.read_bits(16)? as u16 as i16;
                    let object = if flags & 0x80 != 0 { Some(reader.read_bits(16)? as u16 as i16) } else { None };
                    let vector_a = if flags & 1 != 0 { Some(read_sound_vector(&mut reader, true)?) } else { None };
                    let vector_b = if flags & 2 != 0 { Some(read_sound_vector(&mut reader, true)?) } else { None };
                    let vector_c = if flags & 4 != 0 { Some(read_sound_vector(&mut reader, false)?) } else { None };
                    let parameter_08 = if flags & 8 != 0 { Some(reader.read_bits(8)? as u8) } else { None };
                    let parameter_20 = if flags & 0x20 != 0 { Some(reader.read_bits(8)? as u8) } else { None };
                    let parameter_40 = if flags & 0x40 != 0 { Some(reader.read_bits(8)? as u8) } else { None };
                    emit(ServerEvent::PositionalSound(PositionalSound {
                        flags, sound_index, object, vector_a, vector_b, vector_c,
                        parameter_08, parameter_20, parameter_40,
                    }));
                }
                0x0c => {
                    let flags = reader.read_bits(8)? as u8;
                    let object = if flags & 0x80 != 0 { Some(reader.read_bits(16)? as u16 as i16) } else { None };
                    let parameter = if flags & 0x40 != 0 { Some(reader.read_bits(8)? as u8) } else { None };
                    emit(ServerEvent::SoundControl { flags, object, parameter });
                }
                0x0d => {
                    let flags = reader.read_bits(8)? as u8;
                    let name = reader.read_string()?;
                    let volume = if flags & 0x20 != 0 { reader.read_bits(8)? as u8 } else { 255 };
                    emit(ServerEvent::NamedSound { flags, name, volume });
                }
                0x0f => {
                    let index = reader.read_bits(8)? as u8;
                    let team = reader.read_bits(8)? as u8;
                    let client = reader.read_bits(16)? as u16 as i16;
                    emit(ServerEvent::PlayerTeam { index, team, client });
                }
                0x10 => emit(ServerEvent::ServerVariables(reader.read_string()?)),
                0x11 => {
                    let number = reader.read_bits(10)? as u16;
                    let delta = object_state::read_delta(&mut reader, number, None)?;
                    self.snapshots.install_baseline(&delta);
                    emit(ServerEvent::Baseline(delta));
                }
                0x12 => emit(ServerEvent::Pause(reader.read_bits(8)? as u8)),
                0x13 => emit(ServerEvent::Signon(reader.read_bits(8)? as u8)),
                0x14 | 0x15 => {
                    let duration = if opcode == 0x15 {
                        Some(f32::from_bits(reader.read_bits(32)?))
                    } else { None };
                    emit(ServerEvent::CenterPrint { text: reader.read_string()?, duration });
                }
                0x17 => emit(ServerEvent::Help),
                0x16 => {
                    let text = reader.read_string()?;
                    let result = reader.read_bits(16)? as u16 as i16;
                    emit(ServerEvent::MissionResult { text, result });
                }
                0x1c => emit(ServerEvent::ModelName(reader.read_string()?)),
                0x1d => emit(ServerEvent::SoundName(reader.read_string()?)),
                0x1a => {
                    let snapshot = self.snapshots.read(&mut reader)?;
                    emit(ServerEvent::Snapshot(snapshot));
                    if reader.bit % 8 != 0 {
                        reader.bit = (reader.bit.div_ceil(8) + 1) * 8;
                    }
                }
                0x18 | 0x19 => {
                    let length = reader.read_bits(16)? as u16 as i16;
                    if length < 0 {
                        return Err(io::Error::new(io::ErrorKind::InvalidData, "negative fragment length"));
                    }
                    if reader.bit % 8 != 0 {
                        return Err(io::Error::new(io::ErrorKind::Unsupported, "unaligned fragment"));
                    }
                    let start = reader.bit / 8;
                    let end = start.checked_add(length as usize)
                        .filter(|&end| end <= reader.data.len())
                        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "truncated fragment"))?;
                    completed = self.fragments.push(opcode == 0x19, &reader.data[start..end])?;
                    reader.bit = end * 8;
                }
                _ => return Err(io::Error::new(io::ErrorKind::Unsupported,
                    format!("unsupported server opcode 0x{opcode:02x} at bit {position}"))),
            }
            position = reader.bit;
            if let Some(assembled) = completed {
                if assembled.len() > MAX_MESSAGE.saturating_sub(bytes.len()) {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "expanded server message too large"));
                }
                bytes.extend_from_slice(&assembled);
            }
        }
        Ok(())
    }
}

