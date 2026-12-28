//! Texture naming, decoding (DXT/PNG/indexed), and SPCK archive loading.

use super::spck::{ResourceArchive, ResourceError, word};

/// Resolve the simple `archive/entry` form used by the shipped startup
/// textures. RendOGL 0x2007d230 normalizes slashes, derives an archive name
/// and adds `.stx` before calling the engine path method. Complex paths and
/// extensions are deliberately rejected until their behavior is verified.
/// The returned archive is a name, not a filesystem path.
pub fn split_startup_texture_name(name: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let separator = name.iter().position(|&b| b == b'/' || b == b'\\')?;
    let (archive, rest) = name.split_at(separator);
    let entry = &rest[1..];
    if archive.is_empty() || entry.is_empty()
        || archive.iter().chain(entry).any(|&b| b == 0 || b == b'/' || b == b'\\' || b == b'.')
        || archive.len() > 59 || entry.len() > 63 {
        return None;
    }
    let mut filename = archive.to_vec();
    filename.extend_from_slice(b".stx");
    Some((filename, entry))
}

/// Normalize the supported two-component archive name. The original removes
/// an image extension before registry lookup. Reject complex paths and unusual
/// suffixes instead of reproducing its unchecked path parser.
pub fn normalize_archive_texture_name(name: &[u8]) -> Option<Vec<u8>> {
    let separator = name.iter().position(|&b| b == b'/' || b == b'\\')?;
    let entry = name.get(separator + 1..)?;
    let end = if let Some(dot) = entry.iter().position(|&b| b == b'.') {
        let extension = &entry[dot + 1..];
        if extension.is_empty() || extension.len() > 8 || !extension.iter().all(u8::is_ascii_alphanumeric) {
            return None;
        }
        separator + 1 + dot
    } else { name.len() };
    let stem = &name[..end];
    if !stem.iter().all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'/' | b'\\')) {
        return None;
    }
    split_startup_texture_name(stem)?;
    let mut result = stem.to_vec();
    result[separator] = b'/';
    Some(result)
}


/// Default on; only the explicit value "0" disables static lightmaps.
pub fn lightmap_preview_enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value != Some(std::ffi::OsStr::new("0"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DxtFormat {
    Dxt1,
    Dxt3,
    Dxt5,
}

impl DxtFormat {
    /// Map `OGLTextureInfo::flags` (`0x400000`/`0x800000`/`0x1000000`) from `CreateOrUpdateTextureFromPixels` (`0x2007d6a0`).
    pub fn from_stx_flags(flags: u32) -> Option<Self> {
        if (flags & 0x400000) != 0 {
            Some(Self::Dxt1)
        } else if (flags & 0x800000) != 0 {
            Some(Self::Dxt3)
        } else if (flags & 0x1000000) != 0 {
            Some(Self::Dxt5)
        } else {
            None
        }
    }

    pub fn gl_internal_format(self) -> u32 {
        match self {
            Self::Dxt1 => 0x83f1, // GL_COMPRESSED_RGBA_S3TC_DXT1_EXT
            Self::Dxt3 => 0x83f2, // GL_COMPRESSED_RGBA_S3TC_DXT3_EXT
            Self::Dxt5 => 0x83f3, // GL_COMPRESSED_RGBA_S3TC_DXT5_EXT
        }
    }

    pub fn block_bytes(self) -> usize {
        match self {
            Self::Dxt1 => 8,
            Self::Dxt3 | Self::Dxt5 => 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedTextureData {
    pub format: DxtFormat,
    pub mip_data: Vec<u8>,
    pub no_mipmaps: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ArchivedTexture {
    pub width: u32,
    pub height: u32,
    pub payload_format: u32,
    /// Source expansion only: formats 2 and 3 are later quantized by the DLL, so
    /// these bytes are not asserted to equal its final uploaded pixels.
    pub pixels: Vec<[u8; 4]>,
    /// Original palette and indices for format 0, before the renderer's
    /// conditional palette channel swap and other upload processing.
    pub indexed: Option<IndexedTextureSource>,
    /// Pre-compressed DXT1/DXT3/DXT5 mipmap chain when `flags & 0x1c00000 != 0`.
    pub compressed: Option<CompressedTextureData>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct IndexedTextureSource {
    pub palette: [[u8; 4]; 256],
    pub indices: Vec<u8>,
    /// The DLL scans all 256 palette alpha bytes, including unused entries.
    pub has_nonopaque_palette_entry: bool,
}

/// Decoded sources only; these are not renderer registry entries or the
/// quantized images uploaded by the original DLL.
#[derive(Debug, PartialEq, Eq)]
pub struct StartupTextureSources {
    pub notex: ArchivedTexture,
    pub white: ArchivedTexture,
    pub dot_r: ArchivedTexture,
}

/// Read the known startup archives from an explicitly provided texture
/// directory. This does not invoke the engine's path-joining method or model
/// fallback/image-file lookup. All archive reads and decoded images are
/// bounded, and no partially loaded set is returned on error.
pub fn load_startup_texture_sources(directory: &std::path::Path)
    -> Result<StartupTextureSources, String>
{
    const ARCHIVE_LIMIT: u64 = 32 * 1024 * 1024;
    const TEXTURE_LIMIT: usize = 4 * 1024 * 1024;
    let notex = load_named_texture_source(directory, b"T00/notex", ARCHIVE_LIMIT, TEXTURE_LIMIT)?;
    let white = load_named_texture_source(directory, b"T00/white", ARCHIVE_LIMIT, TEXTURE_LIMIT)?;
    let dot_r = load_named_texture_source(directory, b"Lens/dot_r", ARCHIVE_LIMIT, TEXTURE_LIMIT)?;
    Ok(StartupTextureSources { notex, white, dot_r })
}

fn find_file_case_insensitive(directory: &std::path::Path, filename: &str) -> Option<std::path::PathBuf> {
    let direct_path = directory.join(filename);
    if direct_path.is_file() {
        return Some(direct_path);
    }
    std::fs::read_dir(directory)
        .ok()
        .and_then(|entries| {
            entries.flatten().find_map(|entry| {
                let name = entry.file_name();
                if name.to_string_lossy().eq_ignore_ascii_case(filename) && entry.path().is_file() {
                    Some(entry.path())
                } else {
                    None
                }
            })
        })
}

fn load_7z_archive_entries(path: &std::path::Path)
    -> Result<std::sync::Arc<std::collections::HashMap<String, Vec<u8>>>, String>
{
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<HashMap<String, Vec<u8>>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if let Ok(guard) = cache.lock() {
        if let Some(entries) = guard.get(&key) {
            return Ok(Arc::clone(entries));
        }
    }

    let file = std::fs::File::open(path)
        .map_err(|error| format!("{}: open 7z failed: {error}", path.display()))?;
    let mut archive = sevenz_turbo::ArchiveReader::new(file, sevenz_turbo::Password::empty())
        .map_err(|error| format!("{}: open 7z failed: {error}", path.display()))?;
    let mut map = HashMap::new();
    archive
        .for_each_entries(|entry, reader| {
            if !entry.is_directory() {
                let entry_name = entry.name().replace('\\', "/");
                if let Some(filename) = entry_name.rsplit('/').next() {
                    let stem = filename
                        .strip_suffix(".png")
                        .or_else(|| filename.strip_suffix(".PNG"))
                        .unwrap_or_else(|| {
                            if let Some(dot) = filename.rfind('.') {
                                &filename[..dot]
                            } else {
                                filename
                            }
                        });
                    if filename.to_ascii_lowercase().ends_with(".png") {
                        let mut data = Vec::new();
                        reader.read_to_end(&mut data)?;
                        map.insert(stem.to_ascii_lowercase(), data);
                    }
                }
            }
            Ok(true)
        })
        .map_err(|error| format!("{}: read 7z failed: {error}", path.display()))?;

    let arc = Arc::new(map);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, Arc::clone(&arc));
    }
    Ok(arc)
}

pub fn decode_png_archived_texture(bytes: &[u8], limit: usize) -> Result<ArchivedTexture, String> {
    let probe = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(|error| format!("png header error: {error}"))?;
    let probe_info = probe.info();
    let width = probe_info.width;
    let height = probe_info.height;
    let count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "png dimensions overflow".to_string())?;
    let rgba_size = count
        .checked_mul(4)
        .ok_or_else(|| "png dimensions overflow".to_string())?;
    if rgba_size > limit {
        return Err("png decoded size exceeds limit".to_string());
    }

    // Preserve 8-bit indexed PNG palettes (PLTE + optional tRNS) for procedural fire/spark
    // textures (Sparks::HellFire*, MonitorNoise, DeskFire, ctf_base, etc.).
    if probe_info.color_type == png::ColorType::Indexed
        && probe_info.bit_depth == png::BitDepth::Eight
        && let Some(plte) = probe_info.palette.as_deref()
    {
        let mut retained_palette = [[0u8; 4]; 256];
        for (dst, rgb) in retained_palette.iter_mut().zip(plte.chunks_exact(3)) {
            *dst = [rgb[0], rgb[1], rgb[2], 255];
        }
        if let Some(trns) = probe_info.trns.as_deref() {
            for (dst, &a) in retained_palette.iter_mut().zip(trns.iter()) {
                dst[3] = a;
            }
        }
        let mut reader = probe;
        let output_size = reader
            .output_buffer_size()
            .ok_or_else(|| "png output buffer size overflow".to_string())?;
        let mut buf = vec![0u8; output_size];
        let frame = reader
            .next_frame(&mut buf)
            .map_err(|error| format!("png decode error: {error}"))?;
        let indices = buf[..frame.buffer_size()].to_vec();
        if indices.len() != count {
            return Err("png indexed buffer size mismatch".to_string());
        }
        let mut pixels = Vec::with_capacity(count);
        for &idx in &indices {
            pixels.push(retained_palette[idx as usize]);
        }
        let has_nonopaque_palette_entry = retained_palette.iter().any(|entry| entry[3] != 255);
        return Ok(ArchivedTexture {
            width,
            height,
            payload_format: 0,
            pixels,
            indexed: Some(IndexedTextureSource {
                palette: retained_palette,
                indices,
                has_nonopaque_palette_entry,
            }),
            compressed: None,
        });
    }

    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("png header error: {error}"))?;
    let output_size = reader
        .output_buffer_size()
        .ok_or_else(|| "png output buffer size overflow".to_string())?;
    let mut buf = vec![0u8; output_size];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|error| format!("png decode error: {error}"))?;
    let slice = &buf[..frame.buffer_size()];
    let mut pixels = Vec::with_capacity(count);
    let payload_format = match frame.color_type {
        png::ColorType::Rgba => {
            for p in slice.chunks_exact(4) {
                pixels.push([p[0], p[1], p[2], p[3]]);
            }
            3
        }
        png::ColorType::Rgb => {
            for p in slice.chunks_exact(3) {
                pixels.push([p[0], p[1], p[2], 255]);
            }
            2
        }
        png::ColorType::GrayscaleAlpha => {
            for p in slice.chunks_exact(2) {
                pixels.push([p[0], p[0], p[0], p[1]]);
            }
            3
        }
        png::ColorType::Grayscale => {
            for &g in slice {
                pixels.push([g, g, g, 255]);
            }
            2
        }
        other => return Err(format!("unsupported png color type: {other:?}")),
    };
    Ok(ArchivedTexture {
        width,
        height,
        payload_format,
        pixels,
        indexed: None,
        compressed: None,
    })
}

/// Load a simple `archive/entry` texture source from a supplied directory.
/// Prefers `<archive>.7z` containing PNGs when present, falling back to `<archive>.stx`.
/// This implements neither the engine filesystem callback nor image-file
/// fallback. In particular it must not be used as evidence that a GL texture
/// or renderer registry record exists. Paths are deliberately restricted to
/// portable ASCII filename components to prevent directory traversal.
pub fn load_named_texture_source(
    directory: &std::path::Path, name: &[u8], archive_limit: u64, texture_limit: usize,
) -> Result<ArchivedTexture, String> {
    use std::io::Read;
    let normalized = normalize_archive_texture_name(name).ok_or("unsupported texture name")?;
    let (archive_name, entry) = split_startup_texture_name(&normalized)
        .ok_or("unsupported texture name")?;
    let archive_name = std::str::from_utf8(&archive_name).map_err(|_| "invalid archive name")?;
    let archive_stem = archive_name.strip_suffix(".stx").unwrap_or(archive_name);
    let sevenz_name = format!("{archive_stem}.7z");

    if let Some(sevenz_path) = find_file_case_insensitive(directory, &sevenz_name) {
        let meta = std::fs::metadata(&sevenz_path)
            .map_err(|error| format!("{sevenz_name}: stat failed: {error}"))?;
        if meta.len() > archive_limit {
            return Err(format!("{sevenz_name}: archive exceeds size limit"));
        }
        let entries = load_7z_archive_entries(&sevenz_path)?;
        let entry_key = std::str::from_utf8(entry)
            .map_err(|_| "invalid entry name")?
            .to_ascii_lowercase();
        let png_bytes = entries
            .get(&entry_key)
            .ok_or_else(|| format!("{sevenz_name}: texture entry missing: {}", String::from_utf8_lossy(entry)))?;
        return decode_png_archived_texture(png_bytes, texture_limit);
    }

    let path = find_file_case_insensitive(directory, archive_name)
        .unwrap_or_else(|| directory.join(archive_name));
    if path.is_file() {
        let file = std::fs::File::open(&path)
            .map_err(|error| format!("{archive_name}: open failed: {error}"))?;
        let mut bytes = Vec::new();
        file.take(archive_limit.checked_add(1).ok_or("invalid archive limit")?)
            .read_to_end(&mut bytes).map_err(|error| format!("{archive_name}: read failed: {error}"))?;
        if bytes.len() as u64 > archive_limit {
            return Err(format!("{archive_name}: archive exceeds size limit"));
        }
        let archive = ResourceArchive::parse(&bytes).map_err(|error| format!("{archive_name}: {error:?}"))?;
        return archive.load_texture_source(entry, texture_limit)
            .map_err(|error| format!("texture source: {error:?}"))?
            .ok_or_else(|| format!("texture entry missing: {}", String::from_utf8_lossy(entry)));
    }

    // Fallback for custom packs supplying loose `<archive_stem>/<entry>.png` files.
    let entry_str = std::str::from_utf8(entry).map_err(|_| "invalid entry name")?;
    let loose_png = format!("{entry_str}.png");
    if let Some(png_path) = crate::engine::custom_maps::find_relative_file_ci(
        directory,
        &[archive_stem, &loose_png],
    ) {
        let file = std::fs::File::open(&png_path)
            .map_err(|error| format!("{}: open failed: {error}", png_path.display()))?;
        let mut bytes = Vec::new();
        file.take(archive_limit.checked_add(1).ok_or("invalid archive limit")?)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("{}: read failed: {error}", png_path.display()))?;
        return decode_png_archived_texture(&bytes, texture_limit);
    }

    Err(format!("{archive_name}: open failed: not found"))
}

/// Load a simple `archive/entry` texture source from an ordered list of
/// `Textures/` directories (highest priority first).
pub fn load_named_texture_source_from_dirs(
    directories: &[std::path::PathBuf],
    name: &[u8],
    archive_limit: u64,
    texture_limit: usize,
) -> Result<ArchivedTexture, String> {
    let mut last_err = None;
    for dir in directories {
        match load_named_texture_source(dir, name, archive_limit, texture_limit) {
            Ok(tex) => return Ok(tex),
            Err(err) => last_err = Some(err),
        }
    }
    Err(last_err.unwrap_or_else(|| "no texture directories".to_string()))
}

/// Decode known indexed (0), RGB (2), and RGBA (3) archive payloads.
/// For indexed data, the optional shared palette is the archive's 1024-byte
/// `Palette` entry; flag bit 0 instead selects a palette embedded at the
/// payload offset. Other payload formats and renderer-side quantization,
/// color transforms, and upload are intentionally not implemented.
pub fn decode_archived_texture(bytes: &[u8], shared_palette: Option<&[u8]>)
    -> Result<ArchivedTexture, ResourceError>
{
    if bytes.len() < 108 { return Err(ResourceError::InvalidPayload); }
    let width = word(bytes, 0x20);
    let height = word(bytes, 0x24);
    if width == 0 || height == 0 { return Err(ResourceError::InvalidPayload); }
    let count = (width as usize).checked_mul(height as usize).ok_or(ResourceError::InvalidPayload)?;
    let start = word(bytes, 0x28) as usize;
    if start < 108 { return Err(ResourceError::InvalidPayload); }
    let format = word(bytes, 0x4c);
    let flags = word(bytes, 0x54);
    let mut pixels = Vec::new();
    let mut indexed = None;
    let mut compressed = None;
    if let Some(dxt) = DxtFormat::from_stx_flags(flags) {
        let mip_data = bytes.get(start..).ok_or(ResourceError::InvalidPayload)?.to_vec();
        pixels = decode_dxt_to_rgba(dxt, width, height, &mip_data)?;
        compressed = Some(CompressedTextureData {
            format: dxt,
            mip_data,
            no_mipmaps: (flags & 0xa) != 0,
        });
    } else {
        match format {
            0 => {
                let (palette, pixel_start) = if flags & 1 != 0 {
                    let end = start.checked_add(1024).ok_or(ResourceError::InvalidPayload)?;
                    (bytes.get(start..end).ok_or(ResourceError::InvalidPayload)?, end)
                } else {
                    (shared_palette.filter(|p| p.len() >= 1024).ok_or(ResourceError::MissingPalette)?, start)
                };
                let end = pixel_start.checked_add(count).ok_or(ResourceError::InvalidPayload)?;
                let indices = bytes.get(pixel_start..end).ok_or(ResourceError::InvalidPayload)?;
                pixels.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                for &index in indices {
                    let offset = index as usize * 4;
                    pixels.push(palette[offset..offset + 4].try_into().unwrap());
                }
                let mut retained_palette = [[0u8; 4]; 256];
                for (dst, src) in retained_palette.iter_mut().zip(palette.chunks_exact(4)) {
                    dst.copy_from_slice(src);
                }
                let mut retained_indices = Vec::new();
                retained_indices.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                retained_indices.extend_from_slice(indices);
                indexed = Some(IndexedTextureSource {
                    has_nonopaque_palette_entry: retained_palette.iter().any(|entry| entry[3] != 255),
                    palette: retained_palette,
                    indices: retained_indices,
                });
            }
            2 => {
                let len = count.checked_mul(3).ok_or(ResourceError::InvalidPayload)?;
                let end = start.checked_add(len).ok_or(ResourceError::InvalidPayload)?;
                let rgb = bytes.get(start..end).ok_or(ResourceError::InvalidPayload)?;
                pixels.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                for pixel in rgb.chunks_exact(3) { pixels.push([pixel[0], pixel[1], pixel[2], 255]); }
            }
            3 => {
                let len = count.checked_mul(4).ok_or(ResourceError::InvalidPayload)?;
                let end = start.checked_add(len).ok_or(ResourceError::InvalidPayload)?;
                let rgba = bytes.get(start..end).ok_or(ResourceError::InvalidPayload)?;
                pixels.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                for pixel in rgba.chunks_exact(4) { pixels.push(pixel.try_into().unwrap()); }
            }
            _ => return Err(ResourceError::UnsupportedTextureFormat(format)),
        }
    }
    Ok(ArchivedTexture { width, height, payload_format: format, pixels, indexed, compressed })
}

/// Software fallback decoder for pre-compressed DXT1/DXT3/DXT5 level-0 payloads
/// (matching `DecodeCompressedTextureViaDdsMemory` at `0x20059a10`).
pub fn decode_dxt_to_rgba(
    format: DxtFormat,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<Vec<[u8; 4]>, ResourceError> {
    if width == 0 || height == 0 {
        return Err(ResourceError::InvalidPayload);
    }
    let bw = (width as usize).div_ceil(4);
    let bh = (height as usize).div_ceil(4);
    let needed = bw
        .checked_mul(bh)
        .and_then(|n| n.checked_mul(format.block_bytes()))
        .ok_or(ResourceError::InvalidPayload)?;
    if data.len() < needed {
        return Err(ResourceError::InvalidPayload);
    }
    let w = width as usize;
    let h = height as usize;
    let mut out = vec![[0u8; 4]; w * h];
    let rgb565 = |c: u16| -> [u8; 3] {
        let r = (((c >> 11) & 0x1f) * 255 / 31) as u8;
        let g = (((c >> 5) & 0x3f) * 255 / 63) as u8;
        let b = ((c & 0x1f) * 255 / 31) as u8;
        [r, g, b]
    };
    for by in 0..bh {
        for bx in 0..bw {
            let block = &data[(by * bw + bx) * format.block_bytes()..];
            let color_block = match format {
                DxtFormat::Dxt1 => &block[0..8],
                DxtFormat::Dxt3 | DxtFormat::Dxt5 => &block[8..16],
            };
            let c0 = u16::from_le_bytes([color_block[0], color_block[1]]);
            let c1 = u16::from_le_bytes([color_block[2], color_block[3]]);
            let bits = u32::from_le_bytes([color_block[4], color_block[5], color_block[6], color_block[7]]);
            let p0 = rgb565(c0);
            let p1 = rgb565(c1);
            let colors: [[u8; 4]; 4] = if format != DxtFormat::Dxt1 || c0 > c1 {
                [
                    [p0[0], p0[1], p0[2], 255],
                    [p1[0], p1[1], p1[2], 255],
                    [
                        ((2 * p0[0] as u16 + p1[0] as u16) / 3) as u8,
                        ((2 * p0[1] as u16 + p1[1] as u16) / 3) as u8,
                        ((2 * p0[2] as u16 + p1[2] as u16) / 3) as u8,
                        255,
                    ],
                    [
                        ((p0[0] as u16 + 2 * p1[0] as u16) / 3) as u8,
                        ((p0[1] as u16 + 2 * p1[1] as u16) / 3) as u8,
                        ((p0[2] as u16 + 2 * p1[2] as u16) / 3) as u8,
                        255,
                    ],
                ]
            } else {
                [
                    [p0[0], p0[1], p0[2], 255],
                    [p1[0], p1[1], p1[2], 255],
                    [
                        ((p0[0] as u16 + p1[0] as u16) / 2) as u8,
                        ((p0[1] as u16 + p1[1] as u16) / 2) as u8,
                        ((p0[2] as u16 + p1[2] as u16) / 2) as u8,
                        255,
                    ],
                    [0, 0, 0, 0],
                ]
            };

            let dxt5_alphas = if format == DxtFormat::Dxt5 {
                let a0 = block[0] as u16;
                let a1 = block[1] as u16;
                let mut lut = [0u8; 8];
                lut[0] = a0 as u8;
                lut[1] = a1 as u8;
                if a0 > a1 {
                    for i in 1..=6 {
                        lut[i + 1] = (((7 - i as u16) * a0 + (i as u16) * a1) / 7) as u8;
                    }
                } else {
                    for i in 1..=4 {
                        lut[i + 1] = (((5 - i as u16) * a0 + (i as u16) * a1) / 5) as u8;
                    }
                    lut[6] = 0;
                    lut[7] = 255;
                }
                let mut alpha_bits = 0u64;
                for i in 0..6 {
                    alpha_bits |= u64::from(block[2 + i]) << (i * 8);
                }
                Some((lut, alpha_bits))
            } else {
                None
            };

            for py in 0..4 {
                let y = by * 4 + py;
                if y >= h {
                    continue;
                }
                for px in 0..4 {
                    let x = bx * 4 + px;
                    if x >= w {
                        continue;
                    }
                    let idx = py * 4 + px;
                    let mut rgba = colors[((bits >> (idx * 2)) & 3) as usize];
                    match format {
                        DxtFormat::Dxt1 => {}
                        DxtFormat::Dxt3 => {
                            let byte = block[idx >> 1];
                            let nibble = if (idx & 1) == 0 { byte & 0x0f } else { byte >> 4 };
                            rgba[3] = nibble * 17;
                        }
                        DxtFormat::Dxt5 => {
                            if let Some((lut, alpha_bits)) = dxt5_alphas {
                                let a_idx = ((alpha_bits >> (idx * 3)) & 7) as usize;
                                rgba[3] = lut[a_idx];
                            }
                        }
                    }
                    out[y * w + x] = rgba;
                }
            }
        }
    }
    Ok(out)
}

impl<'a> ResourceArchive<'a> {
    /// Decode one named texture source from this archive. This only handles
    /// payload formats supported by `decode_archived_texture`: it does not
    /// perform the original renderer's quantization, filtering or GL upload.
    /// The caller resolves the archive path; engine filesystem semantics are
    /// not modeled. `limit` bounds entry bytes and expanded RGBA bytes;
    /// indexed sources additionally retain one byte per pixel and a palette.
    pub fn load_texture_source(&self, name: &[u8], limit: usize)
        -> Result<Option<ArchivedTexture>, ResourceError>
    {
        let Some(payload) = self.read(name, limit)? else { return Ok(None); };
        if payload.len() < 108 { return Err(ResourceError::InvalidPayload); }
        let rgba_size = (word(&payload, 0x20) as usize)
            .checked_mul(word(&payload, 0x24) as usize)
            .and_then(|n| n.checked_mul(4)).ok_or(ResourceError::OutputLimit)?;
        if rgba_size > limit { return Err(ResourceError::OutputLimit); }
        let needs_shared_palette = word(&payload, 0x4c) == 0 && word(&payload, 0x54) & 1 == 0;
        let palette = if needs_shared_palette { self.read(b"Palette", limit)? } else { None };
        decode_archived_texture(&payload, palette.as_deref()).map(Some)
    }
}
