//! Bounded framing and partial protocol decoding for original SDM recordings.

use std::io::{self, Read};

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

    /// String reads in the original discard remaining bits in the current byte.
    pub fn read_string(&mut self) -> io::Result<&'a [u8]> {
        let start = self.bit.div_ceil(8);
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
    pub client_number: i16,
    pub max_clients: u8,
    pub game_type: u8,
    pub game_mode: u32,
    pub level_description: &'a [u8],
    pub models: Vec<&'a [u8]>,
}

pub fn parse_game_context_prefix<'a>(reader: &mut BitReader<'a>) -> io::Result<GameContextPrefix<'a>> {
    let version = f32::from_bits(reader.read_bits(32)?);
    let client_number = reader.read_bits(16)? as u16 as i16;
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
    Ok(GameContextPrefix { version, client_number, max_clients, game_type, game_mode, level_description, models })
}

/// Remaining game-context data. Field meanings beyond their wire types are
/// deliberately left neutral until verified against runtime behavior.
#[derive(Debug, PartialEq)]
pub struct GameContext<'a> {
    pub prefix: GameContextPrefix<'a>,
    pub sounds: Vec<&'a [u8]>,
    pub effects: Vec<(&'a [u8], u32)>,
    pub variables: Vec<(&'a [u8], &'a [u8])>,
    pub final_name: &'a [u8],
    pub final_vector: [f32; 3],
    pub final_value: f32,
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
    let final_name = reader.read_string()?;
    let mut final_vector = [0.0; 3];
    for value in &mut final_vector {
        *value = f32::from_bits(reader.read_bits(32)?);
    }
    let final_value = f32::from_bits(reader.read_bits(32)?);
    Ok(GameContext { prefix, sounds, effects, variables, final_name, final_vector, final_value })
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
        let mut reader = BitReader::new(&[0b1010_1101, 0b0000_0011, b'o', b'k', 0]);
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
        assert_eq!((context.version, context.client_number, context.max_clients, context.game_type, context.game_mode), (7.0, -2, 16, 0x84, 1));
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
        assert_eq!(context.final_name, b"sky");
        assert_eq!(context.final_vector, [1.0, 2.0, 3.0]);
        assert_eq!(context.final_value, 4.0);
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
}
