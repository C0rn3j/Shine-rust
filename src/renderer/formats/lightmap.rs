//! Bounded CPU models of RendOGL BSP lightmap preparation, not GL uploads.

use super::resource::{ResourceArchive, ResourceError};

pub const SIDE: usize = 128;
pub const RGB_BYTES: usize = SIDE * SIDE * 3;
pub const RGBA_BYTES: usize = SIDE * SIDE * 4;

/// A negative or out-of-range surface index has no static lightmap.
pub fn surface_lightmap(index: i32, count: usize) -> Option<usize> {
    usize::try_from(index).ok().filter(|&value| value < count)
}

#[derive(Debug, PartialEq, Eq)]
pub enum LightmapError {
    Resource(ResourceError),
    InvalidLength,
    UnsupportedShift,
    InvalidRectangle,
    MissingStyleData,
    TooManyAtlases,
}

impl From<ResourceError> for LightmapError {
    fn from(error: ResourceError) -> Self { Self::Resource(error) }
}

/// Read the optional SLighting resource from an SLV archive. A missing entry
/// remains distinct from an empty entry; settings are explicitly supplied.
pub fn load_static_lightmaps(
    archive: &ResourceArchive<'_>, shift: u32, swap_red_blue: bool, limit: usize,
) -> Result<Option<Vec<Vec<u8>>>, LightmapError> {
    let Some(source) = archive.read(b"SLighting", limit)? else { return Ok(None); };
    convert_static_lightmaps(&source, shift, swap_red_blue).map(Some)
}

#[derive(Debug, PartialEq, Eq)]
pub struct StylePlacement {
    pub style_index: i32,
    pub destination: [i32; 2],
    pub size: [usize; 2],
    pub atlas: usize,
    pub atlas_position: [usize; 2],
}

#[derive(Debug, PartialEq, Eq)]
pub struct StyleAtlases {
    pub placements: Vec<StylePlacement>,
    pub images: Vec<Vec<u8>>,
}

/// Pack SLStyles and SLStyleData into owned atlas pixels. Words are decoded
/// little-endian, as used for PE32 maps; the engine's conversion callback has
/// not been verified independently. Initial untouched pixels are zeroed by
/// this model; subsequent atlas buffers preserve the preceding image.
pub fn build_style_atlases(
    records: &[u8], data: &[u8], swap_red_blue: bool,
) -> Result<StyleAtlases, LightmapError> {
    const MAX_STYLES: usize = 65_536;
    const MAX_ATLASES: usize = 256;
    if records.len() % 24 != 0 || records.len() / 24 > MAX_STYLES {
        return Err(LightmapError::InvalidLength);
    }
    let mut source = data.to_vec();
    let mut styles = Vec::with_capacity(records.len() / 24);
    for record in records.chunks_exact(24) {
        let word = |offset| i32::from_le_bytes(record[offset..offset + 4].try_into().unwrap());
        let width = usize::try_from(word(12)).map_err(|_| LightmapError::InvalidRectangle)?;
        let height = usize::try_from(word(16)).map_err(|_| LightmapError::InvalidRectangle)?;
        let offset = usize::try_from(word(20)).map_err(|_| LightmapError::InvalidRectangle)?;
        if width == 0 || height == 0 || width > SIDE || height > SIDE {
            return Err(LightmapError::InvalidRectangle);
        }
        let end = offset.checked_add(width * height * 3)
            .filter(|&end| end <= source.len()).ok_or(LightmapError::InvalidRectangle)?;
        if swap_red_blue {
            for pixel in source[offset..end].chunks_exact_mut(3) { pixel.swap(0, 2); }
        }
        styles.push((word(0), [word(4), word(8)], width, height, offset, end));
    }
    let mut skyline = Skyline::default();
    let mut image = vec![0; RGBA_BYTES];
    let mut images = Vec::new();
    let mut placements = Vec::with_capacity(styles.len());
    for (style_index, destination, width, height, offset, end) in styles {
        let (x, y) = match skyline.allocate(width, height) {
            Some(position) => position,
            None => {
                if images.len() + 1 >= MAX_ATLASES { return Err(LightmapError::TooManyAtlases); }
                images.push(image.clone());
                skyline = Skyline::default();
                skyline.allocate(width, height).ok_or(LightmapError::InvalidRectangle)?
            }
        };
        copy_style_rectangle(&mut image, x, y, width, height, &source[offset..end], false)?;
        placements.push(StylePlacement { style_index, destination, size: [width, height],
            atlas: images.len(), atlas_position: [x, y] });
    }
    if !placements.is_empty() { images.push(image); }
    Ok(StyleAtlases { placements, images })
}

/// Composite `SLStyles` onto a 128x128 RGBA base lightmap, matching RendOGL
/// `UpdateLightmapTextureStyles` (`0x2005fbe0`): add `style_rgb * style_texel`
/// and apply hue-preserving normalization when any channel reaches 256.
pub fn composite_lightmap_styles(
    base_rgba: &[u8],
    out_rgba: &mut [u8],
    placements: &[StylePlacement],
    indices: &[usize],
    atlas_images: &[Vec<u8>],
    mut style_rgb: impl FnMut(i32) -> [f32; 3],
) {
    composite_lightmap_placements(base_rgba, out_rgba, placements, indices, atlas_images,
        |_, style| style_rgb(style));
}

pub(crate) fn composite_lightmap_placements(
    base_rgba: &[u8],
    out_rgba: &mut [u8],
    placements: &[StylePlacement],
    indices: &[usize],
    atlas_images: &[Vec<u8>],
    mut style_rgb: impl FnMut(usize, i32) -> [f32; 3],
) {
    if base_rgba.len() != RGBA_BYTES || out_rgba.len() != RGBA_BYTES {
        return;
    }
    if indices.is_empty() {
        out_rgba.copy_from_slice(base_rgba);
        return;
    }
    let mut accum = vec![0.0f32; SIDE * SIDE * 3];
    for (dst, src) in accum.chunks_exact_mut(3).zip(base_rgba.chunks_exact(4)) {
        dst[0] = f32::from(src[0]);
        dst[1] = f32::from(src[1]);
        dst[2] = f32::from(src[2]);
    }
    for &idx in indices {
        let Some(p) = placements.get(idx) else { continue };
        let Some(atlas) = atlas_images.get(p.atlas) else { continue };
        let color = style_rgb(idx, p.style_index);
        if color[0] == 0.0 && color[1] == 0.0 && color[2] == 0.0 {
            continue;
        }
        for row in 0..p.size[1] {
            let Ok(dst_y) = usize::try_from(p.destination[1] + row as i32) else { continue };
            if dst_y >= SIDE { continue; }
            let src_y = p.atlas_position[1] + row;
            if src_y >= SIDE { continue; }
            for col in 0..p.size[0] {
                let Ok(dst_x) = usize::try_from(p.destination[0] + col as i32) else { continue };
                if dst_x >= SIDE { continue; }
                let src_x = p.atlas_position[0] + col;
                if src_x >= SIDE { continue; }
                let src_off = (src_y * SIDE + src_x) * 4;
                let dst_off = (dst_y * SIDE + dst_x) * 3;
                accum[dst_off] += f32::from(atlas[src_off]) * color[0];
                accum[dst_off + 1] += f32::from(atlas[src_off + 1]) * color[1];
                accum[dst_off + 2] += f32::from(atlas[src_off + 2]) * color[2];
            }
        }
    }
    for (dst, src) in out_rgba.chunks_exact_mut(4).zip(accum.chunks_exact(3)) {
        // UpdateLightmapTextureStyles (2005fbe0), CPU path. The x87
        // 0x59800004 bias rounds to nearest-even before the overflow test
        // and again after normalizing the integer RGB triplet.
        // 200603ab keeps 255/max in a register across all three products.
        // Rounding the scale to f32 or dividing last changes half-way cases.
        let [mut r, mut g, mut b] = [src[0], src[1], src[2]]
            .map(|v| f64::from(v.round_ties_even().max(0.0)));
        let max_c = r.max(g).max(b);
        if max_c >= 256.0 {
            let scale = 255.0 / max_c;
            r *= scale;
            g *= scale;
            b *= scale;
        }
        dst[0] = r.round_ties_even() as u8;
        dst[1] = g.round_ties_even() as u8;
        dst[2] = b.round_ties_even() as u8;
        dst[3] = 255;
    }
}

/// Missing/empty styles are treated as absent; nonempty styles require data.
pub fn load_style_atlases(
    archive: &ResourceArchive<'_>, swap_red_blue: bool, limit: usize,
) -> Result<Option<StyleAtlases>, LightmapError> {
    let Some(records) = archive.read(b"SLStyles", limit)? else { return Ok(None); };
    if records.is_empty() { return Ok(None); }
    let data = archive.read(b"SLStyleData", limit)?.filter(|data| !data.is_empty())
        .ok_or(LightmapError::MissingStyleData)?;
    build_style_atlases(&records, &data, swap_red_blue).map(Some)
}

/// Convert complete SLighting RGB maps in the ordinary (non-debug) color mode.
/// Only shifts 0..=15 are accepted to avoid the DLL's signed overflow cases.
/// Unlike the DLL's integer division of the lump length, partial maps are rejected.
pub fn convert_static_lightmaps(
    rgb: &[u8], shift: u32, swap_red_blue: bool,
) -> Result<Vec<Vec<u8>>, LightmapError> {
    if rgb.len() % RGB_BYTES != 0 { return Err(LightmapError::InvalidLength); }
    if shift > 15 { return Err(LightmapError::UnsupportedShift); }
    Ok(rgb.chunks_exact(RGB_BYTES).map(|map| {
        let mut rgba = Vec::with_capacity(RGBA_BYTES);
        for pixel in map.chunks_exact(3) {
            let mut c = [u32::from(pixel[0]) << shift, u32::from(pixel[1]) << shift,
                u32::from(pixel[2]) << shift];
            let max = *c.iter().max().unwrap();
            if max > 255 {
                for value in &mut c { *value = *value * 255 / max; }
            }
            if swap_red_blue { c.swap(0, 2); }
            rgba.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
        rgba
    }).collect())
}

/// Skyline placement used by the SLStyles lightmap atlas loader.
#[derive(Clone, Debug)]
pub struct Skyline {
    columns: [usize; SIDE],
}

impl Default for Skyline {
    fn default() -> Self { Self { columns: [0; SIDE] } }
}

impl Skyline {
    /// Strictly positive dimensions are a safety restriction, not a DLL check.
    pub fn allocate(&mut self, width: usize, height: usize) -> Option<(usize, usize)> {
        if width == 0 || height == 0 || width > SIDE || height > SIDE { return None; }
        let mut best = SIDE;
        let mut position = None;
        for x in 0..=SIDE - width {
            let mut y = 0;
            let mut fits = true;
            for &column in &self.columns[x..x + width] {
                if column >= best { fits = false; break; }
                y = y.max(column);
            }
            if fits { best = y; position = Some((x, y)); }
        }
        let (x, y) = position?;
        if y + height > SIDE { return None; }
        self.columns[x..x + width].fill(y + height);
        Some((x, y))
    }
}

/// Copy a tightly packed style RGB rectangle into a caller-owned RGBA atlas.
/// Untouched atlas pixels retain their prior contents, as in the original.
pub fn copy_style_rectangle(
    atlas: &mut [u8], x: usize, y: usize, width: usize, height: usize,
    rgb: &[u8], swap_red_blue: bool,
) -> Result<(), LightmapError> {
    if atlas.len() != RGBA_BYTES || width == 0 || height == 0 ||
        x.checked_add(width).is_none_or(|v| v > SIDE) ||
        y.checked_add(height).is_none_or(|v| v > SIDE) ||
        width.checked_mul(height).and_then(|v| v.checked_mul(3)) != Some(rgb.len()) {
        return Err(LightmapError::InvalidRectangle);
    }
    for row in 0..height {
        for col in 0..width {
            let src = (row * width + col) * 3;
            let dst = ((y + row) * SIDE + x + col) * 4;
            let (r, b) = if swap_red_blue { (rgb[src + 2], rgb[src]) }
                else { (rgb[src], rgb[src + 2]) };
            atlas[dst..dst + 4].copy_from_slice(&[r, rgb[src + 1], b, 255]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_indices_are_checked() {
        assert_eq!(surface_lightmap(-1, 2), None);
        assert_eq!(surface_lightmap(0, 2), Some(0));
        assert_eq!(surface_lightmap(1, 2), Some(1));
        assert_eq!(surface_lightmap(2, 2), None);
    }

    fn record(style: i32, width: i32, height: i32, offset: i32) -> Vec<u8> {
        [style, 7, 9, width, height, offset].iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn make_archive(entries: &[(&[u8], &[u8])]) -> Vec<u8> {
        let start = 20 + entries.len() * 88;
        let mut bytes = vec![0; start];
        bytes[..4].copy_from_slice(b"SPCK");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        bytes[16..20].copy_from_slice(&20u32.to_le_bytes());
        for (i, (name, data)) in entries.iter().enumerate() {
            let p = 20 + i * 88;
            bytes[p..p + name.len()].copy_from_slice(name);
            bytes[p + 64..p + 68].copy_from_slice(&(data.len() as u32).to_le_bytes());
            let payload_offset = bytes.len() as u32;
            bytes[p + 68..p + 72].copy_from_slice(&payload_offset.to_le_bytes());
            let next = if i + 1 == entries.len() { u32::MAX } else { (p + 88) as u32 };
            bytes[p + 72..p + 76].copy_from_slice(&next.to_le_bytes());
            bytes.extend_from_slice(data);
        }
        bytes
    }

    #[test]
    fn style_atlas_packing_and_shared_source_swaps() {
        let mut records = record(3, 1, 1, 0);
        records.extend(record(4, 1, 1, 0));
        let result = build_style_atlases(&records, &[1, 2, 3], true).unwrap();
        assert_eq!(result.placements[0].destination, [7, 9]);
        assert_eq!(result.placements[1].atlas_position, [1, 0]);
        assert_eq!(&result.images[0][..8], &[1, 2, 3, 255, 1, 2, 3, 255]);
        assert_eq!(build_style_atlases(&records, &[1, 2], false), Err(LightmapError::InvalidRectangle));
        assert_eq!(build_style_atlases(&record(0, 129, 1, 0), &[], false), Err(LightmapError::InvalidRectangle));
        let mut full = record(0, 128, 128, 0);
        full.extend(record(1, 1, 1, 0));
        let result = build_style_atlases(&full, &vec![4; RGB_BYTES], false).unwrap();
        assert_eq!(result.images.len(), 2);
        assert_eq!(result.placements[1].atlas, 1);
        assert_eq!(&result.images[1][4..8], &[4, 4, 4, 255]);
    }

    #[test]
    fn reads_lightmap_resources_from_archive() {
        let lighting = vec![5; RGB_BYTES];
        let records = record(2, 1, 1, 0);
        let bytes = make_archive(&[(b"SLighting", &lighting), (b"SLStyles", &records),
            (b"SLStyleData", &[10, 20, 30])]);
        let archive = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(&load_static_lightmaps(&archive, 0, false, RGB_BYTES).unwrap().unwrap()[0][..4], &[5, 5, 5, 255]);
        let styles = load_style_atlases(&archive, false, RGB_BYTES).unwrap().unwrap();
        assert_eq!(&styles.images[0][..4], &[10, 20, 30, 255]);
        assert_eq!(load_static_lightmaps(&archive, 0, false, 1), Err(LightmapError::Resource(ResourceError::OutputLimit)));
        let bytes = make_archive(&[(b"SLStyles", &records)]);
        let archive = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(load_style_atlases(&archive, false, RGB_BYTES), Err(LightmapError::MissingStyleData));
        assert_eq!(load_static_lightmaps(&archive, 0, false, RGB_BYTES), Ok(None));
    }

    #[test]
    fn shipped_map_lighting_when_available() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !directory.is_dir() { return; }
        let mut maps_with_lighting = 0;
        for item in std::fs::read_dir(directory).unwrap() {
            let path = item.unwrap().path();
            if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("slv")) { continue; }
            let bytes = std::fs::read(&path).unwrap();
            let archive = ResourceArchive::parse(&bytes).unwrap();
            if let Some(maps) = load_static_lightmaps(&archive, 0, false, 32 * 1024 * 1024)
                .unwrap_or_else(|e| panic!("{}: {e:?}", path.display())) {
                assert!(maps.iter().all(|map| map.len() == RGBA_BYTES));
                maps_with_lighting += 1;
            }
            load_style_atlases(&archive, false, 32 * 1024 * 1024)
                .unwrap_or_else(|e| panic!("{} styles: {e:?}, entry {:?}", path.display(), archive.find(b"SLStyles")));
        }
        assert!(maps_with_lighting > 0);
    }

    #[test]
    fn static_lightmaps_scale_and_swap() {
        let mut source = vec![0; RGB_BYTES * 2];
        source[..6].copy_from_slice(&[100, 50, 25, 255, 128, 0]);
        source[RGB_BYTES..RGB_BYTES + 3].copy_from_slice(&[1, 2, 3]);
        let maps = convert_static_lightmaps(&source, 1, true).unwrap();
        assert_eq!(&maps[0][..8], &[50, 100, 200, 255, 0, 128, 255, 255]);
        assert_eq!(&maps[1][..4], &[6, 4, 2, 255]);
        assert_eq!(convert_static_lightmaps(&[1], 0, false), Err(LightmapError::InvalidLength));
        assert_eq!(convert_static_lightmaps(&[], 16, false), Err(LightmapError::UnsupportedShift));
    }

    #[test]
    fn skyline_chooses_leftmost_lowest_and_preserves_state_on_failure() {
        let mut s = Skyline::default();
        assert_eq!(s.allocate(64, 10), Some((0, 0)));
        assert_eq!(s.allocate(64, 20), Some((64, 0)));
        assert_eq!(s.allocate(64, 118), Some((0, 10)));
        assert_eq!(s.allocate(65, 109), None);
        assert_eq!(s.allocate(64, 108), Some((64, 20)));
        assert_eq!(s.allocate(1, 1), None);
        assert_eq!(s.allocate(0, 1), None);
    }

    #[test]
    fn style_copy_checks_bounds_and_preserves_other_pixels() {
        let mut atlas = vec![7; RGBA_BYTES];
        copy_style_rectangle(&mut atlas, 127, 126, 1, 2, &[1, 2, 3, 4, 5, 6], true).unwrap();
        let p = (126 * SIDE + 127) * 4;
        assert_eq!(&atlas[p..p + 4], &[3, 2, 1, 255]);
        assert_eq!(&atlas[p + SIDE * 4..p + SIDE * 4 + 4], &[6, 5, 4, 255]);
        assert_eq!(atlas[0], 7);
        let before = atlas.clone();
        assert_eq!(copy_style_rectangle(&mut atlas, 127, 127, 2, 1, &[0; 6], false), Err(LightmapError::InvalidRectangle));
        assert_eq!(atlas, before);
    }

    #[test]
    fn composite_lightmap_styles_adds_and_normalizes_hue() {
        let mut base = vec![0u8; RGBA_BYTES];
        base[0..4].copy_from_slice(&[100, 50, 25, 255]);
        base[4..8].copy_from_slice(&[200, 100, 50, 255]);
        let mut atlas = vec![0u8; RGBA_BYTES];
        // Two pixels at (0, 0) and (1, 0)
        atlas[0..4].copy_from_slice(&[20, 30, 40, 255]);
        atlas[4..8].copy_from_slice(&[200, 0, 0, 255]);
        let placements = vec![StylePlacement {
            style_index: 32,
            destination: [0, 0],
            size: [2, 1],
            atlas: 0,
            atlas_position: [0, 0],
        }];
        let mut out = vec![0u8; RGBA_BYTES];
        composite_lightmap_styles(&base, &mut out, &placements, &[0], &[atlas.clone()], |_| [1.0, 1.0, 1.0]);
        assert_eq!(&out[0..4], &[120, 80, 65, 255]);
        // Pixel 1: (400, 100, 50) -> scaled by 255/400 = (255, 64, 32)
        assert_eq!(out[4], 255);
        assert_eq!(out[5], 64);
        assert_eq!(out[6], 32);
        assert_eq!(out[7], 255);

        composite_lightmap_styles(&base, &mut out, &placements, &[0], std::slice::from_ref(&atlas), |_| [0.025, 0.25, 0.0625]);
        assert_eq!(&out[0..4], &[100, 58, 28, 255]);
        // Lighting03: 154 * (255 / 420) falls just below 93.5 in f64.
        base[4..8].copy_from_slice(&[220, 154, 154, 255]);
        composite_lightmap_styles(&base, &mut out, &placements, &[0], std::slice::from_ref(&atlas), |_| [1.; 3]);
        assert_eq!(&out[4..8], &[255, 93, 93, 255]);
        composite_lightmap_styles(&base, &mut out, &placements, &[0], &[atlas], |_| [0.0, 0.0, 0.0]);
        assert_eq!(&out[0..8], &base[0..8]);
    }
}
