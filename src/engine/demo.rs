//! Safe framing of original SDM recordings. Message contents are not decoded.

use std::io::{self, Read};

const MAX_MESSAGE: usize = 0x2000;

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
}
