//! Initial, offline SLV BSP archive reader.
//!
//! Based on RendOGL LoadSlvBspModel (0x20012d40) and LoadBspSubmodels
//! (0x200123b0). This does not construct an engine-compatible BSP model:
//! collision, visibility, surfaces, inline models and rendering are missing.

use super::resource::{ResourceArchive, ResourceError};

const ENTRY_LIMIT: usize = 32 * 1024 * 1024;
const MODEL_SIZE: usize = 0x38;

#[derive(Debug, PartialEq)]
pub struct Submodel {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub origin: [f32; 3],
    pub radius: f32,
    /// Converted disk words at offsets 0x24, 0x28 and 0x2c.
    pub source_words: [i32; 3],
}

#[derive(Debug, PartialEq)]
pub struct SlvMetadata {
    pub version: u32,
    pub submodels: Vec<Submodel>,
    /// Exact SObjects bytes; the engine expects a NUL-terminated string.
    pub objects: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SlvError {
    Archive(ResourceError),
    MissingEntry(&'static str),
    InvalidHeader,
    UnsupportedVersion(u32),
    InvalidSubmodels,
    InvalidObjects,
}

impl From<ResourceError> for SlvError {
    fn from(error: ResourceError) -> Self { Self::Archive(error) }
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

fn parse_submodels(bytes: &[u8]) -> Result<Vec<Submodel>, SlvError> {
    if bytes.is_empty() || bytes.len() % MODEL_SIZE != 0 {
        return Err(SlvError::InvalidSubmodels);
    }
    let mut models = Vec::with_capacity(bytes.len() / MODEL_SIZE);
    for data in bytes.chunks_exact(MODEL_SIZE) {
        let value = |offset| f32::from_bits(word(&data[offset..]));
        let mut min = [0.0; 3];
        let mut max = [0.0; 3];
        let mut origin = [0.0; 3];
        let mut squared = 0.0;
        for axis in 0..3 {
            min[axis] = value(axis * 4) - 1.0;
            max[axis] = value(12 + axis * 4) + 1.0;
            origin[axis] = value(24 + axis * 4);
            if !min[axis].is_finite() || !max[axis].is_finite() || !origin[axis].is_finite()
                || min[axis] > max[axis] {
                return Err(SlvError::InvalidSubmodels);
            }
            let extent = min[axis].abs().max(max[axis].abs());
            squared += extent * extent;
        }
        let radius = f32::sqrt(squared);
        if !radius.is_finite() { return Err(SlvError::InvalidSubmodels); }
        models.push(Submodel {
            bounds_min: min, bounds_max: max, origin, radius,
            source_words: [word(&data[36..]) as i32, word(&data[40..]) as i32, word(&data[44..]) as i32],
        });
    }
    Ok(models)
}

impl SlvMetadata {
    pub fn parse(bytes: &[u8]) -> Result<Self, SlvError> {
        let archive = ResourceArchive::parse(bytes)?;
        let read = |name: &'static str| -> Result<Vec<u8>, SlvError> {
            archive.read(name.as_bytes(), ENTRY_LIMIT)?.ok_or(SlvError::MissingEntry(name))
        };
        let header = read("SHeader")?;
        if header.len() != 8 || word(&header) != 0x5053_4253 {
            return Err(SlvError::InvalidHeader);
        }
        let version = word(&header[4..]);
        if version != 50 && version != 51 { return Err(SlvError::UnsupportedVersion(version)); }
        let submodels = parse_submodels(&read("SModels")?)?;
        let objects = read("SObjects")?;
        if objects.last() != Some(&0) { return Err(SlvError::InvalidObjects); }
        Ok(Self { version, submodels, objects })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_submodels() {
        assert_eq!(parse_submodels(&[]), Err(SlvError::InvalidSubmodels));
        assert_eq!(parse_submodels(&[0; 55]), Err(SlvError::InvalidSubmodels));
        let mut bad = [0u8; MODEL_SIZE];
        bad[..4].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        assert_eq!(parse_submodels(&bad), Err(SlvError::InvalidSubmodels));
    }

    #[test]
    fn converts_bounds_like_original() {
        let mut data = [0u8; MODEL_SIZE];
        for (i, v) in [-2f32, -3., -4., 5., 6., 7., 1., 2., 3.].iter().enumerate() {
            data[i * 4..i * 4 + 4].copy_from_slice(&v.to_bits().to_le_bytes());
        }
        let model = parse_submodels(&data).unwrap().remove(0);
        assert_eq!(model.bounds_min, [-3., -4., -5.]);
        assert_eq!(model.bounds_max, [6., 7., 8.]);
        assert_eq!(model.origin, [1., 2., 3.]);
        assert_eq!(model.radius, (149f32).sqrt());
    }

    #[test]
    fn shipped_enter_when_available() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Maps/enter.SLV");
        if !path.is_file() { return; }
        let metadata = SlvMetadata::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(metadata.version == 50 || metadata.version == 51);
        assert!(!metadata.submodels.is_empty());
        assert!(metadata.objects.windows(10).any(|s| s.eq_ignore_ascii_case(b"worldspawn")));
    }
}
