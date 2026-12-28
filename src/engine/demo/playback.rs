use std::io::{self, Read};

use super::{death, fire, snapshot};
use super::protocol::{MAX_MESSAGE, ServerEvent, ServerMessageDecoder};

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
    pub hud: DemoHud,
    pub(super) session: DemoSession<R>,
    pub(super) queued: std::collections::VecDeque<PlaybackEvent>,
    pub(super) finished: bool,
    pub(super) clock: Option<f64>,
    pub(super) first_time: Option<f32>,
    pub(super) timedemo_base: Option<f32>,
    pub(super) fire: fire::FireState,
    pub(super) deaths: death::Deaths,
    pub(super) sounds: DemoSoundCatalog,
    pub(super) models: DemoModelCatalog,
    pub(super) effects: Vec<Vec<u8>>,
}

#[derive(Default)]
pub(super) struct DemoModelCatalog {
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
pub(super) struct DemoSoundCatalog {
    names: Vec<String>,
    pending: Vec<String>,
}

impl DemoSoundCatalog {
    pub(super) fn context(&mut self, names: &[&[u8]]) {
        self.names = names.iter().map(|name| String::from_utf8_lossy(name).into_owned()).collect();
        self.names.append(&mut self.pending);
    }

    pub(super) fn add(&mut self, name: &[u8]) {
        if name.is_empty() { return; }
        let name = String::from_utf8_lossy(name).into_owned();
        if self.names.is_empty() { self.pending.push(name); } else { self.names.push(name); }
    }

    pub(super) fn get(&self, index: i16) -> Option<&str> {
        // The original explicitly clears handle zero after context precaching.
        if index <= 0 { return None; }
        self.names.get(index as usize).map(String::as_str)
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct DemoHud {
    pub game_type: u8,
    pub red: i32,
    pub blue: i32,
    pub dom_points: i32,
    pub frag_limit: i32,
    pub capture_limit: i32,
    pub victory_limit: i32,
}

impl DemoHud {
    fn set(&mut self, key: &[u8], value: &[u8]) {
        let Ok(n) = std::str::from_utf8(value).unwrap_or("").parse::<f32>() else { return };
        if !n.is_finite() { return; }
        let field = match key.to_ascii_lowercase().as_slice() {
            b"sv_scorered" => &mut self.red,
            b"sv_scoreblue" => &mut self.blue,
            b"sv_dompoints" => &mut self.dom_points,
            b"fraglimit" => &mut self.frag_limit,
            b"capturelimit" => &mut self.capture_limit,
            b"pointsofvictory" => &mut self.victory_limit,
            _ => return,
        };
        *field = n as i32;
    }
}

#[derive(Debug)]
pub enum PlaybackEvent {
    Hud(DemoHud),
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

// Deterministic launcher: desktop at 1 s, loading views one tick later.
pub(crate) const LOAD_MATERIAL_TIME: f64 = 1.05;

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
            hud: Default::default(),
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

    pub(crate) fn material_time(&self, current: &snapshot::Snapshot, ticks: Option<u32>) -> f32 {
        let elapsed = ticks.map_or_else(|| f64::from(self.scene_time(current)), |n| f64::from(n) * 0.05);
        (LOAD_MATERIAL_TIME + elapsed) as f32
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
                    PlaybackEvent::Hud(hud) => {
                        self.hud = *hud;
                        continue;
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
                    let mut hud = DemoHud { game_type: context.prefix.game_type & 127, ..Default::default() };
                    for &(key,value) in &context.variables { hud.set(key,value); }
                    self.queued.push_back(PlaybackEvent::Hud(hud));
                    self.sounds.context(&context.sounds);
                    self.models.context(&context.prefix.models);
                    self.effects = context.effects.iter().take(256).map(|(name, _)| name.to_vec()).collect();
                    if let Some(map) = context.prefix.models.iter().find(|name| name.to_ascii_lowercase().ends_with(b".slv")) {
                        self.queued.push_back(PlaybackEvent::Map(String::from_utf8_lossy(map).into_owned()));
                    }
                }
                ServerEvent::ServerVariables(vars) => {
                    let mut hud = self.queued.iter().rev().find_map(|e| match e {
                        PlaybackEvent::Hud(h) => Some(*h), _ => None,
                    }).unwrap_or(self.hud);
                    let mut parts = vars.strip_prefix(b"\\").unwrap_or(vars).split(|&b| b == b'\\');
                    while let (Some(k),Some(v)) = (parts.next(),parts.next()) { hud.set(k,v); }
                    self.queued.push_back(PlaybackEvent::Hud(hud));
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

