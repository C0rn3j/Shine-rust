use std::ffi::{c_int, c_void};
use std::path::{Path, PathBuf};
use super::ffi::*;
#[cfg(target_os = "windows")]
use super::ffi::win_sdl3::*;

#[cfg(not(target_os = "emscripten"))]
pub(super) const MUSIC_TARGET_QUEUE_BYTES: usize = 512 * 1024;
#[cfg(not(target_os = "emscripten"))]
pub(super) const MUSIC_CHUNK_BYTES: usize = 128 * 1024;

#[cfg(not(target_os = "emscripten"))]
pub(super) struct MenuMusicPlayer {
    pub(super) music_dir: Option<PathBuf>,
    pub(super) enabled: bool,
    pub(super) volume: f32,
    pub(super) current_track: Option<u8>,
    pub(super) looping: bool,
    pub(super) paused: bool,
    pub(super) pending_decode: Option<std::sync::mpsc::Receiver<(u8, Result<crate::engine::music::DecodedTrack, String>)>>,
    pub(super) pcm_bytes: Vec<u8>,
    pub(super) cursor: usize,
    pub(super) audio_stream: *mut c_void,
}

#[cfg(not(target_os = "emscripten"))]
impl MenuMusicPlayer {
    pub(super) fn new(music_dir: Option<PathBuf>, enabled: bool, volume: f32) -> Self {
        let clamped = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
        Self {
            music_dir,
            enabled,
            volume: clamped,
            current_track: None,
            looping: false,
            paused: false,
            pending_decode: None,
            pcm_bytes: Vec::new(),
            cursor: 0,
            audio_stream: std::ptr::null_mut(),
        }
    }

    pub(super) fn play(&mut self, track: u8, looping: bool) {
        if !self.enabled {
            return;
        }
        let Some(dir) = self.music_dir.clone() else {
            return;
        };
        if crate::engine::music::track_path_in_dir(&dir, track).is_none() {
            return;
        }
        self.stop();
        self.current_track = Some(track);
        self.looping = looping;
        self.paused = false;
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending_decode = Some(rx);
        std::thread::spawn(move || {
            let result = crate::engine::music::load_track_from_dir(&dir, track);
            let _ = tx.send((track, result));
        });
    }

    pub(super) fn stop(&mut self) {
        self.pending_decode = None;
        self.pcm_bytes.clear();
        self.cursor = 0;
        self.current_track = None;
        self.paused = false;
        if !self.audio_stream.is_null() {
            unsafe {
                SDL_ClearAudioStream(self.audio_stream);
                SDL_DestroyAudioStream(self.audio_stream);
            }
            self.audio_stream = std::ptr::null_mut();
        }
    }

    pub(super) fn pause(&mut self) {
        if !self.paused {
            self.paused = true;
            if !self.audio_stream.is_null() {
                unsafe {
                    SDL_PauseAudioStreamDevice(self.audio_stream);
                }
            }
        }
    }

    pub(super) fn resume(&mut self) {
        if self.paused {
            self.paused = false;
            if !self.audio_stream.is_null() && self.volume > 0.0 {
                unsafe {
                    SDL_ResumeAudioStreamDevice(self.audio_stream);
                }
            }
        }
    }

    pub(super) fn set_volume(&mut self, volume: f32) {
        let clamped = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
        let prev = self.volume;
        self.volume = clamped;
        if !self.audio_stream.is_null() {
            unsafe {
                SDL_SetAudioStreamGain(self.audio_stream, self.volume);
                if self.volume == 0.0 && prev != 0.0 {
                    SDL_PauseAudioStreamDevice(self.audio_stream);
                } else if self.volume > 0.0 && prev == 0.0 && !self.paused {
                    SDL_ResumeAudioStreamDevice(self.audio_stream);
                }
            }
        }
    }

    pub(super) fn feed_chunks(&mut self) {
        if self.audio_stream.is_null() || self.pcm_bytes.is_empty() {
            return;
        }
        unsafe {
            while SDL_GetAudioStreamQueued(self.audio_stream) < MUSIC_TARGET_QUEUE_BYTES as c_int {
                if self.cursor >= self.pcm_bytes.len() {
                    if self.looping {
                        self.cursor = 0;
                    } else {
                        break;
                    }
                }
                let end = (self.cursor + MUSIC_CHUNK_BYTES).min(self.pcm_bytes.len());
                let chunk = &self.pcm_bytes[self.cursor..end];
                if !SDL_PutAudioStreamData(self.audio_stream, chunk.as_ptr().cast(), chunk.len() as c_int) {
                    break;
                }
                self.cursor = end;
            }
        }
    }

    pub(super) fn update(&mut self) {
        if let Some(rx) = &self.pending_decode {
            match rx.try_recv() {
                Ok((track, Ok(decoded))) => {
                    self.pending_decode = None;
                    if self.current_track == Some(track) && !decoded.samples.is_empty() {
                        let mut bytes = Vec::with_capacity(decoded.samples.len() * 2);
                        for sample in decoded.samples {
                            bytes.extend_from_slice(&sample.to_le_bytes());
                        }
                        self.pcm_bytes = bytes;
                        self.cursor = 0;
                        let spec = SdlAudioSpec {
                            format: SDL_AUDIO_S16,
                            channels: i32::from(decoded.channels),
                            freq: decoded.sample_rate as i32,
                        };
                        unsafe {
                            let stream = SDL_OpenAudioDeviceStream(
                                SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
                                &spec,
                                std::ptr::null(),
                                std::ptr::null_mut(),
                            );
                            if !stream.is_null() {
                                SDL_SetAudioStreamGain(stream, self.volume);
                                self.audio_stream = stream;
                                self.feed_chunks();
                                if !self.paused && self.volume > 0.0 {
                                    SDL_ResumeAudioStreamDevice(stream);
                                }
                            } else {
                                crate::frontend::log_line(&format!("Shine: menu music audio stream failed: {}", sdl_error_string()));
                                self.current_track = None;
                                self.pcm_bytes.clear();
                            }
                        }
                    }
                }
                Ok((track, Err(err))) => {
                    self.pending_decode = None;
                    if self.current_track == Some(track) {
                        self.current_track = None;
                    }
                    crate::frontend::log_line(&format!("Shine: menu music track {track:02} skipped: {err}"));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.pending_decode = None;
                }
            }
        }

        if !self.audio_stream.is_null() && !self.paused && self.volume > 0.0 {
            self.feed_chunks();
            if !self.looping && self.cursor >= self.pcm_bytes.len() {
                let queued = unsafe { SDL_GetAudioStreamQueued(self.audio_stream) };
                if queued <= 0 {
                    self.stop();
                }
            }
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
impl Drop for MenuMusicPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

// Decode a bounded number of Vorbis packets per animation frame. Browser
// builds do not need pthreads or a whole decoded track resident in memory.
#[cfg(target_os = "emscripten")]
pub(super) struct MenuMusicPlayer {
    pub(super) music_dir: Option<PathBuf>,
    pub(super) enabled: bool,
    pub(super) volume: f32,
    pub(super) current_track: Option<u8>,
    pub(super) looping: bool,
    pub(super) paused: bool,
    pub(super) decoder: Option<lewton::inside_ogg::OggStreamReader<std::io::BufReader<std::fs::File>>>,
    pub(super) audio_stream: *mut c_void,
}

#[cfg(target_os = "emscripten")]
impl MenuMusicPlayer {
    pub(super) fn new(music_dir: Option<PathBuf>, enabled: bool, volume: f32) -> Self {
        Self {
            music_dir, enabled,
            volume: if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 },
            current_track: None, looping: false, paused: false,
            decoder: None, audio_stream: std::ptr::null_mut(),
        }
    }

    pub(super) fn play(&mut self, track: u8, looping: bool) {
        if !self.enabled { return; }
        let Some(path) = self.music_dir.as_deref()
            .and_then(|dir| crate::engine::music::track_path_in_dir(dir, track)) else { return; };
        self.stop();
        let decoder = std::fs::File::open(&path)
            .map_err(|e| e.to_string())
            .and_then(|f| lewton::inside_ogg::OggStreamReader::new(std::io::BufReader::new(f))
                .map_err(|e| e.to_string()));
        let decoder = match decoder {
            Ok(decoder) => decoder,
            Err(err) => { crate::frontend::log_line(&format!("Shine: music {}: {err}", path.display())); return; }
        };
        let spec = SdlAudioSpec {
            format: SDL_AUDIO_S16,
            channels: i32::from(decoder.ident_hdr.audio_channels),
            freq: decoder.ident_hdr.audio_sample_rate as i32,
        };
        let stream = unsafe {
            SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec,
                std::ptr::null(), std::ptr::null_mut())
        };
        if stream.is_null() {
            eprintln!("Shine: music audio stream failed: {}", sdl_error_string());
            return;
        }
        self.current_track = Some(track);
        self.looping = looping;
        self.decoder = Some(decoder);
        self.audio_stream = stream;
        unsafe {
            SDL_SetAudioStreamGain(stream, self.volume);
            if self.volume > 0.0 { SDL_ResumeAudioStreamDevice(stream); }
        }
    }

    pub(super) fn stop(&mut self) {
        self.decoder = None;
        self.current_track = None;
        self.paused = false;
        if !self.audio_stream.is_null() {
            unsafe { SDL_DestroyAudioStream(self.audio_stream); }
            self.audio_stream = std::ptr::null_mut();
        }
    }

    pub(super) fn pause(&mut self) {
        self.paused = true;
        if !self.audio_stream.is_null() {
            unsafe { SDL_PauseAudioStreamDevice(self.audio_stream); }
        }
    }

    pub(super) fn resume(&mut self) {
        self.paused = false;
        if !self.audio_stream.is_null() && self.volume > 0.0 {
            unsafe { SDL_ResumeAudioStreamDevice(self.audio_stream); }
        }
    }

    pub(super) fn set_volume(&mut self, volume: f32) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
        if !self.audio_stream.is_null() {
            unsafe {
                SDL_SetAudioStreamGain(self.audio_stream, self.volume);
                if self.volume == 0.0 { SDL_PauseAudioStreamDevice(self.audio_stream); }
                else if !self.paused { SDL_ResumeAudioStreamDevice(self.audio_stream); }
            }
        }
    }

    pub(super) fn update(&mut self) {
        if self.audio_stream.is_null() || self.paused || self.volume == 0.0 { return; }
        for _ in 0..16 {
            if unsafe { SDL_GetAudioStreamQueued(self.audio_stream) } >= 128 * 1024 { break; }
            let Some(decoder) = self.decoder.as_mut() else { break; };
            match decoder.read_dec_packet_itl() {
                Ok(Some(samples)) => {
                    let mut bytes = Vec::with_capacity(samples.len() * 2);
                    for sample in samples { bytes.extend_from_slice(&sample.to_le_bytes()); }
                    if !bytes.is_empty() && !unsafe {
                        SDL_PutAudioStreamData(self.audio_stream, bytes.as_ptr().cast(), bytes.len() as c_int)
                    } {
                        crate::frontend::log_line(&format!("Shine: music audio queue failed: {}", sdl_error_string()));
                        self.stop();
                        return;
                    }
                }
                Ok(None) => {
                    if self.looping {
                        if let Err(err) = decoder.seek_absgp_pg(0) {
                            crate::frontend::log_line(&format!("Shine: music loop failed: {err}"));
                            self.decoder = None;
                        }
                    } else {
                        self.decoder = None;
                    }
                    break;
                }
                Err(err) => {
                    crate::frontend::log_line(&format!("Shine: music decoding failed: {err}"));
                    self.decoder = None;
                    break;
                }
            }
        }
        if self.decoder.is_none() && unsafe { SDL_GetAudioStreamQueued(self.audio_stream) } <= 0 {
            self.stop();
        }
    }
}

#[cfg(target_os = "emscripten")]
impl Drop for MenuMusicPlayer {
    fn drop(&mut self) { self.stop(); }
}

pub(super) struct CachedWav {
    pub(super) channels: i32,
    pub(super) freq: i32,
    pub(super) pcm: Vec<u8>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct LoopStream {
    pub(super) stream: *mut c_void,
    pub(super) cursor: usize,
    pub(super) stereo: bool,
}

pub(super) struct SfxPlayer {
    pub(super) sounds_dir: Option<PathBuf>,
    pub(super) localized_sounds_dir: Option<PathBuf>,
    pub(super) overlay_sounds_dirs: Vec<PathBuf>,
    pub(super) cache: std::collections::HashMap<String, Option<CachedWav>>,
    pub(super) streams: Vec<(*mut c_void, f32, Option<u32>)>,
    pub(super) door_loop: LoopStream,
    pub(super) elektra_loop: LoopStream,
    pub(super) hyperblaster_loop: LoopStream,
    pub(super) rocket_fly_loop: LoopStream,
    pub(super) supersonic_fly_loop: LoopStream,
    pub(super) powerup_loop: LoopStream,
    pub(super) ambient_loops: Vec<(String, LoopStream, f32)>,
    pub(super) listener_pos: [f32; 3],
    pub(super) listener_right: [f32; 3],
    pub(super) volume: f32,
    pub(super) ambient_volume: f32,
    pub(super) sound_3d: bool,
    pub(super) reverse_stereo: bool,
    pub(super) variant_seq: u32,
}

// ClientPlayPlayerModelSound in the selected ShineEng.dll maps model paths
// explicitly; several characters share a voice set.
pub(super) fn player_voice_directory(model: &[u8]) -> &'static str {
    if model.eq_ignore_ascii_case(b"ron") || model.eq_ignore_ascii_case(b"fatman") { "ron" }
    else if model.eq_ignore_ascii_case(b"baster") || model.eq_ignore_ascii_case(b"rock_ray")
        || model.eq_ignore_ascii_case(b"paul") { "baster" }
    else if model.eq_ignore_ascii_case(b"lr300") || model.eq_ignore_ascii_case(b"rd_600m")
        || model.eq_ignore_ascii_case(b"kc_301f") { "lr300" }
    else if model.eq_ignore_ascii_case(b"cat") { "cat" }
    else { "default" }
}

pub(super) fn bot_voice_filename(voice: crate::frontend::map_view::BotVoice) -> &'static str {
    match voice {
        crate::frontend::map_view::BotVoice::Pain(value) => player_pain_filename(value),
        crate::frontend::map_view::BotVoice::Death => "death1.wav",
        crate::frontend::map_view::BotVoice::Drown => "drown.wav",
        crate::frontend::map_view::BotVoice::Gurp => "gurp1.wav",
    }
}

pub(super) fn player_pain_filename(health: i32) -> &'static str {
    if health < 25 { "pain25.wav" }
    else if health < 50 { "pain50.wav" }
    else if health < 75 { "pain75.wav" }
    else { "pain100.wav" }
}

/// Recorded names are untrusted; keep lookup below Data/Sounds.
pub(super) fn demo_sound_path(name: &str) -> Option<String> {
    let normalized = name.replace('\\', "/");
    let mut parts = normalized.split('/').collect::<Vec<_>>();
    if parts.first().is_some_and(|part| part.eq_ignore_ascii_case("sounds")) {
        parts.remove(0);
    }
    if parts.is_empty() || parts.iter().any(|part| part.is_empty() || *part == "." || *part == ".." || part.contains(':')) {
        return None;
    }
    let mut path = parts.join("/");
    if !parts.last()?.contains('.') { path.push_str(".wav"); }
    if !path.to_ascii_lowercase().ends_with(".wav") { return None; }
    Some(path)
}

impl SfxPlayer {
    pub(super) fn new(sounds_dir: Option<PathBuf>, volume: f32) -> Self {
        Self {
            sounds_dir,
            localized_sounds_dir: None,
            overlay_sounds_dirs: Vec::new(),
            cache: std::collections::HashMap::new(),
            streams: Vec::new(),
            door_loop: LoopStream::default(),
            elektra_loop: LoopStream::default(),
            hyperblaster_loop: LoopStream::default(),
            rocket_fly_loop: LoopStream::default(),
            supersonic_fly_loop: LoopStream::default(),
            powerup_loop: LoopStream::default(),
            ambient_loops: Vec::new(),
            listener_pos: [0.0; 3],
            listener_right: [1.0, 0.0, 0.0],
            volume: volume.clamp(0.0, 1.0),
            ambient_volume: 0.5,
            sound_3d: true,
            reverse_stereo: false,
            variant_seq: 0,
        }
    }

    pub(super) fn set_listener(&mut self, pos: [f32; 3], cam_yaw: f32) {
        self.listener_pos = pos;
        let yaw_rad = cam_yaw.to_radians();
        self.listener_right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
    }

    /// Equal-loudness linear pan `(left, right)` in `[0.0, 1.0]` matching
    /// `UpdateSoundChannelVolume` (`0x1012e720`) projection onto listener right.
    pub(super) fn spatial_pan(&self, pos: [f32; 3]) -> (f32, f32) {
        if !self.sound_3d {
            return (1.0, 1.0);
        }
        let dx = pos[0] - self.listener_pos[0];
        let dy = pos[1] - self.listener_pos[1];
        let dz = pos[2] - self.listener_pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if !dist.is_finite() || dist <= 1.0 {
            return (1.0, 1.0);
        }
        let dot = ((dx * self.listener_right[0] + dy * self.listener_right[1]) / dist).clamp(-1.0, 1.0);
        let (l, r) = ((1.0 - dot).clamp(0.0, 1.0), (1.0 + dot).clamp(0.0, 1.0));
        if self.reverse_stereo { (r, l) } else { (l, r) }
    }

    /// Linear distance attenuation (`1 - dist / clip_dist`) and stereo pan.
    /// `UpdateSoundChannelVolume` uses `g_flSound_nominal_clip_dist = 1000.0`.
    pub(super) fn spatial_gains(&self, pos: [f32; 3], clip_dist: f32) -> (f32, f32) {
        let dx = pos[0] - self.listener_pos[0];
        let dy = pos[1] - self.listener_pos[1];
        let dz = pos[2] - self.listener_pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if !dist.is_finite() {
            return (0.0, 0.0);
        }
        let atten = if clip_dist > 0.0 { (1.0 - dist / clip_dist).clamp(0.0, 1.0) } else { 1.0 };
        let (l, r) = self.spatial_pan(pos);
        (atten * l, atten * r)
    }

    pub(super) fn pan_pcm_to_stereo(pcm: &[u8], channels: i32, left: f32, right: f32) -> Vec<u8> {
        let l = left.clamp(0.0, 1.0);
        let r = right.clamp(0.0, 1.0);
        if channels == 2 {
            let mut out = Vec::with_capacity(pcm.len());
            for frame in pcm.chunks_exact(4) {
                let s_l = (f32::from(i16::from_le_bytes([frame[0], frame[1]])) * l) as i16;
                let s_r = (f32::from(i16::from_le_bytes([frame[2], frame[3]])) * r) as i16;
                out.extend_from_slice(&s_l.to_le_bytes());
                out.extend_from_slice(&s_r.to_le_bytes());
            }
            out
        } else {
            let mut out = Vec::with_capacity(pcm.len() * 2);
            for sample in pcm.chunks_exact(2) {
                let v = f32::from(i16::from_le_bytes([sample[0], sample[1]]));
                let s_l = (v * l) as i16;
                let s_r = (v * r) as i16;
                out.extend_from_slice(&s_l.to_le_bytes());
                out.extend_from_slice(&s_r.to_le_bytes());
            }
            out
        }
    }

    pub(super) fn set_volume(&mut self, volume: f32) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
        unsafe {
            for &(stream, gain, _) in &self.streams {
                SDL_SetAudioStreamGain(stream, self.volume * gain);
            }
            for lp in [
                self.door_loop,
                self.elektra_loop,
                self.hyperblaster_loop,
                self.rocket_fly_loop,
                self.supersonic_fly_loop,
            ] {
                if !lp.stream.is_null() {
                    SDL_SetAudioStreamGain(lp.stream, self.volume);
                }
            }
            for (_, lp, gain) in &self.ambient_loops {
                if !lp.stream.is_null() {
                    SDL_SetAudioStreamGain(lp.stream, self.volume * *gain);
                }
            }
        }
    }

    pub(super) fn set_overlay_sounds_dirs(&mut self, dirs: Vec<PathBuf>) {
        if self.overlay_sounds_dirs != dirs {
            self.overlay_sounds_dirs = dirs;
            self.cache.clear();
        }
    }

    pub(super) fn load_wav_from_dirs(
        overlays: &[PathBuf],
        localized: Option<&Path>,
        base: Option<&Path>,
        rel: &str,
    ) -> Option<CachedWav> {
        for dir in overlays {
            if let Some(wav) = Self::load_wav(dir, rel) {
                return Some(wav);
            }
        }
        if let Some(loc) = localized
            && let Some(wav) = Self::load_wav(loc, rel)
        {
            return Some(wav);
        }
        base.and_then(|dir| Self::load_wav(dir, rel))
    }

    pub(super) fn load_wav(sounds_dir: &Path, rel: &str) -> Option<CachedWav> {
        let mut cur = sounds_dir.to_path_buf();
        for part in rel.split('/') {
            let direct = cur.join(part);
            if direct.exists() {
                cur = direct;
                continue;
            }
            let entries = std::fs::read_dir(&cur).ok()?;
            let mut matched = None;
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part) {
                    matched = Some(entry.path());
                    break;
                }
            }
            cur = matched?;
        }
        let bytes = std::fs::read(cur).ok()?;
        if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return None;
        }
        let mut pos = 12usize;
        let mut channels = 0i32;
        let mut freq = 0i32;
        let mut bits = 0u16;
        let mut pcm_raw: Option<&[u8]> = None;
        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let sz = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
            pos += 8;
            let end = pos.saturating_add(sz).min(bytes.len());
            let chunk = &bytes[pos..end];
            if id == b"fmt " && chunk.len() >= 16 {
                let fmt_tag = u16::from_le_bytes([chunk[0], chunk[1]]);
                if fmt_tag != 1 {
                    return None;
                }
                channels = i32::from(u16::from_le_bytes([chunk[2], chunk[3]]));
                freq = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as i32;
                bits = u16::from_le_bytes([chunk[14], chunk[15]]);
            } else if id == b"data" {
                pcm_raw = Some(chunk);
            }
            pos = end + (sz & 1);
        }
        let raw = pcm_raw?;
        if channels <= 0 || freq <= 0 {
            return None;
        }
        let pcm = match bits {
            16 => raw[..raw.len() & !1].to_vec(),
            8 => {
                let mut out = Vec::with_capacity(raw.len() * 2);
                for &b in raw {
                    let s = ((i16::from(b) - 128) << 8).to_le_bytes();
                    out.extend_from_slice(&s);
                }
                out
            }
            _ => return None,
        };
        Some(CachedWav { channels, freq, pcm })
    }

    pub(super) fn play(&mut self, rel: &str) {
        self.play_with_gain(rel, 1.0);
    }

    pub(super) fn stop_one_shots(&mut self) {
        for (stream, _, _) in self.streams.drain(..) {
            unsafe { SDL_DestroyAudioStream(stream); }
        }
    }

    pub(super) fn play_variant(&mut self, paths: &[&str]) {
        self.play_variant_with_gain(paths, 1.0);
    }

    pub(super) fn play_variant_with_gain(&mut self, paths: &[&str], gain: f32) {
        if paths.is_empty() { return; }
        let idx = (self.variant_seq as usize) % paths.len();
        self.variant_seq = self.variant_seq.wrapping_add(1);
        self.play_with_gain(paths[idx], gain);
    }

    pub(super) fn play_variant_at(&mut self, paths: &[&str], pos: [f32; 3], gain: f32) {
        if paths.is_empty() { return; }
        let idx = (self.variant_seq as usize) % paths.len();
        self.variant_seq = self.variant_seq.wrapping_add(1);
        self.play_at(paths[idx], pos, gain);
    }

    pub(super) fn play_player_model_sound(&mut self, model: &[u8], filename: &str, gain: f32) {
        self.play_player_model_sound_panned(model, filename, gain, None);
    }

    pub(super) fn play_player_model_sound_panned(&mut self, model: &[u8], filename: &str, gain: f32, pan: Option<(f32, f32)>) {
        self.play_player_model_sound_panned_for_voice(model, filename, gain, pan, None);
    }

    pub(super) fn play_player_model_sound_panned_for_voice(
        &mut self,
        model: &[u8],
        filename: &str,
        gain: f32,
        pan: Option<(f32, f32)>,
        voice_owner: Option<u32>,
    ) {
        if self.volume <= 0.0 || !gain.is_finite() || gain <= 0.0 { return; }
        let model = player_voice_directory(model);
        let path = format!("player/{model}/{filename}");
        let key = path.to_ascii_lowercase();
        if !self.cache.contains_key(&key) {
            let loaded = Self::load_wav_from_dirs(
                &self.overlay_sounds_dirs,
                self.localized_sounds_dir.as_deref(),
                self.sounds_dir.as_deref(),
                &path,
            );
            self.cache.insert(key.clone(), loaded);
        }
        if self.cache.get(&key).is_some_and(Option::is_some) {
            self.play_with_gain_panned_for_voice(&path, gain, pan, voice_owner);
        } else {
            self.play_with_gain_panned_for_voice(&format!("player/default/{filename}"), gain, pan, voice_owner);
        }
    }

    pub(super) fn play_bot_voice_at(
        &mut self,
        bot_id: u32,
        model: &[u8],
        voice: crate::frontend::map_view::BotVoice,
        pos: [f32; 3],
    ) {
        let (l, r) = self.spatial_gains(pos, 1000.0);
        let max_lr = l.max(r);
        if max_lr <= 0.001 { return; }
        let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
        let filename = match voice {
            crate::frontend::map_view::BotVoice::Death => {
                // Media 0x3b (0x1016b2f0): death1..3.wav
                let variants = ["death1.wav", "death2.wav", "death3.wav"];
                let idx = (self.variant_seq as usize) % variants.len();
                self.variant_seq = self.variant_seq.wrapping_add(1);
                variants[idx]
            }
            other => bot_voice_filename(other),
        };
        self.play_player_model_sound_panned_for_voice(model, filename, max_lr, pan, Some(bot_id));
    }

    pub(super) fn play_at(&mut self, rel: &str, pos: [f32; 3], gain: f32) {
        if !gain.is_finite() || gain <= 0.0 { return; }
        let (l, r) = self.spatial_gains(pos, 1000.0);
        let max_lr = l.max(r);
        if max_lr <= 0.001 { return; }
        let pan = ((l - r).abs() >= 0.02).then_some((l / max_lr, r / max_lr));
        self.play_with_gain_panned(rel, gain * max_lr, pan);
    }

    pub(super) fn play_with_gain(&mut self, rel: &str, gain: f32) {
        self.play_with_gain_panned(rel, gain, None);
    }

    pub(super) fn set_language(&mut self, language: &str) {
        let next = self.sounds_dir.as_deref().and_then(|s| s.parent()).map(|data_dir| {
            data_dir.join("Localization").join(language).join("Sounds")
        }).filter(|p| p.is_dir());
        if next != self.localized_sounds_dir {
            self.localized_sounds_dir = next;
            self.cache.clear();
        }
    }

    pub(super) fn has_sound(&mut self, rel: &str) -> bool {
        let key = rel.to_ascii_lowercase();
        if !self.cache.contains_key(&key) {
            let loaded = Self::load_wav_from_dirs(
                &self.overlay_sounds_dirs,
                self.localized_sounds_dir.as_deref(),
                self.sounds_dir.as_deref(),
                rel,
            );
            self.cache.insert(key.clone(), loaded);
        }
        self.cache.get(&key).is_some_and(|opt| opt.is_some())
    }

    pub(super) fn play_with_gain_panned(&mut self, rel: &str, gain: f32, pan: Option<(f32, f32)>) {
        self.play_with_gain_panned_for_voice(rel, gain, pan, None);
    }

    pub(super) fn play_with_gain_panned_for_voice(
        &mut self,
        rel: &str,
        gain: f32,
        pan: Option<(f32, f32)>,
        voice_owner: Option<u32>,
    ) {
        if self.volume <= 0.0 || !gain.is_finite() || gain <= 0.0 {
            return;
        }
        let gain = gain.min(1.0);
        if self.overlay_sounds_dirs.is_empty()
            && self.sounds_dir.is_none()
            && self.localized_sounds_dir.is_none()
        {
            return;
        }
        let key = rel.to_ascii_lowercase();
        if !self.cache.contains_key(&key) {
            let loaded = Self::load_wav_from_dirs(
                &self.overlay_sounds_dirs,
                self.localized_sounds_dir.as_deref(),
                self.sounds_dir.as_deref(),
                rel,
            );
            self.cache.insert(key.clone(), loaded);
        }
        let Some(Some(wav)) = self.cache.get(&key) else {
            return;
        };
        let (channels, panned_buf);
        let pcm_slice: &[u8] = if let Some((l, r)) = pan {
            channels = 2;
            panned_buf = Self::pan_pcm_to_stereo(&wav.pcm, wav.channels, l, r);
            &panned_buf
        } else {
            channels = wav.channels;
            &wav.pcm
        };
        unsafe {
            self.streams.retain(|&(s, _, _)| SDL_GetAudioStreamQueued(s) > 0 || {
                SDL_DestroyAudioStream(s);
                false
            });
            // Replace any active voice clip from the same bot so a bot never overlaps itself.
            if let Some(owner) = voice_owner {
                self.streams.retain(|&(s, _, stream_owner)| {
                    if stream_owner == Some(owner) {
                        SDL_DestroyAudioStream(s);
                        false
                    } else {
                        true
                    }
                });
            }
            if self.streams.len() >= 12 {
                let (oldest, _, _) = self.streams.remove(0);
                SDL_DestroyAudioStream(oldest);
            }
            let spec = SdlAudioSpec {
                format: SDL_AUDIO_S16,
                channels,
                freq: wav.freq,
            };
            let stream = SDL_OpenAudioDeviceStream(
                SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
                &spec,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            if !stream.is_null() {
                SDL_SetAudioStreamGain(stream, self.volume * gain);
                SDL_PutAudioStreamData(stream, pcm_slice.as_ptr().cast(), pcm_slice.len() as c_int);
                SDL_ResumeAudioStreamDevice(stream);
                self.streams.push((stream, gain, voice_owner));
            }
        }
    }

    pub(super) fn destroy_loop_stream(lp: &mut LoopStream) {
        if !lp.stream.is_null() {
            unsafe { SDL_DestroyAudioStream(lp.stream); }
            lp.stream = std::ptr::null_mut();
        }
        lp.cursor = 0;
        lp.stereo = false;
    }

    pub(super) fn update_loop_stream(
        overlays: &[PathBuf],
        localized: Option<&Path>,
        sounds_dir: Option<&Path>,
        cache: &mut std::collections::HashMap<String, Option<CachedWav>>,
        lp: &mut LoopStream,
        path: &str,
        active: bool,
        volume: f32,
        gain: f32,
        pan: Option<(f32, f32)>,
    ) {
        let effective_gain = if gain.is_finite() { volume * gain.clamp(0.0, 1.0) } else { 0.0 };
        if !active || effective_gain <= 0.0 {
            Self::destroy_loop_stream(lp);
            return;
        }
        let key = path.to_ascii_lowercase();
        if !cache.contains_key(&key) {
            let wav = Self::load_wav_from_dirs(overlays, localized, sounds_dir, path);
            cache.insert(key.clone(), wav);
        }
        if let Some(Some(wav)) = cache.get(&key) {
            if wav.pcm.is_empty() { return; }
            let want_stereo = pan.is_some();
            if !lp.stream.is_null() && lp.stereo != want_stereo {
                Self::destroy_loop_stream(lp);
            }
            unsafe {
                if lp.stream.is_null() {
                    let channels = if want_stereo { 2 } else { wav.channels };
                    let spec = SdlAudioSpec { format: SDL_AUDIO_S16, channels, freq: wav.freq };
                    lp.stream = SDL_OpenAudioDeviceStream(
                        SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, std::ptr::null(), std::ptr::null_mut());
                    if !lp.stream.is_null() {
                        lp.stereo = want_stereo;
                        lp.cursor = 0;
                        SDL_ResumeAudioStreamDevice(lp.stream);
                    }
                }
                if !lp.stream.is_null() {
                    SDL_SetAudioStreamGain(lp.stream, effective_gain);
                    if let Some((l, r)) = pan {
                        let frame_bytes = (wav.channels as usize) * 2;
                        let total_frames = wav.pcm.len() / frame_bytes.max(1);
                        if total_frames > 0 {
                            while SDL_GetAudioStreamQueued(lp.stream) < 16384 {
                                let chunk_bytes = 4096.min(wav.pcm.len());
                                let start = lp.cursor % wav.pcm.len();
                                let first = (wav.pcm.len() - start).min(chunk_bytes);
                                let panned_first = Self::pan_pcm_to_stereo(&wav.pcm[start..start + first], wav.channels, l, r);
                                SDL_PutAudioStreamData(lp.stream, panned_first.as_ptr().cast(), panned_first.len() as c_int);
                                if first < chunk_bytes {
                                    let rest = chunk_bytes - first;
                                    let panned_rest = Self::pan_pcm_to_stereo(&wav.pcm[0..rest], wav.channels, l, r);
                                    SDL_PutAudioStreamData(lp.stream, panned_rest.as_ptr().cast(), panned_rest.len() as c_int);
                                }
                                lp.cursor = (start + chunk_bytes) % wav.pcm.len();
                            }
                        }
                    } else if SDL_GetAudioStreamQueued(lp.stream) < wav.pcm.len() as c_int {
                        SDL_PutAudioStreamData(lp.stream, wav.pcm.as_ptr().cast(), wav.pcm.len() as c_int);
                    }
                }
            }
        }
    }

    pub(super) fn stop_door_loop(&mut self) {
        Self::destroy_loop_stream(&mut self.door_loop);
    }

    pub(super) fn stop_all_loops(&mut self) {
        Self::destroy_loop_stream(&mut self.door_loop);
        Self::destroy_loop_stream(&mut self.elektra_loop);
        Self::destroy_loop_stream(&mut self.hyperblaster_loop);
        Self::destroy_loop_stream(&mut self.rocket_fly_loop);
        Self::destroy_loop_stream(&mut self.supersonic_fly_loop);
        Self::destroy_loop_stream(&mut self.powerup_loop);
        for (_, mut lp, _) in self.ambient_loops.drain(..) {
            Self::destroy_loop_stream(&mut lp);
        }
    }

    pub(super) fn update_ambient_loops(&mut self, active: &[(String, f32, Option<[f32; 3]>)]) {
        let amb_scale = (self.ambient_volume / 0.5).clamp(0.0, 4.0);
        if self.volume <= 0.0 || amb_scale <= 0.0 || active.is_empty() {
            for (_, mut lp, _) in self.ambient_loops.drain(..) {
                Self::destroy_loop_stream(&mut lp);
            }
            return;
        }
        let mut wanted: Vec<(&str, f32, Option<(f32, f32)>)> = active
            .iter()
            .map(|(p, g, pos)| (p.as_str(), *g * amb_scale, pos.map(|origin| self.spatial_pan(origin))))
            .collect();
        wanted.sort_by(|a, b| b.1.total_cmp(&a.1));
        wanted.truncate(8);

        let mut kept = Vec::with_capacity(wanted.len());
        for (path, mut lp, _) in self.ambient_loops.drain(..) {
            if let Some(&(_, gain, pan)) = wanted.iter().find(|(p, _, _)| p.eq_ignore_ascii_case(&path)) {
                Self::update_loop_stream(
                    &self.overlay_sounds_dirs,
                    self.localized_sounds_dir.as_deref(),
                    self.sounds_dir.as_deref(),
                    &mut self.cache,
                    &mut lp,
                    &path,
                    true,
                    self.volume,
                    gain,
                    pan,
                );
                kept.push((path, lp, gain));
            } else {
                Self::destroy_loop_stream(&mut lp);
            }
        }
        for (path, gain, pan) in wanted {
            if !kept.iter().any(|(p, _, _)| p.eq_ignore_ascii_case(path)) {
                let mut lp = LoopStream::default();
                Self::update_loop_stream(
                    &self.overlay_sounds_dirs,
                    self.localized_sounds_dir.as_deref(),
                    self.sounds_dir.as_deref(),
                    &mut self.cache,
                    &mut lp,
                    path,
                    true,
                    self.volume,
                    gain,
                    pan,
                );
                if !lp.stream.is_null() {
                    kept.push((path.to_string(), lp, gain));
                }
            }
        }
        self.ambient_loops = kept;
    }

    // The original stores a sound id on entering the firing loop and clears it
    // on stop. One managed SDL stream approximates the resulting playback.
    pub(super) fn update_hyperblaster_loop(&mut self, firing: bool) {
        Self::update_loop_stream(
            &self.overlay_sounds_dirs,
            self.localized_sounds_dir.as_deref(),
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.hyperblaster_loop,
            "weapon/hyperblaster/rotate.wav",
            firing,
            self.volume,
            1.0,
            None,
        );
    }

    // Approximation: a single looping stream rather than overlapping one-shot
    // copies for every damage tick. Original stream scheduling is unverified.
    pub(super) fn update_elektra_loop(&mut self, firing: bool) {
        Self::update_loop_stream(
            &self.overlay_sounds_dirs,
            self.localized_sounds_dir.as_deref(),
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.elektra_loop,
            "weapon/elektra/elektra_fire_loop.wav",
            firing,
            self.volume,
            1.0,
            None,
        );
    }

    pub(super) fn update_projectile_fly_loops(&mut self, rocket_pos: Option<[f32; 3]>, supersonic_pos: Option<[f32; 3]>) {
        let (r_gain, r_pan) = rocket_pos
            .map(|p| {
                let (l, r) = self.spatial_gains(p, 1000.0);
                let max_lr = l.max(r);
                (max_lr, (max_lr > 0.001).then_some((l / max_lr, r / max_lr)))
            })
            .unwrap_or((0.0, None));
        let (s_gain, s_pan) = supersonic_pos
            .map(|p| {
                let (l, r) = self.spatial_gains(p, 1000.0);
                let max_lr = l.max(r);
                (max_lr, (max_lr > 0.001).then_some((l / max_lr, r / max_lr)))
            })
            .unwrap_or((0.0, None));
        Self::update_loop_stream(
            &self.overlay_sounds_dirs,
            self.localized_sounds_dir.as_deref(),
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.rocket_fly_loop,
            "weapon/rl/fly.wav",
            r_gain > 0.001,
            self.volume,
            r_gain,
            r_pan,
        );
        Self::update_loop_stream(
            &self.overlay_sounds_dirs,
            self.localized_sounds_dir.as_deref(),
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.supersonic_fly_loop,
            "weapon/supersonic/fly1.wav",
            s_gain > 0.001,
            self.volume,
            s_gain,
            s_pan,
        );
    }

    pub(super) fn update_powerup_loop(&mut self, wav: Option<&str>) {
        Self::update_loop_stream(
            &self.overlay_sounds_dirs,
            self.localized_sounds_dir.as_deref(),
            self.sounds_dir.as_deref(),
            &mut self.cache,
            &mut self.powerup_loop,
            wav.unwrap_or("items/protector.wav"),
            wav.is_some(),
            self.volume,
            0.7,
            None,
        );
    }

    pub(super) fn update_door_sounds(&mut self, sounds: crate::frontend::map_view::DoorSounds) {
        for (path, pos) in sounds.one_shots {
            self.play_at(&path, pos, 1.0);
        }
        let best_loop = sounds
            .active_loops
            .into_iter()
            .filter_map(|(path, pos)| {
                let (l, r) = self.spatial_gains(pos, 1000.0);
                let max_lr = l.max(r);
                (max_lr > 0.01).then(|| (path, max_lr, (l / max_lr, r / max_lr)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((path, gain, pan)) = best_loop {
            Self::update_loop_stream(
                &self.overlay_sounds_dirs,
                self.localized_sounds_dir.as_deref(),
                self.sounds_dir.as_deref(),
                &mut self.cache,
                &mut self.door_loop,
                &path,
                self.volume > 0.0,
                self.volume,
                gain,
                Some(pan),
            );
        } else {
            self.stop_door_loop();
        }
    }
}

impl SfxPlayer {
    pub(super) fn shutdown(&mut self) {
        self.stop_all_loops();
        for (s, _, _) in self.streams.drain(..) {
            unsafe { SDL_DestroyAudioStream(s); }
        }
    }
}

impl Drop for SfxPlayer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

