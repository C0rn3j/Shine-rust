//! Folder-backed CD track catalog and Ogg Vorbis decoding.
//!
//! This module is independent of the Windows audio device and engine hooks.

use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};

pub const FIRST_TRACK: u8 = 2;
pub const LAST_TRACK: u8 = 8;

/// Resolve a physical CD track number inside a `Data/Music` directory; track 1 is not an audio file.
pub fn track_path_in_dir(music_dir: &Path, track: u8) -> Option<PathBuf> {
    if !(FIRST_TRACK..=LAST_TRACK).contains(&track) {
        return None;
    }
    Some(music_dir.join(format!("track{track:02}.ogg")))
}

/// Resolve a physical CD track number; track 1 is not an audio file.
pub fn track_path(game_directory: &Path, track: u8) -> Option<PathBuf> {
    track_path_in_dir(&game_directory.join("Data").join("Music"), track)
}

/// Decode interleaved signed 16-bit PCM. The caller owns audio-device playback.
pub struct DecodedTrack {
    pub channels: u8,
    pub sample_rate: u32,
    pub samples: Vec<i16>,
}

pub fn decode_vorbis<R: Read + Seek>(reader: R) -> Result<DecodedTrack, String> {
    let mut decoder = lewton::inside_ogg::OggStreamReader::new(reader)
        .map_err(|error| format!("invalid Ogg Vorbis stream: {error}"))?;
    let channels = decoder.ident_hdr.audio_channels;
    let sample_rate = decoder.ident_hdr.audio_sample_rate;
    let mut samples = Vec::new();
    loop {
        match decoder.read_dec_packet_itl() {
            Ok(Some(packet)) => samples.extend(packet),
            Ok(None) => break,
            Err(error) => return Err(format!("Ogg Vorbis decoding failed: {error}")),
        }
    }
    Ok(DecodedTrack { channels, sample_rate, samples })
}

pub fn load_track_from_dir(music_dir: &Path, track: u8) -> Result<DecodedTrack, String> {
    let path = track_path_in_dir(music_dir, track)
        .ok_or_else(|| format!("unsupported CD track {track}"))?;
    let file = File::open(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    decode_vorbis(BufReader::new(file)).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_track(game_directory: &Path, track: u8) -> Result<DecodedTrack, String> {
    load_track_from_dir(&game_directory.join("Data").join("Music"), track)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn maps_only_supported_physical_tracks() {
        let root = Path::new("game");
        assert_eq!(track_path(root, 2), Some(root.join("Data/Music/track02.ogg")));
        assert_eq!(track_path(root, 8), Some(root.join("Data/Music/track08.ogg")));
        assert_eq!(track_path_in_dir(Path::new("../Data/Music"), 2), Some(PathBuf::from("../Data/Music/track02.ogg")));
        for track in [0, 1, 9, 255] {
            assert_eq!(track_path(root, track), None);
            assert_eq!(track_path_in_dir(Path::new("../Data/Music"), track), None);
        }
    }

    #[test]
    fn invalid_stream_is_an_error() {
        assert!(decode_vorbis(Cursor::new(b"not an ogg file")).is_err());
    }

    #[test]
    fn missing_file_is_an_error() {
        let root = std::env::temp_dir().join(format!("shine-missing-music-{}", std::process::id()));
        assert!(load_track(&root, 2).is_err());
    }
}
