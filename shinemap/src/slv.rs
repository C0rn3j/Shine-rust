//! SBSP v50/v51 archive output and editing.
mod collision;
mod curve;
mod decompile;
pub use decompile::{MapExport, decompile_map, decompile_map_with_axes};
mod draw;
mod effect;
mod fog;
mod format;
pub(crate) use format::TEX_SIZE;
pub use format::{Format, convert};
mod inline;
mod junction;
pub(crate) mod materials;
pub use materials::effector_images;
mod mesh;
pub use mesh::{model_preview, recover_model};
mod object_geometry;
pub(crate) mod patch;
mod relight;
mod restore;
pub use restore::{restore_inline_collision, restore_world_collision};
pub(crate) mod tess;
use crate::map::{Entity, parse_map};
use crate::objects::{TEXT_LIMIT, serialize_for};
use crate::spck::{ResourceArchive, word};
pub use collision::{
    BspOptions, BspSidecar, Stages, build_portals, build_portals_with_options, check_leaks,
    check_leaks_with_options, compile_bsp, compile_collision, compile_collision_as,
    compile_with_assets, compile_with_options, compile_with_vis_checkpoint, compile_world,
    debug_map,
};
pub use relight::{relight, relight_with_assets, relight_with_options, relight_with_textures};
use std::path::Path;

/// Per-build directories. Omitted effectors and models use siblings of Textures.
#[derive(Clone, Copy, Default)]
pub struct AssetPaths<'a> {
    pub textures: Option<&'a Path>,
    pub effectors: Option<&'a Path>,
    pub models: Option<&'a Path>,
}

impl<'a> From<Option<&'a Path>> for AssetPaths<'a> {
    fn from(textures: Option<&'a Path>) -> Self {
        Self {
            textures,
            ..Default::default()
        }
    }
}
use std::collections::BTreeMap;

pub const FILE_LIMIT: usize = 256 * 1024 * 1024;

fn legacy_rank(name: &[u8]) -> usize {
    let order = [
        "SHeader",
        "SPlanes",
        "SLeafs",
        "SVertexes",
        "SIndexes",
        "SNodes",
        "STexInfo",
        "SSurfaces",
        "SBrushes",
        "SFog",
        "SBrushSides",
        "SLeafFaces",
        "SLeafBrushes",
        "SModels",
        "SLighting",
        "SLStyleData",
        "SLStyles",
        "SVisibility",
        "SObjects",
        "SGridPoints",
    ];
    order
        .iter()
        .position(|v| name.eq_ignore_ascii_case(v.as_bytes()))
        .unwrap_or(order.len())
}

/// Restore the compiler's directory order after standalone passes without
/// recompressing any entries. Refuse to discard gaps or trailing data.
pub fn legacy_order(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let archive = open(&bytes)?;
    let mut records = Vec::new();
    let mut pos = 20;
    let mut next = word(&bytes, 16);
    for entry in archive.entries() {
        if next as usize != pos || entry.file_offset as usize != pos + 88 {
            return Err("legacy ordering requires an interleaved archive".into());
        }
        next = word(&bytes, pos + 72);
        let end = pos + 88 + entry.stored_size as usize;
        records.push((legacy_rank(entry.name), &bytes[pos..end]));
        pos = end;
    }
    if pos != bytes.len() {
        return Err("unexpected trailing data in legacy archive".into());
    }
    if records.is_sorted_by_key(|r| r.0) {
        return Ok(bytes);
    }
    records.sort_by_key(|r| r.0);
    let mut result = Vec::with_capacity(bytes.len());
    result.extend_from_slice(&bytes[..20]);
    let mut prev = u32::MAX;
    for (_, record) in records {
        let start = result.len();
        result.extend_from_slice(record);
        let next = if result.len() == bytes.len() {
            u32::MAX
        } else {
            result.len() as u32
        };
        for (i, value) in [(68, (start + 88) as u32), (72, next), (76, prev)] {
            result[start + i..start + i + 4].copy_from_slice(&value.to_le_bytes());
        }
        prev = start as u32;
    }
    open(&result)?;
    Ok(result)
}

/// Apply the same defaults used by a textured build to diagnostic input.
pub fn resolve_materials(dir: &std::path::Path, entities: &mut [Entity<'_>]) -> Result<(), String> {
    resolve_materials_as(dir, entities, Format::V50)
}

pub fn resolve_materials_as(
    dir: &std::path::Path,
    entities: &mut [Entity<'_>],
    format: Format,
) -> Result<(), String> {
    materials::Materials::load(Some(dir).into(), entities, format, false, false)?
        .apply(entities, false);
    Ok(())
}
const MODEL_SIZE: usize = 56;

mod lzss;
// 0042a750 accumulates each stored corner component in a float before
// dividing by the corner count. BSP and atlas layout emit the two UV sets
// separately, while the original adds the center after both projections.
pub(crate) fn fan_average<const N: usize>(corners: &[u8], offset: usize) -> [f32; N] {
    let mut sums = [0f32; N];
    let vertices = corners.as_chunks::<44>().0;
    for v in vertices {
        for (k, sum) in sums.iter_mut().enumerate() {
            *sum += f32::from_bits(crate::spck::word(v, offset + k * 4));
        }
    }
    sums.map(|v| v / vertices.len() as f32)
}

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
fn archive(entries: &[(&str, Vec<u8>)], workers: crate::Workers) -> Result<Vec<u8>, String> {
    let bytes = pack(entries, workers)?;
    let parsed = open(&bytes)?;
    for (name, data) in entries {
        if lump(&parsed, name, data.len())? != *data {
            return Err(format!("{name} readback mismatch"));
        }
    }
    Ok(bytes)
}

fn pack(entries: &[(&str, Vec<u8>)], workers: crate::Workers) -> Result<Vec<u8>, String> {
    let mut bytes = b"SPCK".to_vec();
    for field in [1u32, 0, entries.len() as u32, 20] {
        bytes.extend(field.to_le_bytes());
    }
    let mut previous = u32::MAX;
    // Each entry has a fresh LZSS dictionary. Keep small archives serial
    // and avoid buffering several large compressed payloads at once.
    let mut total = 0usize;
    for (name, data) in entries {
        if name.len() >= 64 || data.len() > FILE_LIMIT {
            return Err(format!("invalid SLV entry {name}"));
        }
        total = total.saturating_add(data.len());
    }
    let workers = if (256 * 1024..=32 * 1024 * 1024).contains(&total) {
        workers
    } else {
        crate::Workers::default()
    };
    workers.ordered(
        entries.len(),
        1,
        |i| {
            let (name, data) = &entries[i];
            Ok(if *name == "SHeader" {
                (0, data.clone())
            } else {
                (2, compress(data))
            })
        },
        |i, (codec, stored)| {
            let name = entries[i].0;
            let record = bytes.len();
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
            Ok(())
        },
    )?;
    Ok(bytes)
}

#[test]
fn parallel_packing_preserves_payloads_and_directory_links() {
    let entries = [
        ("SHeader", Format::V51.header().to_vec()),
        ("SObjects", b"{}\n".to_vec()),
        ("SVertexes", (0..=255).cycle().take(175_000).collect()),
        ("SModels", vec![0; MODEL_SIZE]),
        ("SLighting", vec![255; 128 * 128 * 3 * 3]),
        ("SGridPoints", Vec::new()),
    ];
    let serial = archive(&entries, crate::Workers::default()).unwrap();
    for count in [2, 4, 16] {
        let parallel = archive(&entries, crate::Workers::new(count).unwrap()).unwrap();
        assert!(parallel == serial, "{count} workers");
    }
}

fn lump(archive: &ResourceArchive<'_>, name: &str, limit: usize) -> Result<Vec<u8>, String> {
    archive
        .read(name.as_bytes(), limit)
        .map_err(|e| format!("{name}: {e:?}"))?
        .ok_or_else(|| format!("missing {name}"))
}

fn records<const N: usize>(
    file: &ResourceArchive<'_>,
    name: &str,
    max: usize,
) -> Result<Vec<u8>, String> {
    let data = lump(file, name, max * N)?;
    if data.is_empty() || data.len() % N != 0 {
        return Err(format!("invalid {name} size"));
    }
    Ok(data)
}

fn span(
    r: &[u8],
    offset: usize,
    limit: usize,
    name: &str,
) -> Result<std::ops::Range<usize>, String> {
    let first = word(r, offset) as usize;
    let count = word(r, offset + 4) as usize;
    if first > limit || count > limit - first {
        return Err(format!("invalid {name} span"));
    }
    Ok(first..first + count)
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
    lighting: LightingInputs<'a>,
}

// Keep source order: switched styles are assigned by first targetname,
// and a spotlight uses the first matching target's position.
#[derive(Debug, PartialEq)]
struct LightingInputs<'a> {
    world: [&'a [u8]; 5],
    planets: Vec<[&'a [u8]; 3]>,
    lights: Vec<LightBinding<'a>>,
}

#[derive(Debug, PartialEq)]
struct LightBinding<'a> {
    fields: [&'a [u8]; 11],
    target_origin: Option<&'a [u8]>,
}

fn lighting_inputs<'a>(entities: &[Entity<'a>], format: Format) -> LightingInputs<'a> {
    let mut targets = BTreeMap::new();
    for e in entities {
        let name = key(e, b"targetname");
        if !name.is_empty() {
            targets
                .entry(format.light_target(name))
                .or_insert_with(|| key(e, b"origin"));
        }
    }
    let mut inputs = LightingInputs {
        world: [
            b"ambient".as_slice(),
            b"_color",
            b"sunorg",
            b"suncolor",
            b"skycolor",
        ]
        .map(|k| key(&entities[0], k)),
        planets: Vec::new(),
        lights: Vec::new(),
    };
    for e in entities {
        let class = key(e, b"classname");
        if class.eq_ignore_ascii_case(b"planet") {
            inputs
                .planets
                .push([b"spawnflags".as_slice(), b"origin", b"suncolor"].map(|k| key(e, k)));
        } else if class
            .get(..5)
            .is_some_and(|c| c.eq_ignore_ascii_case(b"light"))
        {
            let fields = [
                b"classname".as_slice(),
                b"origin",
                b"light",
                b"_light",
                b"_color",
                b"radius",
                b"spawnflags",
                b"target",
                b"targetname",
                b"style",
                b"_style",
            ];
            inputs.lights.push(LightBinding {
                fields: fields.map(|k| key(e, k)),
                target_origin: targets
                    .get(&format.light_target(key(e, b"target")))
                    .copied(),
            });
        }
    }
    inputs
}

fn model_bindings(text: &[u8], count: usize, format: Format) -> Result<Bindings<'_>, String> {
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
        lighting: lighting_inputs(&entities, format),
    })
}

pub fn update_objects(bytes: &[u8], entities: &[Entity<'_>]) -> Result<Vec<u8>, String> {
    Ok(update_objects_with_status(bytes, entities)?.bytes)
}

pub struct ObjectUpdate {
    pub bytes: Vec<u8>,
    /// Existing light data was preserved despite changed lighting inputs.
    pub needs_relight: bool,
}

pub fn update_objects_with_status(
    bytes: &[u8],
    entities: &[Entity<'_>],
) -> Result<ObjectUpdate, String> {
    update_objects_with_options(bytes, entities, None, BspOptions::default())
}

/// Replay the original material defaults and brush filters when checking a
/// full source map. The input archive determines the disk format.
pub fn update_objects_with_options(
    bytes: &[u8],
    entities: &[Entity<'_>],
    textures: Option<&std::path::Path>,
    options: BspOptions,
) -> Result<ObjectUpdate, String> {
    update_objects_with_assets(bytes, entities, textures.into(), options)
}

/// Also reproduce the original compiler's growing STexInfo table on
/// full-source -onlyobjs passes. Existing records must stay intact.
pub fn update_objects_with_texture_replay(
    bytes: &[u8],
    entities: &[Entity<'_>],
    assets: AssetPaths<'_>,
    options: BspOptions,
) -> Result<ObjectUpdate, String> {
    if !options.legacy_bugs
        || !entities
            .iter()
            .any(|e| !e.brushes.is_empty() || !e.patches.is_empty())
    {
        return Err("texture replay requires --legacy-bugs and a full source MAP".into());
    }
    let mut update = update_objects_with_assets(bytes, entities, assets, options)?;
    let archive = open(&update.bytes)?;
    let format = Format::read(&archive)?;
    let disk = lump(&archive, "STexInfo", 32768 * TEX_SIZE)?;
    let table = collision::append_object_textures(
        entities,
        assets,
        BspOptions { format, ..options },
        &disk,
    )?;
    if table != disk {
        update.bytes = replace_lump(&update.bytes, &archive, b"STexInfo", &table)?;
    }
    Ok(update)
}

pub fn update_objects_with_assets(
    bytes: &[u8],
    entities: &[Entity<'_>],
    assets: AssetPaths<'_>,
    options: BspOptions,
) -> Result<ObjectUpdate, String> {
    let archive = open(bytes)?;
    let models = lump(&archive, "SModels", 2048 * MODEL_SIZE)?;
    if models.is_empty() || models.len() % MODEL_SIZE != 0 {
        return Err("invalid SModels size".into());
    }
    let count = models.len() / MODEL_SIZE;
    let old = lump(&archive, "SObjects", TEXT_LIMIT)?;
    let format = Format::read(&archive)?;
    let options = BspOptions { format, ..options };
    options.validate_recovery()?;
    let mut source = std::borrow::Cow::Borrowed(entities);
    let mut raw = std::borrow::Cow::Borrowed(entities);
    let mut materials = None;
    let mut changes = collision::TextureChanges::default();
    // Test before filtering: removing every source brush must not turn a
    // full map into an unchecked property-only export.
    let has_geometry = entities
        .iter()
        .any(|e| !e.brushes.is_empty() || !e.patches.is_empty());
    if has_geometry {
        if assets.textures.is_some() || assets.effectors.is_some() {
            let loaded =
                materials::Materials::load(assets, entities, format, false, options.legacy_bugs)?;
            loaded.apply(source.to_mut(), options.legacy_bugs);
            materials = Some(loaded);
        }
        // A zero-power light patch can reuse a brush texture whose
        // fractional SES power truncated to zero, then set it to 200.
        let mut replay = materials.is_some()
            && source
                .iter()
                .flat_map(|e| e.brushes.iter().flatten())
                .any(|f| matches!(f.overrides, Some([_, flags, 0]) if flags & 1 != 0))
            && entities
                .iter()
                .flat_map(|e| &e.patches)
                .any(|p| p.parameters[1] as i32 == 0);
        if options.no_water || options.no_detail {
            for (entity, original) in source.to_mut().iter_mut().zip(raw.to_mut()) {
                // Preserve the position of explicit patches relative to
                // curve brushes when earlier brushes are filtered out.
                let mut retained = vec![0];
                let mut resolved = entity.brushes.iter();
                original.brushes.retain(|faces| {
                    let skip = options.skips_brush(resolved.next().unwrap());
                    retained.push(retained.last().unwrap() + usize::from(!skip));
                    if skip && let Some(m) = &materials {
                        replay |= faces.iter().any(|f| m.defaults_for(f)[0] & 0x80 != 0);
                    }
                    !skip
                });
                entity.brushes.retain(|b| !options.skips_brush(b));
                for n in &mut entity.patch_brush_counts {
                    *n = retained.get(*n).copied().unwrap_or(entity.brushes.len());
                }
            }
        }
        if replay {
            changes = collision::replay_textures(entities, assets, options)?;
        }
    }
    let entities = &source[..];
    let new = serialize_for(entities, format)?;
    let before = model_bindings(&old, count, format)?;
    let after = model_bindings(&new, count, format)?;
    if before.embedded != after.embedded {
        return Err("embedded model or effect changed; rebuild geometry".into());
    }
    if before.inline != after.inline {
        return Err("inline model classes or origins changed; rebuild geometry".into());
    }
    if has_geometry {
        object_geometry::check(
            &archive,
            &models,
            entities,
            &raw,
            options,
            materials.as_ref(),
            changes,
        )?;
    }
    let result = replace_lump(bytes, &archive, b"SObjects", &new)?;
    if object_text(&result)? != new {
        return Err("SObjects readback mismatch".into());
    }
    let needs_relight = before.lighting != after.lighting
        && [
            b"SLighting".as_slice(),
            b"SGridPoints",
            b"SLStyles",
            b"SLStyleData",
        ]
        .iter()
        .any(|name| archive.find(name).is_some());
    Ok(ObjectUpdate {
        bytes: result,
        needs_relight,
    })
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
    update_visibility_with_checkpoint(bytes, portals, options, None)
}

pub fn update_visibility_with_checkpoint(
    bytes: &[u8],
    portals: &str,
    options: crate::vis::VisOptions,
    checkpoint: Option<&std::path::Path>,
) -> Result<Vec<u8>, String> {
    let archive = open(bytes)?;
    if options.merge && Format::read(&archive)? != Format::V51 {
        return Err("-merge requires a v51 SLV".into());
    }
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
    let data = crate::vis::compile_with_checkpoint(portals, ids.len(), options, checkpoint)?;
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
