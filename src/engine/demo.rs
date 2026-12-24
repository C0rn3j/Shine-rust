//! Bounded framing and partial protocol decoding for original SDM recordings.

use std::io::{self, Read};

pub mod player_state;
pub mod object_state;
pub mod fire;
pub mod impact;
pub mod death;
pub mod snapshot;

const MAX_MESSAGE: usize = 0x2000;
const MAX_ASSEMBLED: usize = 0x2000;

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

fn read_sound_vector(reader: &mut BitReader<'_>, fixed24: bool) -> io::Result<[f32; 3]> {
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

/// One recorded receive attempt. Empty attempts are significant and must not
/// be confused with the end of the file.
#[derive(Debug, PartialEq, Eq)]
pub enum DemoRecord {
    Empty,
    Message(Vec<u8>),
}

pub struct DemoReader<R> {
    input: R,
    /// Opaque first word; its meaning is not established.
    pub header: u32,
}

impl<R: Read> DemoReader<R> {
    pub fn new(mut input: R) -> io::Result<Self> {
        let mut header = [0; 4];
        input.read_exact(&mut header)?;
        Ok(Self { input, header: u32::from_le_bytes(header) })
    }

    /// Return None only at a clean record boundary at EOF.
    pub fn next_record(&mut self) -> io::Result<Option<DemoRecord>> {
        let mut length = [0; 4];
        loop {
            match self.input.read(&mut length[..1]) {
                Ok(0) => return Ok(None),
                Ok(_) => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        self.input.read_exact(&mut length[1..])?;
        let length = u32::from_le_bytes(length) as usize;
        if length == 0 {
            return Ok(Some(DemoRecord::Empty));
        }
        if length > MAX_MESSAGE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid SDM message length"));
        }
        let mut message = vec![0; length];
        self.input.read_exact(&mut message)?;
        Ok(Some(DemoRecord::Message(message)))
    }
}

/// One receive-poll batch ended by an empty record, or playback termination.
#[derive(Debug, PartialEq, Eq)]
pub enum DemoPoll { FrameBoundary, Finished }

/// Streaming demo session. Empty records delimit receive-poll batches, not
/// fixed-duration frames. The caller supplies real-time pacing and rendering.
pub struct DemoSession<R> {
    reader: DemoReader<R>,
    decoder: ServerMessageDecoder,
    finished: bool,
}

/// Approximate real-time playback driven by recorded snapshot timestamps.
pub struct DemoPlayer<R> {
    session: DemoSession<R>,
    queued: std::collections::VecDeque<PlaybackEvent>,
    finished: bool,
    clock: Option<f64>,
    first_time: Option<f32>,
    timedemo_base: Option<f32>,
    fire: fire::FireState,
    deaths: death::Deaths,
    sounds: DemoSoundCatalog,
    models: DemoModelCatalog,
    effects: Vec<Vec<u8>>,
}

#[derive(Default)]
struct DemoModelCatalog {
    names: Vec<String>,
    pending: Vec<String>,
}

impl DemoModelCatalog {
    fn context(&mut self, names: &[&[u8]]) {
        self.names = names.iter().map(|name| String::from_utf8_lossy(name).into_owned()).collect();
        self.names.append(&mut self.pending);
    }

    fn add(&mut self, name: &[u8]) {
        if name.is_empty() { return; }
        let name = String::from_utf8_lossy(name).into_owned();
        if self.names.is_empty() { self.pending.push(name); } else { self.names.push(name); }
    }

    fn get(&self, index: u8) -> Option<&str> {
        if index == 0 { return None; }
        self.names.get(index as usize).map(String::as_str)
    }
}

#[derive(Default)]
struct DemoSoundCatalog {
    names: Vec<String>,
    pending: Vec<String>,
}

impl DemoSoundCatalog {
    fn context(&mut self, names: &[&[u8]]) {
        self.names = names.iter().map(|name| String::from_utf8_lossy(name).into_owned()).collect();
        self.names.append(&mut self.pending);
    }

    fn add(&mut self, name: &[u8]) {
        if name.is_empty() { return; }
        let name = String::from_utf8_lossy(name).into_owned();
        if self.names.is_empty() { self.pending.push(name); } else { self.names.push(name); }
    }

    fn get(&self, index: i16) -> Option<&str> {
        // The original explicitly clears handle zero after context precaching.
        if index <= 0 { return None; }
        self.names.get(index as usize).map(String::as_str)
    }
}

#[derive(Debug)]
pub enum PlaybackEvent {
    Map(String),
    Snapshot(snapshot::Snapshot),
    Sound { name: String, volume: u8 },
    Text(Vec<u8>),
    CenterPrint { text: Vec<u8>, duration: Option<f32> },
    PlayerName { index: u8, name: Vec<u8> },
    PlayerTime { index: u8, time: f32 },
    MatchFlags(u16),
    PlayerScore { client: i16, index: u8, score: i16, ping: f32 },
    PlayerTeam { index: u8, team: u8, client: i16 },
}

impl<R: Read> DemoPlayer<R> {
    pub fn new(input: R) -> io::Result<Self> {
        Ok(Self {
            session: DemoSession::new(input)?,
            queued: Default::default(),
            finished: false,
            clock: None,
            first_time: None,
            timedemo_base: None,
            fire: Default::default(),
            deaths: Default::default(),
            sounds: Default::default(),
            models: Default::default(),
            effects: Vec::new(),
        })
    }

    /// Resolve a recorded model index (`ModIndex`/`ModIndex2`) to its precached path.
    pub fn model_name(&self, index: u8) -> Option<&str> {
        self.models.get(index)
    }

    /// ServerFindPrecachedEffectorIndex (10057460) returns the table slot.
    /// 10008460 assigns only positive indices.
    pub fn effect_name(&self, index: u8) -> Option<&[u8]> {
        if index == 0 { return None; }
        self.effects.get(index as usize).map(Vec::as_slice)
    }

    pub fn has_effect_table(&self) -> bool { !self.effects.is_empty() }

    /// Current playback clock in recorded server-time seconds, once initialized.
    pub fn clock(&self) -> Option<f64> {
        self.clock
    }

    pub fn local_shot(&self) -> Option<fire::Shot> { self.fire.local() }

    pub fn actor_shot(&self, number: u16) -> Option<fire::Shot> { self.fire.actor(number) }

    pub fn actor_death(&self, number: u16, time: f32) -> Option<death::DeathPose> {
        self.deaths.pose(number, time)
    }

    /// Map animation starts with the first recorded pose. A slow frame can
    /// overshoot EOF; never animate beyond the last available pose.
    pub fn scene_time(&self, current: &snapshot::Snapshot) -> f32 {
        let Some(base) = self.first_time else { return 0.0 };
        (self.presentation_time(current) - f64::from(base)).clamp(0.0, f64::from(f32::MAX)) as f32
    }

    /// Absolute server time for effects timestamped by delivered snapshots.
    pub fn presentation_time(&self, current: &snapshot::Snapshot) -> f64 {
        match self.queued.front() {
            Some(PlaybackEvent::Snapshot(_)) => self.clock.unwrap_or(f64::from(current.server_time)),
            _ => f64::from(current.server_time),
        }
    }

    /// Borrow the next pose without consuming any future events.
    pub fn frame<'a>(&'a self, current: &'a snapshot::Snapshot) -> snapshot::PlaybackFrame<'a> {
        let next = match self.queued.front() {
            Some(PlaybackEvent::Snapshot(next)) => Some(next),
            _ => None,
        };
        snapshot::PlaybackFrame::new(current, next, self.clock)
    }

    /// The caller counts from zero; the client increments before presenting.
    pub fn advance_timedemo(&mut self, frame: u32) -> io::Result<(Vec<PlaybackEvent>, bool)> {
        self.advance_inner(0.0, Some(frame))
    }

    #[cfg(test)]
    pub(crate) fn set_capture_time(&mut self, time: f64) {
        assert!(time.is_finite() && self.clock.is_none_or(|old| time >= old));
        self.clock = Some(time);
    }

    /// Returns due events and whether the recording has ended. A bounded scan
    /// prevents a recording with only empty polls from monopolizing a frame.
    pub fn advance(&mut self, dt: f64) -> io::Result<(Vec<PlaybackEvent>, bool)> {
        self.advance_inner(dt, None)
    }

    fn advance_inner(&mut self, dt: f64, timedemo: Option<u32>) -> io::Result<(Vec<PlaybackEvent>, bool)> {
        if let Some(clock) = &mut self.clock {
            if dt.is_finite() && dt > 0.0 { *clock += dt; }
        }
        let mut output = Vec::new();
        let mut polls = 0;
        loop {
            if let Some(PlaybackEvent::Snapshot(snapshot)) = self.queued.front() {
                if !snapshot.server_time.is_finite() {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "non-finite demo snapshot time"));
                }
                self.first_time.get_or_insert(snapshot.server_time);
                if let Some(frame) = timedemo {
                    // The supplied SDM starts with a sequence-zero bootstrap.
                    // Its first active packet (1.0166672) plus one tick matches
                    // the DLL's first presentation. Keep all bootstrap events.
                    if snapshot.sequence != 0 && snapshot.flags & 1 == 0 {
                        self.timedemo_base.get_or_insert(snapshot.server_time);
                    }
                    let base = self.timedemo_base.unwrap_or(snapshot.server_time);
                    // Round only once: separate f32 operations miss 253 of
                    // the first 1001 recorded DLL timestamps by one ULP.
                    let counter = frame.saturating_add(1) as f32;
                    self.clock = Some(f64::from(counter.mul_add(0.05, base)));
                }
                let clock = self.clock.get_or_insert(snapshot.server_time as f64);
                if snapshot.server_time as f64 > *clock { break; }
            }
            if let Some(event) = self.queued.pop_front() {
                match &event {
                    PlaybackEvent::Snapshot(s) => {
                        self.fire.observe(s, |_, _| {});
                        self.deaths.observe(s);
                    }
                    PlaybackEvent::Map(_) => {
                        self.fire = Default::default();
                        self.deaths = Default::default();
                    }
                    _ => {}
                }
                output.push(event);
                continue;
            }
            if self.finished || polls == 4096 { break; }
            polls += 1;
            let result = self.session.poll(|event| match event {
                ServerEvent::Context(context) => {
                    self.sounds.context(&context.sounds);
                    self.models.context(&context.prefix.models);
                    self.effects = context.effects.iter().take(256).map(|(name, _)| name.to_vec()).collect();
                    if let Some(map) = context.prefix.models.iter().find(|name| name.to_ascii_lowercase().ends_with(b".slv")) {
                        self.queued.push_back(PlaybackEvent::Map(String::from_utf8_lossy(map).into_owned()));
                    }
                }
                ServerEvent::SoundName(name) => self.sounds.add(name),
                ServerEvent::ModelName(name) => self.models.add(name),
                ServerEvent::Text { text, .. } => {
                    self.queued.push_back(PlaybackEvent::Text(text.to_vec()));
                }
                ServerEvent::CenterPrint { text, duration } => {
                    self.queued.push_back(PlaybackEvent::CenterPrint { text: text.to_vec(), duration });
                }
                ServerEvent::PlayerName { index, name } => {
                    self.queued.push_back(PlaybackEvent::PlayerName {
                        index,
                        name: name.to_vec(),
                    });
                }
                ServerEvent::PlayerTime { index, time } => {
                    self.queued.push_back(PlaybackEvent::PlayerTime { index, time });
                }
                ServerEvent::MissionResult { result, .. } => {
                    self.queued.push_back(PlaybackEvent::MatchFlags(result as u16));
                }
                ServerEvent::PlayerScore { client, index, score, ping } => {
                    self.queued.push_back(PlaybackEvent::PlayerScore { client, index, score, ping });
                }
                ServerEvent::PlayerTeam { index, team, client } => {
                    self.queued.push_back(PlaybackEvent::PlayerTeam { index, team, client });
                }
                ServerEvent::NamedSound { name, volume, .. } => self.queued.push_back(PlaybackEvent::Sound {
                    name: String::from_utf8_lossy(name).into_owned(), volume,
                }),
                ServerEvent::PositionalSound(sound) => {
                    if let Some(name) = self.sounds.get(sound.sound_index) {
                        self.queued.push_back(PlaybackEvent::Sound {
                            name: name.to_owned(), volume: sound.parameter_20.unwrap_or(255),
                        });
                    }
                }
                ServerEvent::Snapshot(snapshot) => self.queued.push_back(PlaybackEvent::Snapshot(snapshot)),
                _ => {}
            })?;
            if result == DemoPoll::Finished { self.finished = true; }
        }
        Ok((output, self.finished && self.queued.is_empty()))
    }
}

impl<R: Read> DemoSession<R> {
    pub fn new(input: R) -> io::Result<Self> {
        Ok(Self { reader: DemoReader::new(input)?, decoder: ServerMessageDecoder::default(), finished: false })
    }

    /// Deliver commands until an empty record or the end of the recording.
    /// An error permanently stops this session: previously delivered events
    /// cannot safely be replayed and decoder state may already have changed.
    pub fn poll(&mut self, mut emit: impl for<'a> FnMut(ServerEvent<'a>)) -> io::Result<DemoPoll> {
        if self.finished { return Ok(DemoPoll::Finished); }
        let result = self.poll_inner(&mut emit);
        if !matches!(result, Ok(DemoPoll::FrameBoundary)) { self.finished = true; }
        result
    }

    fn poll_inner(&mut self, emit: &mut impl for<'a> FnMut(ServerEvent<'a>)) -> io::Result<DemoPoll> {
        // Avoid unbounded work for files containing no empty records.
        for _ in 0..4096 {
            match self.reader.next_record()? {
                None => return Ok(DemoPoll::Finished),
                Some(DemoRecord::Empty) => return Ok(DemoPoll::FrameBoundary),
                Some(DemoRecord::Message(message)) if message == [2] => {
                    // This is the recorder's explicit stop record, not a
                    // normal transport packet; original playback is unverified.
                    emit(ServerEvent::Disconnect);
                    return Ok(DemoPoll::Finished);
                }
                Some(DemoRecord::Message(message)) if message.len() < 10 => {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "short demo transport message"));
                }
                Some(DemoRecord::Message(message)) => self.decoder.decode(&message[10..], &mut *emit)?,
            }
        }
        Err(io::Error::new(io::ErrorKind::InvalidData, "too many messages without a poll boundary"))
    }
}

/// Minimal `.sdm` demo recorder writing 4-byte `0xffffffff` header, `GameContext` (0x06),
/// per-frame `Snapshot` (0x1a) records, and end-of-demo (0x02) on `finish`
/// (`ClientRecordDemoCommand` `0x1001b2b0`, `ClientWriteDemoMessage` `0x1001b020`).
pub struct DemoRecorder {
    file: std::io::BufWriter<std::fs::File>,
    sequence: u32,
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    bits: usize,
}

impl BitWriter {
    fn put(&mut self, value: u32, width: usize) {
        for bit in 0..width {
            if self.bits % 8 == 0 {
                self.bytes.push(0);
            }
            self.bytes[self.bits / 8] |= (((value >> bit) & 1) as u8) << (self.bits % 8);
            self.bits += 1;
        }
    }

    fn put_string(&mut self, text: &[u8]) {
        if self.bits % 8 != 0 {
            self.put(0, 8 - (self.bits % 8));
        }
        for &b in text {
            self.put(u32::from(b), 8);
        }
        self.put(0, 8);
    }
}

impl DemoRecorder {
    pub fn create(path: &std::path::Path, map_name: &str) -> io::Result<Self> {
        use std::io::Write;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        file.write_all(&0xffff_ffffu32.to_le_bytes())?;

        let mut w = BitWriter::default();
        w.put(0x06, 8); // GameContext
        w.put(7.0f32.to_bits(), 32);
        w.put(0, 16); // reset_mode
        w.put(1, 8); // max_clients
        w.put(0, 8); // game_type
        w.put(0, 32); // game_mode
        w.put_string(b""); // level_description
        let slv_name = if map_name.to_ascii_lowercase().ends_with(".slv") {
            map_name.to_string()
        } else {
            format!("{map_name}.slv")
        };
        w.put_string(slv_name.as_bytes());
        w.put_string(b""); // end models
        w.put_string(b""); // end sounds
        w.put(0, 32); // effect_count
        w.put(0, 16); // variable_count
        w.put_string(b""); // fog_mode
        w.put(0.0f32.to_bits(), 32);
        w.put(0.0f32.to_bits(), 32);
        w.put(0.0f32.to_bits(), 32);
        w.put(0.0f32.to_bits(), 32);

        let mut rec = Self { file, sequence: 0 };
        rec.write_packet(&w.bytes)?;
        Ok(rec)
    }

    #[cfg(test)]
    pub(crate) fn record_test_commands(&mut self, payload: &[u8]) -> io::Result<()> {
        self.write_packet(payload)
    }

    fn write_packet(&mut self, payload: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let len = u32::try_from(10 + payload.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "demo packet too large"))?;
        self.file.write_all(&len.to_le_bytes())?;
        self.file.write_all(&[0u8; 10])?;
        self.file.write_all(payload)?;
        self.file.write_all(&0u32.to_le_bytes())?;
        self.file.flush()
    }

    pub fn record_snapshot(
        &mut self,
        server_time: f32,
        origin: [f32; 3],
        view_angles: [f32; 3],
        view_height: i32,
    ) -> io::Result<()> {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let mut w = BitWriter::default();
        w.put(0x1a, 8); // Snapshot
        w.put(self.sequence, 32);
        w.put(server_time.to_bits(), 32);
        w.put(0, 8); // distance = 0 (full)
        w.put(0, 8); // flags
        for idx in 0..52 {
            match idx {
                6..=8 => {
                    w.put(1, 1);
                    w.put(1, 1);
                    w.put(origin[idx - 6].to_bits(), 32);
                }
                24..=26 => {
                    w.put(1, 1);
                    w.put(1, 1);
                    w.put(view_angles[idx - 24].to_bits(), 32);
                }
                27 => {
                    w.put(1, 1);
                    w.put((view_height as u32) & 0xff, 8);
                }
                _ => w.put(0, 1),
            }
        }
        w.put(0, 1); // stats
        w.put(0, 1); // persistent
        w.put(0, 1); // ammo
        w.put(0, 1); // powerups
        w.put(0, 10); // object terminator
        w.put(0, 8); // area_count = 0
        self.write_packet(&w.bytes)
    }

    pub fn finish(mut self) -> io::Result<()> {
        use std::io::Write;
        self.file.write_all(&1u32.to_le_bytes())?;
        self.file.write_all(&[0x02])?;
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_empty_messages_and_clean_eof() {
        let mut bytes = vec![0xff; 4];
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&10u32.to_le_bytes());
        bytes.extend_from_slice(&[42; 10]);
        let mut reader = DemoReader::new(&bytes[..]).unwrap();
        assert_eq!(reader.header, u32::MAX);
        assert_eq!(reader.next_record().unwrap(), Some(DemoRecord::Empty));
        assert_eq!(reader.next_record().unwrap(), Some(DemoRecord::Message(vec![42; 10])));
        assert_eq!(reader.next_record().unwrap(), None);
    }

    #[test]
    fn rejects_truncation_and_invalid_lengths() {
        assert!(DemoReader::new(&[0; 3][..]).is_err());
        for bytes in [
            vec![0, 0, 0, 0, 10],
            vec![0, 0, 0, 0, 10, 0, 0, 0, 1],
            vec![0, 0, 0, 0, 1, 32, 0, 0],
            vec![0, 0, 0, 0, 255, 255, 255, 255],
        ] {
            assert!(DemoReader::new(&bytes[..]).unwrap().next_record().is_err());
        }
    }

    #[test]
    fn bit_reader_crosses_bytes_and_aligns_strings() {
        let mut reader = BitReader::new(&[0b1010_1101, 0b0000_0011, 0xff, b'o', b'k', 0]);
        assert_eq!(reader.read_bits(3).unwrap(), 5);
        assert_eq!(reader.read_bits(7).unwrap(), 0b1110101);
        assert_eq!(reader.read_string().unwrap(), b"ok");
        assert!(reader.read_bits(1).is_err());
    }

    #[test]
    fn failed_reads_do_not_advance() {
        let mut reader = BitReader::new(&[0x5a]);
        assert!(reader.read_bits(9).is_err());
        assert_eq!(reader.read_bits(8).unwrap(), 0x5a);
        let mut reader = BitReader::new(b"abc");
        assert!(reader.read_string().is_err());
        assert_eq!(reader.read_bits(8).unwrap(), b'a' as u32);
    }

    #[test]
    fn parses_bounded_game_context_prefix() {
        let mut bytes = 7f32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&(-2i16).to_le_bytes());
        bytes.extend_from_slice(&[16, 0x84]);
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(b"Level\0<default>\0enter.slv\0\0");
        let context = parse_game_context_prefix(&mut BitReader::new(&bytes)).unwrap();
        assert_eq!((context.version, context.reset_mode, context.max_clients, context.game_type, context.game_mode), (7.0, -2, 16, 0x84, 1));
        assert_eq!(context.models, vec![b"<default>".as_slice(), b"enter.slv".as_slice()]);
        assert!(parse_game_context_prefix(&mut BitReader::new(&bytes[..bytes.len() - 1])).is_err());
    }

    #[test]
    fn parses_complete_context_and_rejects_bad_counts() {
        let mut bytes = 7f32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(b"level\0map.slv\0\0sound.wav\0\0");
        let count_offset = bytes.len();
        bytes.extend_from_slice(&1i32.to_le_bytes());
        bytes.extend_from_slice(b"effect\0");
        bytes.extend_from_slice(&42u32.to_le_bytes());
        let variable_count_offset = bytes.len();
        bytes.extend_from_slice(&1i16.to_le_bytes());
        bytes.extend_from_slice(b"key\0value\0sky\0");
        for value in [1.0f32, 2.0, 3.0, 4.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let mut followed = bytes.clone();
        followed.push(0x1b);
        let mut reader = BitReader::new(&followed);
        let context = parse_game_context(&mut reader).unwrap();
        assert_eq!(context.sounds, vec![b"sound.wav".as_slice()]);
        assert_eq!(context.effects, vec![(b"effect".as_slice(), 42)]);
        assert_eq!(context.variables, vec![(b"key".as_slice(), b"value".as_slice())]);
        assert_eq!(context.fog_mode, b"sky");
        assert_eq!(context.fog_color, [1.0, 2.0, 3.0]);
        assert_eq!(context.fog_density_or_distance, 4.0);
        assert_eq!(reader.read_bits(8).unwrap(), 0x1b);
        assert!(parse_game_context(&mut BitReader::new(&bytes[..bytes.len()-1])).is_err());
        bytes[variable_count_offset..variable_count_offset + 2].copy_from_slice(&(-1i16).to_le_bytes());
        assert_eq!(parse_game_context(&mut BitReader::new(&bytes)).unwrap_err().kind(), io::ErrorKind::InvalidData);
        bytes[count_offset..count_offset + 4].copy_from_slice(&i32::MAX.to_le_bytes());
        assert_eq!(parse_game_context(&mut BitReader::new(&bytes)).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn assembles_fragments_without_losing_state_on_error() {
        let mut assembler = FragmentAssembler::default();
        assert_eq!(assembler.push(false, b"abc").unwrap(), None);
        assert!(assembler.push(false, &[0; MAX_ASSEMBLED]).is_err());
        assert_eq!(assembler.push(true, b"de").unwrap(), Some(b"abcde".to_vec()));
        assert_eq!(assembler.push(true, b"x").unwrap(), Some(b"x".to_vec()));
    }

    #[test]
    fn dispatches_final_fragment_after_packet_commands() {
        let mut decoder = ServerMessageDecoder::default();
        let mut output = Vec::new();
        decoder.decode(b"\x18\x03\x00\x05a\0", |event| {
            if let ServerEvent::Command(text) = event { output.push(text.to_vec()); }
        }).unwrap();
        decoder.decode(b"\x19\x03\x00\x05b\0\x05c\0", |event| {
            if let ServerEvent::Command(text) = event { output.push(text.to_vec()); }
        }).unwrap();
        assert_eq!(output, vec![b"c".to_vec(), b"a".to_vec(), b"b".to_vec()]);
    }

    #[test]
    fn dispatcher_rejects_bad_fragments_and_unknown_commands() {
        assert_eq!(ServerMessageDecoder::default().decode(b"\x18\xff\xff", |_| {}).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(ServerMessageDecoder::default().decode(b"\x18\x03\x00a", |_| {}).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        assert_eq!(ServerMessageDecoder::default().decode(b"\xff", |_| {}).unwrap_err().kind(), io::ErrorKind::Unsupported);
    }

    #[test]
    fn decodes_center_prints_and_help_without_losing_next_command() {
        let mut events = Vec::new();
        ServerMessageDecoder::default().decode(b"\x14one\0\x15\0\0\x20\x40two\0\x17\x12\x01", |event| {
            match event {
                ServerEvent::CenterPrint { text, duration } => events.push((text.to_vec(), duration)),
                ServerEvent::Help => events.push((b"help".to_vec(), None)),
                ServerEvent::Pause(1) => events.push((b"pause".to_vec(), None)),
                _ => panic!("unexpected event"),
            }
        }).unwrap();
        assert_eq!(events, vec![(b"one".to_vec(), None), (b"two".to_vec(), Some(2.5)),
            (b"help".to_vec(), None), (b"pause".to_vec(), None)]);
        for bad in [b"\x14abc".as_slice(), b"\x15\0\0", b"\x15\0\0\x20\x40abc"] {
            assert!(ServerMessageDecoder::default().decode(bad, |_| {}).is_err());
        }
    }

    #[test]
    fn dispatcher_reads_named_sound_volume_and_text() {
        let mut events = Vec::new();
        ServerMessageDecoder::default().decode(b"\x0d\x20tone\0\x7f\x04\x02\x03hi\0", |event| {
            match event {
                ServerEvent::NamedSound { flags, name, volume } => events.push((flags, volume, name.to_vec())),
                ServerEvent::Text { channel, level, text } => events.push((channel, level, text.to_vec())),
                _ => panic!("unexpected event"),
            }
        }).unwrap();
        assert_eq!(events, vec![(0x20, 127, b"tone".to_vec()), (2, 3, b"hi".to_vec())]);
    }

    #[test]
    fn dispatcher_reads_positional_sound_and_control_fields() {
        let payload = [
            0x0b, 0xef, 0xfe, 0xff, 5, 0,
            0xff, 0xff, 128, 2, 0, 0, 3, 0, 64,
            4, 0, 0, 5, 0, 0, 6, 0, 0,
            64, 0, 128, 0, 0xc0, 0xff,
            7, 8, 9,
            0x0c, 0xc0, 0xfd, 0xff, 11,
        ];
        let mut count = 0;
        ServerMessageDecoder::default().decode(&payload, |event| {
            match event {
                ServerEvent::PositionalSound(sound) => {
                    assert_eq!(sound.sound_index, -2);
                    assert_eq!(sound.object, Some(5));
                    assert_eq!(sound.vector_a, Some([-0.5, 2.0, 3.25]));
                    assert_eq!(sound.vector_b, Some([4.0, 5.0, 6.0]));
                    assert_eq!(sound.vector_c, Some([1.0, 2.0, -1.0]));
                    assert_eq!((sound.parameter_08, sound.parameter_20, sound.parameter_40), (Some(7), Some(8), Some(9)));
                }
                ServerEvent::SoundControl { flags, object, parameter } => {
                    assert_eq!((flags, object, parameter), (0xc0, Some(-3), Some(11)));
                }
                _ => panic!("unexpected event"),
            }
            count += 1;
        }).unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn dispatcher_preserves_unaligned_baseline_commands() {
        let mut bytes = vec![0u8; 5];
        let mut bit = 0;
        for (value, width) in [(0x11u32, 8), (17, 10), (1, 1), (0x1b, 8)] {
            for i in 0..width {
                bytes[bit / 8] |= (((value >> i) & 1) as u8) << (bit % 8);
                bit += 1;
            }
        }
        let mut count = 0;
        ServerMessageDecoder::default().decode(&bytes, |event| {
            assert_eq!(event, ServerEvent::Baseline(object_state::ObjectDelta::Removed { number: 17 }));
            count += 1;
        }).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn dispatcher_reaches_supplied_demo_context_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut decoder = ServerMessageDecoder::default();
        let mut found = false;
        while !found {
            let record = reader.next_record().unwrap().expect("missing game context");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            let result = decoder.decode(&message[10..], |event| {
                if let ServerEvent::Context(context) = event {
                    assert_eq!(context.prefix.models[1], b"enter.slv");
                    found = true;
                }
            });
            result.unwrap();
        }
    }

    #[test]
    fn dispatcher_reaches_supplied_demo_baseline_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut decoder = ServerMessageDecoder::default();
        let mut found = false;
        let mut baselines = Vec::new();
        while !found {
            let record = reader.next_record().unwrap().expect("missing object baseline");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            let result = decoder.decode(&message[10..], |event| {
                if let ServerEvent::Baseline(object_state::ObjectDelta::State(value)) = event {
                    found = true;
                    baselines.push(value.number);
                }
            });
            result.unwrap();
        }
        assert!(baselines.contains(&17));
    }

    #[test]
    fn dispatcher_reaches_supplied_demo_snapshots_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut decoder = ServerMessageDecoder::default();
        let mut sequences = Vec::new();
        while sequences.len() < 100 {
            let record = reader.next_record().unwrap().expect("missing snapshots");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            decoder.decode(&message[10..], |event| {
                if let ServerEvent::Snapshot(state) = event { sequences.push(state.sequence); }
            }).unwrap();
        }
        assert_eq!(&sequences[..4], &[0, 0, 1, 2]);
    }

    #[test]
    fn scan_supplied_demo_protocol() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut session = DemoSession::new(std::io::BufReader::new(file)).unwrap();
        let mut polls = 0;
        let mut snapshots = 0;
        loop {
            let result = session.poll(|event| {
                if matches!(event, ServerEvent::Snapshot(_)) { snapshots += 1; }
            }).unwrap();
            if result == DemoPoll::Finished { break; }
            polls += 1;
        }
        assert_eq!(polls, 27569);
        assert_eq!(snapshots, 27533);
    }

    #[test]
    fn player_paces_supplied_snapshots_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let (first, done) = player.advance(0.0).unwrap();
        assert!(!done);
        assert!(first.iter().any(|e| matches!(e, PlaybackEvent::Map(name) if name.eq_ignore_ascii_case("enter.slv"))));
        assert_eq!(player.effect_name(8), Some(b"BurnYN03".as_slice()));
        assert_eq!(player.effect_name(0), None);
        let times: Vec<_> = first.iter().filter_map(|e| match e {
            PlaybackEvent::Snapshot(s) => Some(s.server_time),
            _ => None,
        }).collect();
        assert!(!times.is_empty());
        let (later, _) = player.advance(1.0).unwrap();
        let later_times: Vec<_> = later.iter().filter_map(|e| match e {
            PlaybackEvent::Snapshot(s) => Some(s.server_time),
            _ => None,
        }).collect();
        assert!(!later_times.is_empty());
        assert!(later_times.iter().all(|time| *time <= times[0] + 1.001));
    }

    #[test]
    fn timedemo_reaches_supplied_final_pose_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let mut snapshots = 0;
        let mut current = None;
        let mut shots = [0; 4];
        let mut previous_token = 0;
        // First presentation 1.0666672, last snapshot 398.56296.
        for frame in 0..=7950 {
            let (events, done) = player.advance_timedemo(frame).unwrap();
            for event in events {
                if let PlaybackEvent::Snapshot(s) = event {
                    snapshots += 1;
                    let token = s.player.external_event();
                    if token != previous_token && token & 255 == 72 {
                        shots[s.player.active_weapon() as usize] += 1;
                    }
                    previous_token = token;
                    current = Some(s);
                }
            }
            let (eye, angles) = player.frame(current.as_ref().unwrap()).camera();
            if matches!(frame, 660 | 720 | 740) {
                let p = &current.as_ref().unwrap().player;
                assert_eq!(p.owned_weapons_mask(), 0b1011);
                assert_eq!(p.weapon_ammo(p.active_weapon() as usize), match frame {
                    660 => 128, 720 => 110, _ => 103,
                });
            }
            if frame == 0 {
                assert_eq!(player.clock(), Some(f64::from(1.0666672_f32)));
                assert_eq!(current.as_ref().unwrap().server_time, 1.0500017);
            }
            if frame == 30 {
                assert_eq!(player.clock(), Some(f64::from(2.5666673_f32)));
                assert_eq!(current.as_ref().unwrap().server_time, 2.5518672);
            }
            if frame == 660 {
                assert_eq!(player.clock(), Some(f64::from(34.06667_f32)));
                assert_eq!(current.as_ref().unwrap().server_time, 34.057983);
            }
            if frame == 740 {
                assert_ne!(current.as_ref().unwrap().player.client_entity_index(), 462);
                assert_eq!(player.model_name(50), Some("players/baster.smd"));
                let pose = player.actor_death(462, 38.0).unwrap();
                assert_eq!(pose.variant, 2);
                assert_eq!(pose.elapsed, Some(38.0 - 37.52465));
            }
            if frame == 780 {
                assert!(player.actor_death(462, 40.0).is_none());
                assert_eq!(player.actor_death(457, 40.0), Some(death::DeathPose { variant: 2, elapsed: None }));
            }
            assert!(eye.into_iter().chain(angles).all(f32::is_finite));
            assert_eq!(done, frame == 7950);
        }
        assert_eq!(snapshots, 27533);
        assert_eq!(current.unwrap().server_time, 398.56296);
        assert_eq!(shots, [245, 114, 11, 2]);
    }

    #[test]
    fn player_holds_future_snapshots_until_their_recorded_time() {
        let session = DemoSession::new(&[0xff, 0xff, 0xff, 0xff][..]).unwrap();
        let snapshot = |time| snapshot::Snapshot {
            sequence: 1, server_time: time, delta_base: None, flags: 0,
            player: Default::default(), objects: Default::default(), areas: vec![],
        };
        let mut first = snapshot(10.0);
        first.player.fields[25] = 350.0f32.to_bits();
        let mut obj = object_state::ObjectState { number: 7, fields: [0; 54] };
        obj.fields[0] = 2;
        obj.fields[15] = 10.0f32.to_bits();
        first.objects.insert(7, obj.clone());
        let mut second = snapshot(10.5);
        second.player.fields[6] = 40.0f32.to_bits();
        second.player.fields[25] = 10.0f32.to_bits();
        second.player.fields[27] = 20;
        second.player.fields[22] = 328;
        obj.fields[48] = 584;
        obj.fields[5] = 30.0f32.to_bits();
        obj.fields[15] = 350.0f32.to_bits();
        second.objects.insert(7, obj);
        let mut player = DemoPlayer {
            session, queued: [
                PlaybackEvent::Snapshot(first),
                PlaybackEvent::Snapshot(second),
                PlaybackEvent::Sound { name: "test.wav".into(), volume: 255 },
            ].into(),
            finished: true, clock: None, first_time: None, timedemo_base: None, fire: Default::default(),
            deaths: Default::default(),
            sounds: Default::default(), models: Default::default(), effects: Vec::new(),
        };
        let (events, done) = player.advance(0.0).unwrap();
        assert_eq!(events.len(), 1);
        assert!(!done);
        assert!(player.advance(0.25).unwrap().0.is_empty());
        let PlaybackEvent::Snapshot(current) = &events[0] else { panic!() };
        let frame = player.frame(current);
        assert_eq!(player.scene_time(current), 0.25);
        assert!(player.local_shot().is_none() && player.actor_shot(7).is_none());
        assert_eq!(frame.camera(), ([20.0, 0.0, 10.0], [0.0, 360.0, 0.0]));
        assert_eq!(frame.entity_pose(&current.objects[&7]), ([15.0, 0.0, 0.0], 0.0));

        let mut discontinuity = current.clone();
        discontinuity.player.fields[1] = 3; // PM_DEAD, even a nearby respawn must snap
        assert_eq!(player.frame(&discontinuity).camera(), ([0.0; 3], [0.0, 350.0, 0.0]));
        discontinuity.player.fields[1] = 0;
        discontinuity.player.fields[6] = 296.0f32.to_bits();
        discontinuity.objects.get_mut(&7).unwrap().fields[40] = 2;
        let frame = player.frame(&discontinuity);
        assert_eq!(frame.camera().0, [296.0, 0.0, 0.0]);
        assert_eq!(frame.entity_pose(&discontinuity.objects[&7]), ([0.0; 3], 10.0));
        let (events, done) = player.advance(0.25).unwrap();
        assert_eq!(events.len(), 2);
        let PlaybackEvent::Snapshot(last) = &events[0] else { panic!() };
        assert_eq!(player.scene_time(last), 0.5);
        assert_eq!(player.local_shot().unwrap().time, 10.5);
        assert_eq!(player.actor_shot(7).unwrap().time, 10.5);
        player.advance(3.0).unwrap();
        assert_eq!(player.scene_time(last), 0.5);
        assert!(matches!(&events[1], PlaybackEvent::Sound { name, .. } if name == "test.wav"));
        assert!(done);
    }

    #[test]
    fn demo_death_survives_event_expiry_until_respawn() {
        let mut player = DemoPlayer::new(&[0xff; 4][..]).unwrap();
        let mut actor = object_state::ObjectState { number: 7, fields: [0; 54] };
        actor.fields[0] = 2;
        actor.fields[48] = 72;
        let mut snap = snapshot::Snapshot {
            sequence: 1, server_time: 1.0, delta_base: None, flags: 0,
            player: Default::default(), objects: [(7, actor)].into(), areas: vec![],
        };
        snap.player.fields[22] = 72;
        player.queued.push_back(PlaybackEvent::Snapshot(snap.clone()));
        for (time, event) in [(1.125, 323), (1.25, 323), (1.5, 544), (2.0, 320)] {
            snap.server_time = time;
            snap.player.fields[1] = if time < 2.0 { 3 } else { 0 };
            let obj = snap.objects.get_mut(&7).unwrap();
            obj.fields[28] = if time < 2.0 { 0x20000 } else { 0 };
            obj.fields[48] = event;
            obj.fields[49] = if event == 323 { 2 } else { 22 };
            obj.fields[51] = u32::from(time == 2.0);
            player.queued.push_back(PlaybackEvent::Snapshot(snap.clone()));
        }
        player.finished = true;
        player.advance(0.0).unwrap();
        assert!(player.local_shot().is_some() && player.actor_shot(7).is_some());
        assert!(player.actor_death(7, 1.0).is_none());
        player.advance(0.5).unwrap();
        assert_eq!(player.actor_death(7, 1.5), Some(death::DeathPose { variant: 2, elapsed: Some(0.375) }));
        assert!(player.local_shot().is_none() && player.actor_shot(7).is_none());
        player.advance(0.5).unwrap();
        assert!(player.actor_death(7, 2.0).is_none());
        assert!(player.local_shot().is_none());
    }

    #[test]
    fn sound_catalog_handles_context_and_incremental_registration() {
        let mut sounds = DemoSoundCatalog::default();
        sounds.add(b"late.wav");
        sounds.context(&[b"dummy.wav", b"first.wav"]);
        assert_eq!(sounds.get(0), None);
        assert_eq!(sounds.get(1), Some("first.wav"));
        assert_eq!(sounds.get(2), Some("late.wav"));
        sounds.add(b"later.wav");
        assert_eq!(sounds.get(3), Some("later.wav"));
        assert_eq!(sounds.get(-1), None);
        assert_eq!(sounds.get(42), None);
    }

    #[test]
    fn supplied_demo_emits_sound_events_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let mut count = 0;
        for _ in 0..300 {
            let (events, done) = player.advance(1.0).unwrap();
            for event in events {
                if let PlaybackEvent::Sound { name, .. } = event {
                    if count < 10 { eprintln!("demo sound: {name}"); }
                    count += 1;
                }
            }
            if done { break; }
        }
        assert!(count > 0, "demo should produce sound events");
    }

    #[test]
    fn session_preserves_poll_boundaries_and_stops_on_bad_input() {
        let mut bytes = vec![0xff; 4];
        bytes.extend_from_slice(&11u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 10]);
        bytes.push(1);
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.push(2);
        let mut session = DemoSession::new(&bytes[..]).unwrap();
        assert_eq!(session.poll(|_| panic!("unexpected event")).unwrap(), DemoPoll::FrameBoundary);
        let mut stopped = false;
        assert_eq!(session.poll(|event| stopped = matches!(event, ServerEvent::Disconnect)).unwrap(), DemoPoll::Finished);
        assert!(stopped);
        assert_eq!(session.poll(|_| panic!("already finished")).unwrap(), DemoPoll::Finished);
        let mut invalid = DemoSession::new(&[0,0,0,0,2,0,0,0,1,2][..]).unwrap();
        assert!(invalid.poll(|_| {}).is_err());
        assert_eq!(invalid.poll(|_| {}).unwrap(), DemoPoll::Finished);
    }

    #[test]
    fn supplied_demo_initial_fragment_sequence_when_available() {
        let Ok(file) = std::fs::File::open("demos/enter-sp-2bots.sdm") else { return };
        let mut reader = DemoReader::new(std::io::BufReader::new(file)).unwrap();
        let mut assembler = FragmentAssembler::default();
        let mut first = true;
        let assembled = loop {
            let record = reader.next_record().unwrap().expect("missing final fragment");
            let DemoRecord::Message(message) = record else { continue };
            if message.len() <= 10 { continue }
            let payload = &message[10..];
            // The first packet has the observed named-sound command before
            // its fragment; later fragments begin at the message payload.
            let fragment = if first {
                first = false;
                let mut sound = BitReader::new(payload);
                assert_eq!(sound.read_bits(8).unwrap(), 0x0d);
                assert_eq!(sound.read_bits(8).unwrap(), 0x10);
                assert_eq!(sound.read_string().unwrap(), b"Music/MyMus.wav");
                &payload[18..]
            } else {
                payload
            };
            if !matches!(fragment.first(), Some(0x18 | 0x19)) { continue }
            let size = u16::from_le_bytes([fragment[1], fragment[2]]) as usize;
            if let Some(result) = assembler.push(fragment[0] == 0x19, &fragment[3..3 + size]).unwrap() {
                break result;
            }
        };
        assert!(assembled.starts_with(b"\x04\x00\x05\nVersion 7.00 Server\n\0\x06"));
        let mut message = BitReader::new(&assembled);
        assert_eq!(message.read_bits(8).unwrap(), 4);
        assert_eq!(message.read_bits(8).unwrap(), 0);
        assert_eq!(message.read_bits(8).unwrap(), 5);
        assert_eq!(message.read_string().unwrap(), b"\nVersion 7.00 Server\n");
        assert_eq!(message.read_bits(8).unwrap(), 6);
        let context = parse_game_context(&mut message).unwrap();
        assert_eq!(context.prefix.version, 7.0);
        assert_eq!(context.prefix.game_type, 0x84);
        assert_eq!(context.prefix.models[1], b"enter.slv");
        assert!(!context.sounds.is_empty());
    }

    #[test]
    fn demo_recorder_roundtrips_through_demo_player() {
        let dir = std::env::temp_dir().join(format!("shine_demo_rec_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test.sdm");
        {
            let mut rec = DemoRecorder::create(&path, "enter").unwrap();
            rec.record_snapshot(0.1, [10.0, 20.0, 30.0], [5.0, 90.0, 0.0], 50).unwrap();
            rec.record_snapshot(0.2, [15.0, 25.0, 30.0], [5.0, 95.0, 0.0], 50).unwrap();
            rec.finish().unwrap();
        }
        let file = std::fs::File::open(&path).unwrap();
        let mut player = DemoPlayer::new(std::io::BufReader::new(file)).unwrap();
        let (events, finished) = player.advance(0.15).unwrap();
        assert!(!finished);
        assert!(events.iter().any(|e| matches!(e, PlaybackEvent::Map(m) if m == "enter.slv")));
        assert!(events.iter().any(|e| matches!(e, PlaybackEvent::Snapshot(s) if s.player.pose().origin == [10.0, 20.0, 30.0])));
        let mut timed = DemoPlayer::new(std::fs::File::open(&path).unwrap()).unwrap();
        let (start, done) = timed.advance_timedemo(0).unwrap();
        assert!(!done);
        let current = start.iter().find_map(|e| match e {
            PlaybackEvent::Snapshot(s) => Some(s),
            _ => None,
        }).unwrap();
        assert_eq!(timed.frame(current).camera().0[0], 12.5);
        let (end, done) = timed.advance_timedemo(1).unwrap();
        assert!(done);
        assert!(matches!(end.as_slice(), [PlaybackEvent::Snapshot(s)] if s.server_time == 0.2));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}
