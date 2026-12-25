//! SBSP v50/v51 archive output and editing.
mod collision;
mod curve;
mod draw;
mod effect;
mod fog;
mod format;
pub(crate) use format::TEX_SIZE;
pub use format::{Format, convert};
mod inline;
mod junction;
pub(crate) mod materials;
mod mesh;
pub(crate) mod patch;
mod relight;
mod tess;
use crate::map::{Entity, parse_map};
use crate::objects::{TEXT_LIMIT, serialize_for};
use crate::spck::{ResourceArchive, word};
pub use collision::{
    BspOptions, Stages, compile_bsp, compile_collision, compile_collision_as, compile_with_options,
    compile_world,
};
pub use relight::{relight, relight_with_options, relight_with_textures};
use std::collections::BTreeMap;

pub const FILE_LIMIT: usize = 256 * 1024 * 1024;
/// Apply the same defaults used by a textured build to diagnostic input.
pub fn resolve_materials(dir: &std::path::Path, entities: &mut [Entity<'_>]) -> Result<(), String> {
    materials::Materials::load(dir, entities, false)?.apply(entities);
    Ok(())
}
const MODEL_SIZE: usize = 56;

mod lzss;
fn compress(text: &[u8]) -> Vec<u8> {
    lzss::encode(text)
}

/// Restore only the unused SPCK header word and bytes after each directory
/// name's NUL. The original writer left these stack bytes uninitialized.
/// Accept only an identical directory sequence; never import a payload.
pub fn restore_padding(output: &mut [u8], reference: &[u8]) -> Result<(), String> {
    let dest = open(output)?;
    let src = open(reference)?;
    if !dest
        .entries()
        .iter()
        .map(|e| e.name)
        .eq(src.entries().iter().map(|e| e.name))
    {
        return Err("padding reference has a different entry sequence".into());
    }
    let mut a = word(output, 16) as usize;
    let mut b = word(reference, 16) as usize;
    let mut spans = Vec::new();
    for entry in dest.entries() {
        // Require the generated, interleaved layout before writing any bytes.
        if a < 20
            || entry.file_offset as usize != a + 88
            || (word(output, a + 72) != u32::MAX
                && word(output, a + 72) as usize != a + 88 + entry.stored_size as usize)
        {
            return Err("unexpected output directory layout".into());
        }
        let start = entry.name.len() + 1;
        if start > 64 {
            return Err("unterminated entry name".into());
        }
        spans.push((a + start..a + 64, b + start..b + 64));
        a = word(output, a + 72) as usize;
        b = word(reference, b + 72) as usize;
    }
    output[8..12].copy_from_slice(&reference[8..12]);
    for (to, from) in spans {
        output[to].copy_from_slice(&reference[from]);
    }
    Ok(())
}

// Interleaved SPCK v1 records, with absolute previous/next directory offsets.
fn archive(entries: &[(&str, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let bytes = pack(entries)?;
    let parsed = open(&bytes)?;
    for (name, data) in entries {
        if lump(&parsed, name, data.len())? != *data {
            return Err(format!("{name} readback mismatch"));
        }
    }
    Ok(bytes)
}

fn pack(entries: &[(&str, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut bytes = b"SPCK".to_vec();
    for field in [1u32, 0, entries.len() as u32, 20] {
        bytes.extend(field.to_le_bytes());
    }
    let mut previous = u32::MAX;
    for (i, (name, data)) in entries.iter().enumerate() {
        let record = bytes.len();
        if name.len() >= 64 || data.len() > FILE_LIMIT {
            return Err(format!("invalid SLV entry {name}"));
        }
        let codec = if *name == "SHeader" { 0 } else { 2 };
        let stored = if codec == 0 {
            data.clone()
        } else {
            compress(data)
        };
        let payload = record + 88;
        let end = payload + stored.len();
        if end > FILE_LIMIT {
            return Err("SLV exceeds file limit".into());
        }
        let next = if i + 1 == entries.len() {
            u32::MAX
        } else {
            end as u32
        };
        bytes.extend_from_slice(name.as_bytes());
        bytes.resize(record + 64, 0);
        for field in [
            stored.len() as u32,
            payload as u32,
            next,
            previous,
            0,
            codec,
        ] {
            bytes.extend(field.to_le_bytes());
        }
        bytes.extend(stored);
        previous = record as u32;
    }
    Ok(bytes)
}

fn lump(archive: &ResourceArchive<'_>, name: &str, limit: usize) -> Result<Vec<u8>, String> {
    archive
        .read(name.as_bytes(), limit)
        .map_err(|e| format!("{name}: {e:?}"))?
        .ok_or_else(|| format!("missing {name}"))
}

fn open(bytes: &[u8]) -> Result<ResourceArchive<'_>, String> {
    if bytes.len() > FILE_LIMIT || bytes.len() < 20 || word(bytes, 12) > 1024 {
        return Err("invalid SLV size or directory count".into());
    }
    let archive = ResourceArchive::parse(bytes).map_err(|e| format!("SPCK: {e:?}"))?;
    Format::read(&archive)?;
    for name in ["SHeader", "SObjects", "SModels"] {
        if archive
            .entries()
            .iter()
            .filter(|e| e.name.eq_ignore_ascii_case(name.as_bytes()))
            .count()
            != 1
        {
            return Err(format!("expected exactly one {name} entry"));
        }
    }
    Ok(archive)
}

pub fn object_text(bytes: &[u8]) -> Result<Vec<u8>, String> {
    lump(&open(bytes)?, "SObjects", TEXT_LIMIT)
}

// Compiled objects list the most recently set property first.
fn key<'a>(entity: &Entity<'a>, name: &[u8]) -> &'a [u8] {
    entity
        .properties
        .iter()
        .find(|p| p.0 == name)
        .map_or(b"", |p| p.1)
}

#[derive(Debug, PartialEq)]
struct Binding<'a> {
    class: &'a [u8],
    origin: &'a [u8],
}

#[derive(Debug, PartialEq)]
struct Bindings<'a> {
    inline: BTreeMap<usize, Binding<'a>>,
    embedded: Vec<[&'a [u8]; 5]>,
}

fn model_bindings(text: &[u8], count: usize) -> Result<Bindings<'_>, String> {
    let source = text
        .strip_suffix(&[0])
        .ok_or("missing SObjects terminator")?;
    let entities = parse_map(source)?;
    if !key(&entities[0], b"classname").eq_ignore_ascii_case(b"worldspawn") {
        return Err("first entity must be worldspawn".into());
    }
    let mut bindings = BTreeMap::new();
    let mut embedded = Vec::new();
    for entity in &entities[1..] {
        let class = key(entity, b"classname");
        if class.eq_ignore_ascii_case(b"map_model") || class.eq_ignore_ascii_case(b"map_effect") {
            let asset = if class.eq_ignore_ascii_case(b"map_model") {
                key(entity, b"model")
            } else {
                key(entity, b"clefname")
            };
            embedded.push([
                class,
                asset,
                key(entity, b"origin"),
                key(entity, b"angle"),
                key(entity, b"angles"),
            ]);
        }
        if let Some(suffix) = key(entity, b"model").strip_prefix(b"*") {
            let index = std::str::from_utf8(suffix)
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|&i| i > 0 && i < count)
                .ok_or("invalid inline model index")?;
            let binding = Binding {
                class: key(entity, b"classname"),
                origin: key(entity, b"origin"),
            };
            if bindings.insert(index, binding).is_some() {
                return Err(format!("duplicate inline model *{index}"));
            }
        }
    }
    if bindings.len() + 1 != count {
        return Err("inline model count differs from SModels".into());
    }
    Ok(Bindings {
        inline: bindings,
        embedded,
    })
}

pub fn update_objects(bytes: &[u8], entities: &[Entity<'_>]) -> Result<Vec<u8>, String> {
    let archive = open(bytes)?;
    let models = lump(&archive, "SModels", 2048 * MODEL_SIZE)?;
    if models.is_empty() || models.len() % MODEL_SIZE != 0 {
        return Err("invalid SModels size".into());
    }
    let count = models.len() / MODEL_SIZE;
    let old = lump(&archive, "SObjects", TEXT_LIMIT)?;
    let new = serialize_for(entities, Format::read(&archive)?)?;
    let before = model_bindings(&old, count)?;
    let after = model_bindings(&new, count)?;
    if before.embedded != after.embedded {
        return Err("embedded model or effect changed; rebuild geometry".into());
    }
    if before.inline != after.inline {
        return Err("inline model classes or origins changed; rebuild geometry".into());
    }
    let result = replace_lump(bytes, &archive, b"SObjects", &new)?;
    if object_text(&result)? != new {
        return Err("SObjects readback mismatch".into());
    }
    Ok(result)
}

/// Add or replace SVisibility without recompressing unrelated archive entries.
pub fn update_visibility(
    bytes: &[u8],
    portals: &str,
    fast: bool,
    no_sort: bool,
) -> Result<Vec<u8>, String> {
    update_visibility_with_options(
        bytes,
        portals,
        crate::vis::VisOptions {
            fast,
            no_sort,
            ..Default::default()
        },
    )
}

pub fn update_visibility_with_options(
    bytes: &[u8],
    portals: &str,
    options: crate::vis::VisOptions,
) -> Result<Vec<u8>, String> {
    let archive = open(bytes)?;
    let leaves = lump(&archive, "SLeafs", 65536 * 48)?;
    let (records, tail) = leaves.as_chunks::<48>();
    if !tail.is_empty() || records.len() < 2 {
        return Err("invalid SLeafs size".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for leaf in &records[1..] {
        let id = word(leaf, 0) as i32;
        if id >= 0 {
            ids.insert(id as usize);
        }
    }
    if ids.iter().copied().ne(0..ids.len()) {
        return Err("invalid BSP cluster sequence".into());
    }
    let data = crate::vis::compile_with_options(portals, ids.len(), options)?;
    let name = b"SVisibility";
    let count = archive
        .entries()
        .iter()
        .filter(|e| e.name.eq_ignore_ascii_case(name))
        .count();
    let result = match count {
        0 => {
            let mut last = word(bytes, 16) as usize;
            for _ in 1..archive.entries().len() {
                last = word(bytes, last + 72) as usize;
            }
            let stored = compress(&data);
            let pos = bytes.len();
            if pos + 88 + stored.len() > FILE_LIMIT {
                return Err("SLV exceeds file limit".into());
            }
            let mut out = bytes.to_vec();
            out[12..16].copy_from_slice(&(word(bytes, 12) + 1).to_le_bytes());
            out[last + 72..last + 76].copy_from_slice(&(pos as u32).to_le_bytes());
            out.extend(name);
            out.resize(pos + 64, 0);
            for v in [
                stored.len() as u32,
                (pos + 88) as u32,
                u32::MAX,
                last as u32,
                0,
                2,
            ] {
                out.extend(v.to_le_bytes());
            }
            out.extend(stored);
            out
        }
        1 => replace_lump(bytes, &archive, name, &data)?,
        _ => return Err("duplicate SVisibility".into()),
    };
    if lump(&open(&result)?, "SVisibility", data.len())? != data {
        return Err("SVisibility readback mismatch".into());
    }
    Ok(result)
}

// Splice only the selected payload, shifting absolute offsets where necessary.
// Preserve the original directory layout, record padding and opaque metadata.
fn replace_lump(
    bytes: &[u8],
    archive: &ResourceArchive<'_>,
    name: &[u8],
    text: &[u8],
) -> Result<Vec<u8>, String> {
    let objects = archive.find(name).ok_or("missing SLV entry")?;
    let start = objects.file_offset as usize;
    let end = start + objects.stored_size as usize;
    let payload = if objects.compression == 2 {
        compress(text)
    } else {
        text.to_vec()
    };
    let size = bytes.len() - (end - start) + payload.len();
    if start < 20 || end == start || size > FILE_LIMIT {
        return Err("invalid SLV entry region or output size".into());
    }
    let shift = |offset: usize| {
        if offset >= end {
            offset - (end - start) + payload.len()
        } else {
            offset
        }
    };
    let mut record = word(bytes, 16) as usize;
    let mut prev = u32::MAX;
    let mut regions = Vec::with_capacity(2 * archive.entries().len() + 1);
    regions.push(0..20);
    for entry in archive.entries() {
        let pos = entry.file_offset as usize;
        regions.push(record..record + 88);
        if entry.stored_size > 0 {
            regions.push(pos..pos + entry.stored_size as usize);
        }
        record = word(bytes, record + 72) as usize;
    }
    regions.sort_by_key(|r| r.start);
    if regions.windows(2).any(|p| p[0].end > p[1].start) {
        return Err("overlapping SPCK records or payloads".into());
    }
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(&bytes[..start]);
    out.extend_from_slice(&payload);
    out.extend_from_slice(&bytes[end..]);
    record = word(bytes, 16) as usize;
    out[16..20].copy_from_slice(&(shift(record) as u32).to_le_bytes());
    for entry in archive.entries() {
        let next = word(bytes, record + 72);
        let dest = shift(record);
        let size = if entry.name.eq_ignore_ascii_case(name) {
            payload.len() as u32
        } else {
            entry.stored_size
        };
        let offset = shift(entry.file_offset as usize) as u32;
        let link = if (next as i32) < 0 {
            next
        } else {
            shift(next as usize) as u32
        };
        for (i, value) in [size, offset, link, prev].into_iter().enumerate() {
            let p = dest + 64 + i * 4;
            out[p..p + 4].copy_from_slice(&value.to_le_bytes());
        }
        prev = dest as u32;
        record = next as usize;
    }
    Ok(out)
}
