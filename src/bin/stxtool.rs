//! CLI tool to list, unpack, and pack Hired Team: Trial Gold `.stx` (`SPCK` v1) archives,
//! matching the original NMG `Stx2Img` / `Img2Stx` behavior:
//!
//! - RGB24 (`format = 2`)  <-> uncompressed 24-bit `.tga`
//! - RGBA32 (`format = 3`) <-> uncompressed 32-bit `.tga`
//! - Indexed8 (`format = 0`) <-> 8-bit RLE `.pcx` (with 256-color RGB palette)
//! - Unsupported / raw entries <-> `.raw`
//!
//! Zero extra crate dependencies.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use shine_launcher::renderer::formats::resource::{decode_archived_texture, ResourceArchive};

const ARCHIVE_LIMIT: usize = 128 * 1024 * 1024;
const ENTRY_LIMIT: usize = 64 * 1024 * 1024;
const DIR_HEADER_SIZE: usize = 20;
const DIR_RECORD_SIZE: usize = 88;
const TEX_HEADER_SIZE: usize = 108;

fn usage() -> &'static str {
    "Usage:
  stxtool list <archive.stx>
  stxtool unpack <archive.stx> [output_dir] [--png | --raw]
  stxtool pack <input_dir> <output.stx> [--allow-dupes]
  stxtool pack <output.stx> <file1> [file2 ...] [--allow-dupes]

Unpack (default, matching NMG Stx2Img):
  RGB24 / RGBA32 textures  -> <name>.tga
  Indexed 8-bit textures   -> <name>.pcx
  Other / unsupported      -> <name>.raw

Unpack flags:
  --png    Write decodable textures as .png instead of .tga/.pcx
  --raw    Write exact raw entry bytes as .raw

Pack (matching NMG Img2Stx):
  Accepts .tga (24/32-bit, uncompressed or RLE), .pcx (8-bit indexed), .png, and .raw.
  Refuses duplicate entry names (case-insensitive) unless --allow-dupes is passed."
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        return Err(usage().to_string());
    };
    match cmd {
        "-h" | "--help" | "help" => {
            println!("{}", usage());
            Ok(())
        }
        "list" => {
            if args.len() != 2 {
                return Err(format!("expected 2 arguments\n\n{}", usage()));
            }
            cmd_list(Path::new(&args[1]))
        }
        "unpack" => {
            if args.len() < 2 {
                return Err(format!("expected archive path\n\n{}", usage()));
            }
            let archive_path = Path::new(&args[1]);
            let mut out_dir: Option<PathBuf> = None;
            let mut mode = UnpackMode::Native;
            for arg in &args[2..] {
                if arg == "--raw" {
                    if mode == UnpackMode::Png {
                        return Err("cannot combine --raw and --png".to_string());
                    }
                    mode = UnpackMode::Raw;
                } else if arg == "--png" {
                    if mode == UnpackMode::Raw {
                        return Err("cannot combine --raw and --png".to_string());
                    }
                    mode = UnpackMode::Png;
                } else if arg.starts_with('-') {
                    return Err(format!("unknown flag '{arg}'\n\n{}", usage()));
                } else if out_dir.is_none() {
                    out_dir = Some(PathBuf::from(arg));
                } else {
                    return Err(format!("unexpected argument '{arg}'\n\n{}", usage()));
                }
            }
            let out_dir = match out_dir {
                Some(dir) => dir,
                None => {
                    let stem = archive_path
                        .file_stem()
                        .ok_or("cannot derive output directory from archive path")?;
                    PathBuf::from(stem)
                }
            };
            cmd_unpack(archive_path, &out_dir, mode)
        }
        "pack" => {
            let mut allow_dupes = false;
            let mut positional = Vec::new();
            for arg in &args[1..] {
                if arg == "--allow-dupes" {
                    allow_dupes = true;
                } else if arg.starts_with('-') {
                    return Err(format!("unknown flag '{arg}'\n\n{}", usage()));
                } else {
                    positional.push(arg.as_str());
                }
            }
            if positional.len() < 2 {
                return Err(format!("expected at least 2 arguments\n\n{}", usage()));
            }
            // Support both `pack <output.stx> <files...>` (Img2Stx style)
            // and `pack <input_dir> <output.stx>`.
            let first = Path::new(positional[0]);
            let is_img2stx_style = !first.is_dir()
                && first
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("stx"));
            if is_img2stx_style {
                let files: Vec<PathBuf> = positional[1..].iter().map(PathBuf::from).collect();
                cmd_pack_files(first, &files, allow_dupes)
            } else {
                if positional.len() != 2 {
                    return Err(format!("expected <input_dir> <output.stx>\n\n{}", usage()));
                }
                cmd_pack_dir(first, Path::new(positional[1]), allow_dupes)
            }
        }
        other => Err(format!("unknown command '{other}'\n\n{}", usage())),
    }
}

fn u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
}

fn u16_le(bytes: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap())
}

fn read_archive(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if bytes.len() > ARCHIVE_LIMIT {
        return Err(format!(
            "{} exceeds limit ({} > {ARCHIVE_LIMIT} bytes)",
            path.display(),
            bytes.len()
        ));
    }
    Ok(bytes)
}

fn validate_entry_filename(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 63
        || !name.is_ascii()
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err(format!("unsafe or invalid entry name: '{name}'"));
    }
    Ok(())
}

fn format_name(fmt: u32, flags: u32) -> String {
    match (flags >> 22) & 0x7 {
        1 => return "DXT1".to_string(),
        2 => return "DXT3".to_string(),
        4 => return "DXT5".to_string(),
        _ => {}
    }
    match fmt {
        0 => {
            if flags & 1 != 0 {
                "idx8(emb)"
            } else {
                "idx8(pal)"
            }
            .to_string()
        }
        2 => "RGB24".to_string(),
        3 => "RGBA32".to_string(),
        other => format!("fmt({other})"),
    }
}

fn cmd_list(archive_path: &Path) -> Result<(), String> {
    let bytes = read_archive(archive_path)?;
    let archive =
        ResourceArchive::parse(&bytes).map_err(|e| format!("invalid archive: {e:?}"))?;
    let field8 = u32_le(&bytes, 8);
    println!(
        "{}: SPCK v1, field8={field8}, {} entries ({} bytes)",
        archive_path.display(),
        archive.entries().len(),
        bytes.len()
    );
    println!(
        "{:>4}  {:<24} {:>10} {:>6} {:>6}  {}",
        "#", "Name", "Stored", "Comp", "Meta", "Details"
    );
    println!("{}", "-".repeat(80));
    for (idx, entry) in archive.entries().iter().enumerate() {
        let name = String::from_utf8_lossy(entry.name);
        let details = match archive.read(entry.name, ENTRY_LIMIT) {
            Ok(Some(payload)) => {
                if name.eq_ignore_ascii_case("palette") {
                    format!("shared palette ({} bytes)", payload.len())
                } else if payload.len() >= TEX_HEADER_SIZE {
                    let w = u32_le(&payload, 0x20);
                    let h = u32_le(&payload, 0x24);
                    let start = u32_le(&payload, 0x28);
                    let fmt = u32_le(&payload, 0x4c);
                    let flags = u32_le(&payload, 0x54);
                    format!(
                        "{w}x{h} {} start={start:#x} flags={flags:#x}",
                        format_name(fmt, flags)
                    )
                } else {
                    format!("raw ({} bytes)", payload.len())
                }
            }
            Ok(None) => "missing".to_string(),
            Err(e) => format!("read error: {e:?}"),
        };
        println!(
            "{idx:>4}  {name:<24} {:>10} {:>6} {:>#6x}  {details}",
            entry.stored_size, entry.compression, entry.metadata
        );
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UnpackMode {
    Native,
    Png,
    Raw,
}

fn cmd_unpack(archive_path: &Path, out_dir: &Path, mode: UnpackMode) -> Result<(), String> {
    let bytes = read_archive(archive_path)?;
    let archive =
        ResourceArchive::parse(&bytes).map_err(|e| format!("invalid archive: {e:?}"))?;
    let shared_palette = archive
        .read(b"Palette", ENTRY_LIMIT)
        .map_err(|e| format!("failed to read Palette: {e:?}"))?;

    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;

    let mut tga_count = 0usize;
    let mut pcx_count = 0usize;
    let mut png_count = 0usize;
    let mut raw_count = 0usize;
    let mut seen_names = std::collections::HashSet::new();

    for entry in archive.entries() {
        let name = std::str::from_utf8(entry.name)
            .map_err(|_| format!("non-UTF8 entry name: {:?}", entry.name))?;
        validate_entry_filename(name)?;
        if !seen_names.insert(name.to_ascii_lowercase()) {
            eprintln!("warning: duplicate entry '{name}' overwrites previous output file (matching Stx2Img)");
        }

        let payload = if mode == UnpackMode::Raw {
            let start = entry.file_offset as usize;
            bytes[start..start + entry.stored_size as usize].to_vec()
        } else {
            archive
                .read(entry.name, ENTRY_LIMIT)
                .map_err(|e| format!("failed to read '{name}': {e:?}"))?
                .ok_or_else(|| format!("entry '{name}' missing"))?
        };

        if mode != UnpackMode::Raw && !name.eq_ignore_ascii_case("palette") {
            match decode_archived_texture(&payload, shared_palette.as_deref()) {
                Ok(tex) => {
                    if mode == UnpackMode::Png {
                        let with_alpha = tex.pixels.iter().any(|p| p[3] != 255);
                        let out_path = out_dir.join(format!("{name}.png"));
                        let png = encode_png(tex.width, tex.height, &tex.pixels, with_alpha)?;
                        fs::write(&out_path, png)
                            .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;
                        png_count += 1;
                        continue;
                    }
                    if let Some(indexed) = tex.indexed {
                        let out_path = out_dir.join(format!("{name}.pcx"));
                        let pcx = encode_pcx(
                            tex.width,
                            tex.height,
                            &indexed.indices,
                            &indexed.palette,
                        )?;
                        fs::write(&out_path, pcx)
                            .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;
                        pcx_count += 1;
                        continue;
                    }
                    let with_alpha = tex.payload_format == 3
                        || tex.compressed.is_some() && tex.pixels.iter().any(|p| p[3] != 255);
                    let out_path = out_dir.join(format!("{name}.tga"));
                    let tga = encode_tga(tex.width, tex.height, &tex.pixels, with_alpha)?;
                    fs::write(&out_path, tga)
                        .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;
                    tga_count += 1;
                    continue;
                }
                Err(err) => {
                    eprintln!("warning: '{name}' not converted ({err:?}), saving as .raw");
                }
            }
        }

        let out_path = out_dir.join(format!("{name}.raw"));
        fs::write(&out_path, &payload)
            .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;
        raw_count += 1;
    }

    println!(
        "Unpacked {} entries ({tga_count} tga, {pcx_count} pcx, {png_count} png, {raw_count} raw) into {}",
        archive.entries().len(),
        out_dir.display()
    );
    Ok(())
}

struct PackItem {
    name: String,
    metadata: u32,
    compression: u32,
    payload: Vec<u8>,
}

fn build_rgb_texture_payload(
    name: &str,
    ext: &[u8; 3],
    width: u32,
    height: u32,
    pixels: &[[u8; 4]],
    with_alpha: bool,
) -> Result<Vec<u8>, String> {
    let fmt: u32 = if with_alpha { 3 } else { 2 };
    let bpp = if with_alpha { 4usize } else { 3usize };
    let pixel_bytes = pixels
        .len()
        .checked_mul(bpp)
        .ok_or("texture size overflow")?;
    let mut out = Vec::with_capacity(TEX_HEADER_SIZE + pixel_bytes);
    let mut hdr = [0u8; TEX_HEADER_SIZE];

    write_tex_header_common(&mut hdr, name, ext, width, height, fmt, 0, pixels);

    out.extend_from_slice(&hdr);
    if with_alpha {
        for p in pixels {
            out.extend_from_slice(p);
        }
    } else {
        for p in pixels {
            out.extend_from_slice(&[p[0], p[1], p[2]]);
        }
    }
    Ok(out)
}

fn build_indexed_texture_payload(
    name: &str,
    width: u32,
    height: u32,
    indices: &[u8],
    palette: &[[u8; 4]; 256],
) -> Result<Vec<u8>, String> {
    let mut pixels = Vec::with_capacity(indices.len());
    for &idx in indices {
        pixels.push(palette[idx as usize]);
    }
    let mut out = Vec::with_capacity(TEX_HEADER_SIZE + 1024 + indices.len());
    let mut hdr = [0u8; TEX_HEADER_SIZE];

    // flags = 1 indicates embedded 1024-byte palette directly at offset 0x6c.
    write_tex_header_common(&mut hdr, name, b"pcx", width, height, 0, 1, &pixels);

    out.extend_from_slice(&hdr);
    for entry in palette {
        out.extend_from_slice(entry);
    }
    out.extend_from_slice(indices);
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn write_tex_header_common(
    hdr: &mut [u8; TEX_HEADER_SIZE],
    name: &str,
    ext: &[u8; 3],
    width: u32,
    height: u32,
    fmt: u32,
    flags: u32,
    pixels: &[[u8; 4]],
) {
    let nb = name.as_bytes();
    let copy_len = nb.len().min(27);
    hdr[..copy_len].copy_from_slice(&nb[..copy_len]);
    let ext_start = copy_len + 1;
    if ext_start + 3 <= 32 {
        hdr[ext_start..ext_start + 3].copy_from_slice(ext);
    }

    hdr[0x20..0x24].copy_from_slice(&width.to_le_bytes());
    hdr[0x24..0x28].copy_from_slice(&height.to_le_bytes());
    hdr[0x28..0x2c].copy_from_slice(&(TEX_HEADER_SIZE as u32).to_le_bytes());
    hdr[0x4c..0x50].copy_from_slice(&fmt.to_le_bytes());
    hdr[0x54..0x58].copy_from_slice(&flags.to_le_bytes());

    if !pixels.is_empty() {
        let (mut sr, mut sg, mut sb) = (0u64, 0u64, 0u64);
        for p in pixels {
            sr += p[0] as u64;
            sg += p[1] as u64;
            sb += p[2] as u64;
        }
        let n = pixels.len() as u64;
        hdr[0x60..0x64].copy_from_slice(&((sr / n) as u32).to_le_bytes());
        hdr[0x64..0x68].copy_from_slice(&((sg / n) as u32).to_le_bytes());
        hdr[0x68..0x6c].copy_from_slice(&((sb / n) as u32).to_le_bytes());
    }
}

fn cmd_pack_dir(in_dir: &Path, out_path: &Path, allow_dupes: bool) -> Result<(), String> {
    let mut paths: Vec<PathBuf> = fs::read_dir(in_dir)
        .map_err(|e| format!("failed to read {}: {e}", in_dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    cmd_pack_files(out_path, &paths, allow_dupes)
}

fn cmd_pack_files(out_path: &Path, paths: &[PathBuf], allow_dupes: bool) -> Result<(), String> {
    let mut items = Vec::new();
    let mut seen_names: std::collections::HashMap<String, PathBuf> =
        std::collections::HashMap::new();
    for path in paths {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase);
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("non-UTF8 filename: {}", path.display()))?;

        if matches!(ext.as_deref(), Some("tga" | "pcx" | "png" | "raw")) {
            let key = stem.to_ascii_lowercase();
            if let Some(prev) = seen_names.get(&key) {
                if !allow_dupes {
                    return Err(format!(
                        "duplicate entry name '{stem}' from '{}' and '{}' (pass --allow-dupes to pack both)",
                        prev.display(),
                        path.display()
                    ));
                }
                eprintln!(
                    "warning: packing duplicate entry '{stem}' from '{}' and '{}'",
                    prev.display(),
                    path.display()
                );
            } else {
                seen_names.insert(key, path.clone());
            }
        }

        match ext.as_deref() {
            Some("tga") => {
                validate_entry_filename(stem)?;
                let data = fs::read(path)
                    .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
                let (w, h, pixels, with_alpha) =
                    decode_tga(&data).map_err(|e| format!("{}: {e}", path.display()))?;
                let payload =
                    build_rgb_texture_payload(stem, b"tga", w, h, &pixels, with_alpha)?;
                items.push(PackItem {
                    name: stem.to_string(),
                    metadata: 2,
                    compression: 0,
                    payload,
                });
            }
            Some("pcx") => {
                validate_entry_filename(stem)?;
                let data = fs::read(path)
                    .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
                let (w, h, indices, palette) =
                    decode_pcx(&data).map_err(|e| format!("{}: {e}", path.display()))?;
                let payload = build_indexed_texture_payload(stem, w, h, &indices, &palette)?;
                items.push(PackItem {
                    name: stem.to_string(),
                    metadata: 2,
                    compression: 0,
                    payload,
                });
            }
            Some("png") => {
                validate_entry_filename(stem)?;
                let data = fs::read(path)
                    .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
                let (w, h, pixels) =
                    decode_png(&data).map_err(|e| format!("{}: {e}", path.display()))?;
                let with_alpha = pixels.iter().any(|p| p[3] != 255);
                let payload =
                    build_rgb_texture_payload(stem, b"tga", w, h, &pixels, with_alpha)?;
                items.push(PackItem {
                    name: stem.to_string(),
                    metadata: 2,
                    compression: 0,
                    payload,
                });
            }
            Some("raw") => {
                validate_entry_filename(stem)?;
                let payload = fs::read(path)
                    .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
                let metadata = if stem.eq_ignore_ascii_case("palette") {
                    5
                } else {
                    2
                };
                items.push(PackItem {
                    name: stem.to_string(),
                    metadata,
                    compression: 0,
                    payload,
                });
            }
            _ => continue,
        }
    }

    if items.is_empty() {
        return Err("no packable .tga, .pcx, .png, or .raw files found".to_string());
    }

    let count = items.len();
    let dir_end = DIR_HEADER_SIZE + count * DIR_RECORD_SIZE;
    let total_payload: usize = items.iter().map(|i| i.payload.len()).sum();
    let mut out = Vec::with_capacity(dir_end + total_payload);

    // 20-byte SPCK v1 header
    out.extend_from_slice(b"SPCK");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(count as u32).to_le_bytes());
    out.extend_from_slice(&(DIR_HEADER_SIZE as u32).to_le_bytes());

    let mut cursor = dir_end;
    for (idx, item) in items.iter().enumerate() {
        let mut rec = [0u8; DIR_RECORD_SIZE];
        let nb = item.name.as_bytes();
        rec[..nb.len()].copy_from_slice(nb);
        let size = u32::try_from(item.payload.len()).map_err(|_| "entry exceeds 4 GiB")?;
        let offset = u32::try_from(cursor).map_err(|_| "archive exceeds 4 GiB")?;
        let next_off: i32 = if idx + 1 < count {
            (DIR_HEADER_SIZE + (idx + 1) * DIR_RECORD_SIZE) as i32
        } else {
            -1
        };
        let prev_off: i32 = if idx == 0 {
            -1
        } else {
            (DIR_HEADER_SIZE + (idx - 1) * DIR_RECORD_SIZE) as i32
        };
        rec[64..68].copy_from_slice(&size.to_le_bytes());
        rec[68..72].copy_from_slice(&offset.to_le_bytes());
        rec[72..76].copy_from_slice(&next_off.to_le_bytes());
        rec[76..80].copy_from_slice(&prev_off.to_le_bytes());
        rec[80..84].copy_from_slice(&item.metadata.to_le_bytes());
        rec[84..88].copy_from_slice(&item.compression.to_le_bytes());
        out.extend_from_slice(&rec);
        cursor += item.payload.len();
    }

    for item in &items {
        out.extend_from_slice(&item.payload);
    }

    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    fs::write(out_path, &out)
        .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;

    println!(
        "Packed {count} entries ({} bytes) into {}",
        out.len(),
        out_path.display()
    );
    Ok(())
}

// ============================================================================
// TGA encoder & decoder (24-bit RGB / 32-bit RGBA, uncompressed & RLE)
// ============================================================================

fn encode_tga(
    width: u32,
    height: u32,
    pixels: &[[u8; 4]],
    with_alpha: bool,
) -> Result<Vec<u8>, String> {
    let w = u16::try_from(width).map_err(|_| "TGA width exceeds 65535")?;
    let h = u16::try_from(height).map_err(|_| "TGA height exceeds 65535")?;
    if pixels.len() != width as usize * height as usize {
        return Err("pixel count does not match dimensions".to_string());
    }
    let bpp: u8 = if with_alpha { 32 } else { 24 };
    let desc: u8 = if with_alpha { 0x28 } else { 0x20 }; // top-left origin + 8 alpha bits if RGBA
    let mut out = Vec::with_capacity(18 + pixels.len() * (bpp as usize / 8));
    let mut hdr = [0u8; 18];
    hdr[2] = 2; // uncompressed true-color
    hdr[12..14].copy_from_slice(&w.to_le_bytes());
    hdr[14..16].copy_from_slice(&h.to_le_bytes());
    hdr[16] = bpp;
    hdr[17] = desc;
    out.extend_from_slice(&hdr);

    if with_alpha {
        for p in pixels {
            out.extend_from_slice(&[p[2], p[1], p[0], p[3]]); // BGRA
        }
    } else {
        for p in pixels {
            out.extend_from_slice(&[p[2], p[1], p[0]]); // BGR
        }
    }
    Ok(out)
}

fn decode_tga(data: &[u8]) -> Result<(u32, u32, Vec<[u8; 4]>, bool), String> {
    if data.len() < 18 {
        return Err("TGA file too short".to_string());
    }
    let id_len = data[0] as usize;
    let color_map_type = data[1];
    let image_type = data[2];
    let cm_len = u16_le(data, 5) as usize;
    let cm_entry_bits = data[7] as usize;
    let width = u16_le(data, 12) as u32;
    let height = u16_le(data, 14) as u32;
    let bpp = data[16];
    let desc = data[17];

    if width == 0 || height == 0 {
        return Err("invalid TGA dimensions".to_string());
    }
    if image_type != 2 && image_type != 10 {
        return Err(format!(
            "unsupported TGA image type {image_type} (expected 2=uncompressed or 10=RLE true-color)"
        ));
    }
    if bpp != 24 && bpp != 32 {
        return Err(format!("unsupported TGA depth {bpp} (expected 24 or 32)"));
    }

    let cm_bytes = if color_map_type == 1 {
        cm_len * ((cm_entry_bits + 7) / 8)
    } else {
        0
    };
    let mut pos = 18 + id_len + cm_bytes;
    let bypp = (bpp / 8) as usize;
    let total = width as usize * height as usize;
    let mut pixels = Vec::with_capacity(total);

    if image_type == 2 {
        let needed = total * bypp;
        let end = pos.checked_add(needed).ok_or("TGA data overflow")?;
        let slice = data.get(pos..end).ok_or("truncated TGA pixel data")?;
        for px in slice.chunks_exact(bypp) {
            let a = if bypp == 4 { px[3] } else { 255 };
            pixels.push([px[2], px[1], px[0], a]);
        }
    } else {
        while pixels.len() < total {
            let packet = *data.get(pos).ok_or("truncated TGA RLE packet")?;
            pos += 1;
            let count = (packet & 0x7f) as usize + 1;
            if packet & 0x80 != 0 {
                let px = data
                    .get(pos..pos + bypp)
                    .ok_or("truncated TGA RLE pixel")?;
                pos += bypp;
                let a = if bypp == 4 { px[3] } else { 255 };
                let rgba = [px[2], px[1], px[0], a];
                for _ in 0..count {
                    if pixels.len() >= total {
                        return Err("TGA RLE overflow".to_string());
                    }
                    pixels.push(rgba);
                }
            } else {
                let bytes_len = count * bypp;
                let slice = data
                    .get(pos..pos + bytes_len)
                    .ok_or("truncated TGA raw packet")?;
                pos += bytes_len;
                for px in slice.chunks_exact(bypp) {
                    if pixels.len() >= total {
                        return Err("TGA RLE overflow".to_string());
                    }
                    let a = if bypp == 4 { px[3] } else { 255 };
                    pixels.push([px[2], px[1], px[0], a]);
                }
            }
        }
    }

    // Bit 5 of descriptor = 0 means bottom-left origin; flip vertically to top-left.
    let w = width as usize;
    let h = height as usize;
    if desc & 0x20 == 0 {
        for y in 0..h / 2 {
            let y2 = h - 1 - y;
            for x in 0..w {
                pixels.swap(y * w + x, y2 * w + x);
            }
        }
    }

    Ok((width, height, pixels, bpp == 32))
}

// ============================================================================
// PCX encoder & decoder (standard ZSoft v5, 8-bit indexed, RLE, 768B palette)
// ============================================================================

fn encode_pcx(
    width: u32,
    height: u32,
    indices: &[u8],
    palette: &[[u8; 4]; 256],
) -> Result<Vec<u8>, String> {
    let w = u16::try_from(width).map_err(|_| "PCX width exceeds 65535")?;
    let h = u16::try_from(height).map_err(|_| "PCX height exceeds 65535")?;
    if width == 0 || height == 0 || indices.len() != width as usize * height as usize {
        return Err("invalid PCX dimensions or index count".to_string());
    }
    let bytes_per_line = if w % 2 == 0 { w } else { w + 1 };

    let mut hdr = [0u8; 128];
    hdr[0] = 0x0a; // ZSoft manufacturer
    hdr[1] = 5; // version 5 (256-color palette)
    hdr[2] = 1; // RLE encoding
    hdr[3] = 8; // bits per pixel
    hdr[8..10].copy_from_slice(&(w - 1).to_le_bytes()); // x_max
    hdr[10..12].copy_from_slice(&(h - 1).to_le_bytes()); // y_max
    hdr[12..14].copy_from_slice(&72u16.to_le_bytes()); // h_dpi
    hdr[14..16].copy_from_slice(&72u16.to_le_bytes()); // v_dpi
    hdr[65] = 1; // number of color planes
    hdr[66..68].copy_from_slice(&bytes_per_line.to_le_bytes());
    hdr[68..70].copy_from_slice(&1u16.to_le_bytes()); // color/bw palette

    let mut out = Vec::with_capacity(128 + indices.len() + 1 + 768);
    out.extend_from_slice(&hdr);

    let wu = width as usize;
    let bpl = bytes_per_line as usize;
    for y in 0..height as usize {
        let row = &indices[y * wu..(y + 1) * wu];
        let mut x = 0usize;
        while x < bpl {
            let val = if x < wu { row[x] } else { 0 };
            let mut run = 1usize;
            while x + run < bpl && run < 63 {
                let next = if x + run < wu { row[x + run] } else { 0 };
                if next != val {
                    break;
                }
                run += 1;
            }
            if run > 1 || val >= 0xc0 {
                out.push(0xc0 | run as u8);
                out.push(val);
            } else {
                out.push(val);
            }
            x += run;
        }
    }

    // 256-color RGB palette trailer
    out.push(0x0c);
    for entry in palette {
        out.extend_from_slice(&[entry[0], entry[1], entry[2]]);
    }
    Ok(out)
}

fn decode_pcx(data: &[u8]) -> Result<(u32, u32, Vec<u8>, [[u8; 4]; 256]), String> {
    if data.len() < 128 + 769 {
        return Err("PCX file too short".to_string());
    }
    if data[0] != 0x0a || data[1] != 5 {
        return Err("unsupported PCX version (expected ZSoft v5)".to_string());
    }
    let encoding = data[2];
    let bpp = data[3];
    let planes = data[65];
    if bpp != 8 || planes != 1 {
        return Err(format!(
            "unsupported PCX format (bpp={bpp}, planes={planes}; expected 8-bit 1-plane indexed)"
        ));
    }
    let x_min = u16_le(data, 4) as u32;
    let y_min = u16_le(data, 6) as u32;
    let x_max = u16_le(data, 8) as u32;
    let y_max = u16_le(data, 10) as u32;
    if x_max < x_min || y_max < y_min {
        return Err("invalid PCX bounds".to_string());
    }
    let width = x_max - x_min + 1;
    let height = y_max - y_min + 1;
    let bytes_per_line = u16_le(data, 66) as usize;
    if bytes_per_line < width as usize {
        return Err("invalid PCX bytes_per_line".to_string());
    }

    let pal_start = data.len() - 769;
    if data[pal_start] != 0x0c {
        return Err("missing PCX 256-color palette marker (0x0c)".to_string());
    }
    let mut palette = [[0u8; 4]; 256];
    for (i, dst) in palette.iter_mut().enumerate() {
        let p = &data[pal_start + 1 + i * 3..pal_start + 1 + i * 3 + 3];
        *dst = [p[0], p[1], p[2], 255];
    }

    let wu = width as usize;
    let hu = height as usize;
    let mut indices = Vec::with_capacity(wu * hu);
    let mut row = vec![0u8; bytes_per_line];
    let mut pos = 128usize;

    for _ in 0..hu {
        let mut x = 0usize;
        while x < bytes_per_line {
            if pos >= pal_start {
                return Err("truncated PCX image data".to_string());
            }
            let b = data[pos];
            pos += 1;
            if encoding == 1 && b >= 0xc0 {
                let count = (b & 0x3f) as usize;
                if pos >= pal_start {
                    return Err("truncated PCX RLE run".to_string());
                }
                let val = data[pos];
                pos += 1;
                for _ in 0..count {
                    if x < bytes_per_line {
                        row[x] = val;
                        x += 1;
                    }
                }
            } else {
                row[x] = b;
                x += 1;
            }
        }
        indices.extend_from_slice(&row[..wu]);
    }

    Ok((width, height, indices, palette))
}

// Minimal zero-dependency PNG encoder (stored zlib) and decoder (full inflate)
// ============================================================================

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn push_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn encode_png(width: u32, height: u32, pixels: &[[u8; 4]], with_alpha: bool) -> Result<Vec<u8>, String> {
    let bpp = if with_alpha { 4usize } else { 3usize };
    let w = width as usize;
    let h = height as usize;
    if pixels.len() != w * h {
        return Err("pixel count does not match dimensions".to_string());
    }
    let row_len = 1 + w * bpp;
    let mut raw = Vec::with_capacity(row_len * h);
    for y in 0..h {
        raw.push(0); // filter type 0 (None)
        let row = &pixels[y * w..(y + 1) * w];
        if with_alpha {
            for p in row {
                raw.extend_from_slice(p);
            }
        } else {
            for p in row {
                raw.extend_from_slice(&[p[0], p[1], p[2]]);
            }
        }
    }

    // Wrap raw scanlines in valid zlib stream with stored (uncompressed) DEFLATE blocks.
    let mut zlib = Vec::with_capacity(2 + raw.len() + (raw.len() / 65535 + 1) * 5 + 4);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let mut pos = 0;
    while pos < raw.len() {
        let end = (pos + 65535).min(raw.len());
        let len = (end - pos) as u16;
        let is_final = if end == raw.len() { 1u8 } else { 0u8 };
        zlib.push(is_final);
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..end]);
        pos = end;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(8 + 25 + 12 + zlib.len() + 12);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = if with_alpha { 6 } else { 2 }; // RGBA or RGB
    push_png_chunk(&mut out, b"IHDR", &ihdr);
    push_png_chunk(&mut out, b"IDAT", &zlib);
    push_png_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<[u8; 4]>), String> {
    if bytes.len() < 8 || bytes[..8] != [137, 80, 78, 71, 13, 10, 26, 10] {
        return Err("not a PNG file".to_string());
    }
    let mut pos = 8;
    let mut ihdr = None;
    let mut idat = Vec::new();
    while pos + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start
            .checked_add(len)
            .ok_or("PNG chunk length overflow")?;
        if data_end + 4 > bytes.len() {
            return Err("truncated PNG chunk".to_string());
        }
        let data = &bytes[data_start..data_end];
        match kind {
            b"IHDR" => {
                if data.len() != 13 {
                    return Err("invalid IHDR length".to_string());
                }
                ihdr = Some(data);
            }
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
        pos = data_end + 4;
    }

    let ihdr = ihdr.ok_or("missing IHDR chunk")?;
    let width = u32::from_be_bytes(ihdr[0..4].try_into().unwrap());
    let height = u32::from_be_bytes(ihdr[4..8].try_into().unwrap());
    let bit_depth = ihdr[8];
    let color_type = ihdr[9];
    let compression = ihdr[10];
    let filter = ihdr[11];
    let interlace = ihdr[12];

    if width == 0 || height == 0 {
        return Err("invalid PNG dimensions".to_string());
    }
    if bit_depth != 8 || compression != 0 || filter != 0 || interlace != 0 {
        return Err(format!(
            "unsupported PNG format (depth={bit_depth}, comp={compression}, filter={filter}, interlace={interlace}); expected 8-bit non-interlaced"
        ));
    }
    let bpp = match color_type {
        0 => 1usize, // Gray
        2 => 3usize, // RGB
        4 => 2usize, // Gray+Alpha
        6 => 4usize, // RGBA
        other => {
            return Err(format!(
                "unsupported PNG color type {other} (expected 0=Gray, 2=RGB, 4=GrayA, 6=RGBA)"
            ));
        }
    };

    let raw = zlib_decompress(&idat)?;
    let w = width as usize;
    let h = height as usize;
    let stride = w * bpp;
    let expected = h * (1 + stride);
    if raw.len() != expected {
        return Err(format!(
            "decoded PNG size mismatch: got {}, expected {expected}",
            raw.len()
        ));
    }

    let mut recon = vec![0u8; h * stride];
    for y in 0..h {
        let ftype = raw[y * (1 + stride)];
        let src = &raw[y * (1 + stride) + 1..(y + 1) * (1 + stride)];
        let dst_off = y * stride;
        for i in 0..stride {
            let a = if i >= bpp { recon[dst_off + i - bpp] } else { 0 };
            let b = if y > 0 { recon[dst_off - stride + i] } else { 0 };
            let c = if y > 0 && i >= bpp {
                recon[dst_off - stride + i - bpp]
            } else {
                0
            };
            let v = match ftype {
                0 => src[i],
                1 => src[i].wrapping_add(a),
                2 => src[i].wrapping_add(b),
                3 => src[i].wrapping_add(((a as u16 + b as u16) >> 1) as u8),
                4 => src[i].wrapping_add(paeth(a, b, c)),
                other => return Err(format!("unsupported PNG filter {other}")),
            };
            recon[dst_off + i] = v;
        }
    }

    let mut pixels = Vec::with_capacity(w * h);
    for px in recon.chunks_exact(bpp) {
        let rgba = match color_type {
            0 => [px[0], px[0], px[0], 255],
            2 => [px[0], px[1], px[2], 255],
            4 => [px[0], px[0], px[0], px[1]],
            6 => [px[0], px[1], px[2], px[3]],
            _ => unreachable!(),
        };
        pixels.push(rgba);
    }
    Ok((width, height, pixels))
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (a as i32, b as i32, c as i32);
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, buf: 0, bits: 0 }
    }
    fn fill(&mut self) {
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf |= (self.data[self.pos] as u64) << self.bits;
            self.pos += 1;
            self.bits += 8;
        }
    }
    fn read_bits(&mut self, n: u32) -> Result<u32, String> {
        self.fill();
        if self.bits < n {
            return Err("unexpected EOF in zlib stream".to_string());
        }
        let v = (self.buf & ((1u64 << n) - 1)) as u32;
        self.buf >>= n;
        self.bits -= n;
        Ok(v)
    }
    fn align_byte(&mut self) {
        let drop = self.bits & 7;
        self.buf >>= drop;
        self.bits -= drop;
    }
    fn read_bytes(&mut self, n: usize) -> Result<Vec<u8>, String> {
        self.align_byte();
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.read_bits(8)? as u8);
        }
        Ok(out)
    }
}

struct Huffman {
    counts: [u32; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn from_lengths(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0u32; 16];
        for &len in lengths {
            if len as usize > 15 {
                return Err("Huffman code length > 15".to_string());
            }
            if len > 0 {
                counts[len as usize] += 1;
            }
        }
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for bits in 1..=15 {
            offsets[bits] = total;
            total += counts[bits] as usize;
        }
        let mut symbols = vec![0u16; total];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize];
                symbols[idx] = sym as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, String> {
        let mut code = 0u32;
        let mut first = 0u32;
        let mut index = 0usize;
        for len in 1..=15 {
            code |= br.read_bits(1)?;
            let count = self.counts[len];
            if code < first + count {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid Huffman code in zlib stream".to_string())
    }
}

fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 6 {
        return Err("zlib stream too short".to_string());
    }
    let cmf = data[0];
    let flg = data[1];
    if (cmf & 0x0f) != 8 || (((cmf as u16) << 8 | flg as u16) % 31) != 0 {
        return Err("invalid zlib header".to_string());
    }
    if flg & 0x20 != 0 {
        return Err("zlib preset dictionary not supported".to_string());
    }
    let mut br = BitReader::new(&data[2..data.len() - 4]);
    let mut out = Vec::new();

    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u32; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u32; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                let hdr = br.read_bytes(4)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]);
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
                if len != !nlen {
                    return Err("invalid stored DEFLATE block length".to_string());
                }
                out.extend_from_slice(&br.read_bytes(len as usize)?);
            }
            1 | 2 => {
                let (lit_tree, dist_tree) = if btype == 1 {
                    let mut ll = [0u8; 288];
                    ll[..144].fill(8);
                    ll[144..256].fill(9);
                    ll[256..280].fill(7);
                    ll[280..].fill(8);
                    let dl = [5u8; 32];
                    (Huffman::from_lengths(&ll)?, Huffman::from_lengths(&dl)?)
                } else {
                    let hlit = br.read_bits(5)? as usize + 257;
                    let hdist = br.read_bits(5)? as usize + 1;
                    let hclen = br.read_bits(4)? as usize + 4;
                    let mut cl = [0u8; 19];
                    for i in 0..hclen {
                        cl[CL_ORDER[i]] = br.read_bits(3)? as u8;
                    }
                    let cl_tree = Huffman::from_lengths(&cl)?;
                    let mut lens = Vec::with_capacity(hlit + hdist);
                    while lens.len() < hlit + hdist {
                        let sym = cl_tree.decode(&mut br)?;
                        match sym {
                            0..=15 => lens.push(sym as u8),
                            16 => {
                                let prev = *lens.last().ok_or("bad repeat in DEFLATE header")?;
                                let rep = br.read_bits(2)? as usize + 3;
                                lens.extend(std::iter::repeat_n(prev, rep));
                            }
                            17 => {
                                let rep = br.read_bits(3)? as usize + 3;
                                lens.extend(std::iter::repeat_n(0u8, rep));
                            }
                            18 => {
                                let rep = br.read_bits(7)? as usize + 11;
                                lens.extend(std::iter::repeat_n(0u8, rep));
                            }
                            _ => return Err("invalid code-length symbol".to_string()),
                        }
                    }
                    if lens.len() != hlit + hdist {
                        return Err("DEFLATE code-length overflow".to_string());
                    }
                    (
                        Huffman::from_lengths(&lens[..hlit])?,
                        Huffman::from_lengths(&lens[hlit..])?,
                    )
                };

                loop {
                    let sym = lit_tree.decode(&mut br)? as usize;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else if sym <= 285 {
                        let li = sym - 257;
                        let len = LEN_BASE[li] as usize + br.read_bits(LEN_EXTRA[li])? as usize;
                        let dsym = dist_tree.decode(&mut br)? as usize;
                        if dsym >= 30 {
                            return Err("invalid DEFLATE distance symbol".to_string());
                        }
                        let dist =
                            DIST_BASE[dsym] as usize + br.read_bits(DIST_EXTRA[dsym])? as usize;
                        if dist == 0 || dist > out.len() {
                            return Err("invalid DEFLATE back-reference distance".to_string());
                        }
                        for _ in 0..len {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    } else {
                        return Err("invalid DEFLATE literal/length symbol".to_string());
                    }
                }
            }
            _ => return Err("reserved DEFLATE block type 3".to_string()),
        }
        if out.len() > ENTRY_LIMIT {
            return Err("decompressed PNG exceeds memory limit".to_string());
        }
        if bfinal != 0 {
            break;
        }
    }

    Ok(out)
}
