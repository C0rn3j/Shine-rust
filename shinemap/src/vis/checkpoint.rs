//! Trusted local checkpoints. Only finished directed portal rows are reusable.
use super::{Bits, VisOptions};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
    sync::{Mutex, OnceLock},
};

// Bump when portal numbering, sort dependencies or clipping semantics change.
const MAGIC: &[u8] = b"ShineMap VIS 2\n";

pub(super) struct Checkpoint(Mutex<Option<File>>);

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

impl Checkpoint {
    pub(super) fn open(
        path: &Path,
        text: &str,
        options: VisOptions,
        rows: &[OnceLock<Result<Bits, String>>],
        zero_plane: bool,
    ) -> io::Result<Self> {
        let invalid = |msg| io::Error::new(io::ErrorKind::InvalidData, msg);
        let mut header = MAGIC.to_vec();
        header.extend([
            options.no_sort as u8,
            options.merge as u8,
            // Reject older rows computed with a substitute fan plane only
            // on graphs affected by the collinear opening correction.
            options.no_passage as u8 | ((zero_plane as u8) << 1),
        ]);
        header.extend((rows.len() as u32).to_le_bytes());
        header.extend((text.len() as u64).to_le_bytes());
        let (mut file, new) = match File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(file) => (file, true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if !path.symlink_metadata()?.is_file() {
                    return Err(invalid("expected a regular VIS checkpoint file"));
                }
                (File::options().read(true).write(true).open(path)?, false)
            }
            Err(e) => return Err(e),
        };
        file.try_lock().map_err(io::Error::from)?;
        if new {
            file.write_all(&header)?;
            file.write_all(text.as_bytes())?;
            return Ok(Self(Mutex::new(Some(file))));
        }
        let mut buf = vec![0; header.len()];
        file.read_exact(&mut buf)?;
        if buf != header {
            return Err(invalid(
                "VIS checkpoint version, input size or options differ",
            ));
        }
        buf.resize(65536, 0);
        for chunk in text.as_bytes().chunks(buf.len()) {
            file.read_exact(&mut buf[..chunk.len()])?;
            if &buf[..chunk.len()] != chunk {
                return Err(invalid("VIS checkpoint portal text differs"));
            }
        }
        let size = 4 + rows.len().div_ceil(64) * 8 + 8;
        let bytes = file
            .metadata()?
            .len()
            .checked_sub((header.len() + text.len()) as u64)
            .ok_or_else(|| invalid("truncated VIS checkpoint"))?;
        if bytes > (rows.len() * size) as u64 {
            return Err(invalid("oversized VIS checkpoint"));
        }
        let count = bytes as usize / size;
        let tail_bits = rows.len() % 64;
        // A killed writer can leave one short record. The cursor stays at
        // its start so the next successful append replaces that fragment.
        buf.resize(size, 0);
        for _ in 0..count {
            file.read_exact(&mut buf)?;
            let (data, hash) = buf.split_at(size - 8);
            if checksum(data).to_le_bytes() != hash {
                return Err(invalid("damaged VIS checkpoint row"));
            }
            let id = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
            let row = Bits(
                data[4..]
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|&w| u64::from_le_bytes(w))
                    .collect(),
            );
            // Only the last word can contain bits beyond the portal count.
            if tail_bits != 0 && row.0.last().unwrap() >> tail_bits != 0 {
                return Err(invalid("invalid VIS checkpoint padding"));
            }
            rows.get(id)
                .ok_or_else(|| invalid("invalid VIS checkpoint index"))?
                .set(Ok(row))
                .map_err(|_| invalid("duplicate VIS checkpoint row"))?;
        }
        eprintln!("ShineMap: reused {count}/{} exact VIS rows", rows.len());
        Ok(Self(Mutex::new(Some(file))))
    }

    pub(super) fn save(&self, id: usize, row: &Bits) -> Result<(), String> {
        let mut data = Vec::with_capacity(12 + row.0.len() * 8);
        data.extend((id as u32).to_le_bytes());
        for word in &row.0 {
            data.extend(word.to_le_bytes());
        }
        data.extend(checksum(&data).to_le_bytes());
        let mut writer = self.0.lock().unwrap();
        let file = writer.as_mut().ok_or("VIS checkpoint write failed")?;
        if let Err(e) = file.write_all(&data) {
            // No subsequent worker may append after a short write.
            *writer = None;
            return Err(format!("writing VIS checkpoint: {e}"));
        }
        Ok(())
    }
}

#[test]
fn checkpoint_rejects_only_unused_bits_in_the_last_word() {
    let dir = std::env::temp_dir().join(format!("shinemap-padding-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("rows.vis");
    for n in [2, 62, 64, 66, 126, 128, 130] {
        let open = || {
            let rows: Vec<_> = (0..n).map(|_| OnceLock::new()).collect();
            Checkpoint::open(&path, "test", VisOptions::default(), &rows, false)
        };
        let mut row = Bits::new(n);
        for i in 0..n {
            row.set(i);
        }
        open().unwrap().save(0, &row).unwrap();
        drop(open().unwrap());
        if n % 64 != 0 {
            // Use save so the malformed row has a valid checksum.
            row.set(n);
            open().unwrap().save(1, &row).unwrap();
            let error = open().err().unwrap();
            assert_eq!(error.to_string(), "invalid VIS checkpoint padding");
        }
        std::fs::remove_file(&path).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn checkpoint_requires_identical_portals_and_exclusive_access() {
    let dir = std::env::temp_dir().join(format!("shinemap-lock-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("rows.vis");
    let open = |text| Checkpoint::open(&path, text, VisOptions::default(), &[], false);
    let file = open("PRT1\n1\n0\n").unwrap();
    assert!(open("PRT1\n1\n0\n").is_err());
    drop(file);
    assert!(Checkpoint::open(&path, "PRT1\n1\n0\n", VisOptions::default(), &[], true).is_err());
    assert!(open("PRT1\n2\n0\n").is_err());
    drop(open("PRT1\n1\n0\n").unwrap());
    let mut stale = std::fs::read(&path).unwrap();
    stale[..MAGIC.len()].copy_from_slice(b"ShineMap VIS 1\n");
    std::fs::write(&path, stale).unwrap();
    assert!(open("PRT1\n1\n0\n").is_err());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
