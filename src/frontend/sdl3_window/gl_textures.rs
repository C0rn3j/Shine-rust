use std::ffi::{c_int, c_void};
use std::path::{Path, PathBuf};
use crate::renderer::fire::DeskFire;
use crate::renderer::formats::font::{FontGlyph32, FontMetrics};
use crate::renderer::formats::resource::{
    decode_png_archived_texture, load_named_texture_source, load_named_texture_source_from_dirs,
};
use crate::renderer::formats::smd::SmdModelData;
use super::ffi::*;
#[cfg(target_os = "windows")]
use super::ffi::win_sdl3::*;
use super::settings::*;

#[derive(Clone, Copy)]
pub(super) struct TextureUploadOptions {
    pub(super) half_resolution: bool,
    pub(super) generate_mipmaps: bool,
    pub(super) simple_mipmaps: bool,
    pub(super) compressed: bool,
}

pub(super) fn downsample_rgba_2x2(pixels: &[[u8; 4]], width: u32, height: u32) -> (Vec<[u8; 4]>, u32, u32) {
    let w = width as usize;
    let h = height as usize;
    let nw = (w >> 1).max(1);
    let nh = (h >> 1).max(1);
    let mut out = vec![[0u8; 4]; nw * nh];
    for y in 0..nh {
        let sy = (y * 2).min(h - 1);
        let sy1 = (sy + 1).min(h - 1);
        for x in 0..nw {
            let sx = (x * 2).min(w - 1);
            let sx1 = (sx + 1).min(w - 1);
            let p00 = pixels[sy * w + sx];
            let p10 = pixels[sy * w + sx1];
            let p01 = pixels[sy1 * w + sx];
            let p11 = pixels[sy1 * w + sx1];
            let dst = &mut out[y * nw + x];
            for c in 0..4 {
                let sum = u16::from(p00[c]) + u16::from(p10[c]) + u16::from(p01[c]) + u16::from(p11[c]);
                dst[c] = (sum >> 2) as u8;
            }
        }
    }
    (out, nw as u32, nh as u32)
}

pub(super) fn downsample_rgba_3x3_weighted(pixels: &[[u8; 4]], width: u32, height: u32) -> (Vec<[u8; 4]>, u32, u32) {
    const KERNEL: [u32; 9] = [1, 2, 1, 2, 4, 2, 1, 2, 1];
    let w = width as usize;
    let h = height as usize;
    let nw = (w >> 1).max(1);
    let nh = (h >> 1).max(1);
    let mut out = vec![[0u8; 4]; nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            let mut ki = 0usize;
            for dy in 0..3 {
                let sy = (h + y * 2 + dy - 1) % h;
                for dx in 0..3 {
                    let sx = (w + x * 2 + dx - 1) % w;
                    let p = pixels[sy * w + sx];
                    let kw = KERNEL[ki];
                    ki += 1;
                    for c in 0..4 {
                        acc[c] += u32::from(p[c]) * kw;
                    }
                }
            }
            let dst = &mut out[y * nw + x];
            for c in 0..4 {
                dst[c] = (acc[c] >> 4) as u8;
            }
        }
    }
    (out, nw as u32, nh as u32)
}

pub(super) type GlCompressedTexImage2DFn = unsafe extern "system" fn(
    target: u32,
    level: c_int,
    internalformat: c_int,
    width: c_int,
    height: c_int,
    border: c_int,
    image_size: c_int,
    data: *const c_void,
);

pub(super) unsafe fn compressed_tex_image_2d_fn() -> Option<GlCompressedTexImage2DFn> {
    if !unsafe { crate::frontend::gl_backend::has_extension("GL_EXT_texture_compression_s3tc") } {
        return None;
    }
    for name in [b"glCompressedTexImage2D\0".as_slice(), b"glCompressedTexImage2DARB\0".as_slice()] {
        let ptr = unsafe { SDL_GL_GetProcAddress(name.as_ptr().cast()) };
        if !ptr.is_null() {
            return Some(unsafe { std::mem::transmute::<*mut c_void, GlCompressedTexImage2DFn>(ptr) });
        }
    }
    None
}

pub(super) fn upload_rgba_texture(textures_dir: &Path, name: &[u8], repeat: bool) -> Option<GlTexture> {
    upload_rgba_texture_with_options(
        textures_dir,
        name,
        repeat,
        TextureUploadOptions {
            half_resolution: false,
            generate_mipmaps: false,
            simple_mipmaps: false,
            compressed: false,
        },
    )
}

pub(super) fn upload_rgba_texture_with_options(
    textures_dir: &Path,
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Option<GlTexture> {
    match try_upload_rgba_texture_with_options(textures_dir, name, repeat, opts) {
        Ok(tex) => Some(tex),
        Err(err) => {
            crate::frontend::log_line(&format!("Shine: texture '{}' load failed: {err}", String::from_utf8_lossy(name)));
            None
        }
    }
}

pub(super) fn upload_rgba_texture_from_dirs(
    textures_dirs: &[PathBuf],
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Option<GlTexture> {
    match try_upload_rgba_texture_from_dirs(textures_dirs, name, repeat, opts) {
        Ok(tex) => Some(tex),
        Err(err) => {
            crate::frontend::log_line(&format!("Shine: texture '{}' load failed: {err}", String::from_utf8_lossy(name)));
            None
        }
    }
}

pub(super) fn reupload_rgba_texture_with_options(
    id: u32,
    textures_dir: &Path,
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    reupload_rgba_texture_from_dirs(id, &[textures_dir.to_path_buf()], name, repeat, opts)
}

pub(super) fn reupload_rgba_texture_from_dirs(
    id: u32,
    textures_dirs: &[PathBuf],
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    upload_rgba_texture_to_id(Some(id), textures_dirs, name, repeat, opts)
}

pub(super) fn try_upload_rgba_texture_with_options(
    textures_dir: &Path,
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    try_upload_rgba_texture_from_dirs(&[textures_dir.to_path_buf()], name, repeat, opts)
}

pub(super) fn try_upload_rgba_texture_from_dirs(
    textures_dirs: &[PathBuf],
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    upload_rgba_texture_to_id(None, textures_dirs, name, repeat, opts)
}

/// Load a standalone PNG image file (such as a custom map `preview.png`) as a
/// non-repeating RGBA GL texture.
pub(super) fn upload_png_file_texture(path: &Path) -> Option<GlTexture> {
    const PNG_LIMIT: usize = 16 * 1024 * 1024;
    let bytes = std::fs::read(path).ok()?;
    let tex = decode_png_archived_texture(&bytes, PNG_LIMIT).ok()?;
    let mut id = 0u32;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 {
            return None;
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as c_int,
            tex.width as c_int,
            tex.height as c_int,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            tex.pixels.as_ptr().cast(),
        );
    }
    Some(GlTexture {
        id,
        width: tex.width,
        height: tex.height,
    })
}

// RendOGL 2007d6a0 / 20035f70: square uploads interpolate between
// endpoint texels. IPL truncates the fractional weight to 14 bits before
// interpolating channels. Keep the logical dimensions for UVs.
fn square_texture(src: &[[u8; 4]], w: usize, h: usize) -> Vec<[u8; 4]> {
    resize_square(src, w, h, w.max(h))
}

fn resize_square(src: &[[u8; 4]], w: usize, h: usize, side: usize) -> Vec<[u8; 4]> {
    const ONE: usize = 1 << 14;
    let span = (side - 1).max(1);
    let axis = |pos: usize, size: usize| {
        let u = pos * (size - 1);
        (u / span, u % span * ONE / span)
    };
    let mut dst = Vec::with_capacity(side * side);
    for y in 0..side {
        let (v, fy) = axis(y, h);
        for x in 0..side {
            let (u, fx) = axis(x, w);
            let base = v * w + u;
            let row = |i: usize, c: usize| {
                let next = i + usize::from(fx != 0);
                // IPL keeps six fractional bits between horizontal and vertical filtering.
                (src[i][c] as u32 * (ONE - fx) as u32 + src[next][c] as u32 * fx as u32) >> 8
            };
            dst.push(std::array::from_fn(|c| {
                let top = row(base, c) * (ONE - fy) as u32;
                let bottom = if fy == 0 { 0 } else { row(base + w, c) * fy as u32 };
                ((top + bottom) >> 20) as u8
            }));
        }
    }
    dst
}

#[test]
fn sky_resize_filters_directly_to_target_with_six_intermediate_fraction_bits() {
    let row = [[2; 4], [5; 4], [0; 4], [9; 4]];
    let face = resize_square(&row.repeat(2), 4, 2, 2);
    assert_eq!(face, [[2; 4], [9; 4], [2; 4], [9; 4]]);
    let square = resize_square(&[[2; 4], [5; 4], [0; 4], [0; 4]], 2, 2, 4);
    assert_eq!(square[5], [1; 4]);
}

#[test]
fn square_texture_interpolates_short_axis_with_fixed_endpoints() {
    let row = [[165; 4], [171; 4]];
    // Sipl iplResize, linear mode: both intermediate weights truncate.
    let expected = [[165; 4], [166; 4], [168; 4], [171; 4]];
    assert_eq!(square_texture(&row.repeat(4), 2, 4), expected.repeat(4));
    let columns = [[165; 4], [171; 4]].map(|p| [p; 4]).concat();
    assert_eq!(square_texture(&columns, 4, 2), expected.map(|p| [p; 4]).concat());
    // A 64x128 flag-sized probe distinguishes 14-bit weights from
    // exact interpolation and higher-precision fixed-point weights.
    let mut flag = vec![[0; 4]; 64 * 128];
    flag[1] = [68, 230, 1, 255];
    flag[2] = [195, 40, 128, 255];
    assert_eq!(square_texture(&flag, 64, 128)[4], [192, 43, 125, 255]);
}

fn upload_rgba_texture_to_id(
    existing_id: Option<u32>,
    textures_dirs: &[PathBuf],
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    const ARCHIVE_LIMIT: u64 = 32 * 1024 * 1024;
    const TEXTURE_LIMIT: usize = 8 * 1024 * 1024;
    let tex = load_named_texture_source_from_dirs(textures_dirs, name, ARCHIVE_LIMIT, TEXTURE_LIMIT)?;
    // RendOGL startup mask: TEX_FLAG_CLAMP | TEX_FLAG_NO_DOWNSCALE_OR_FALLBACK.
    let detail_mask = name.eq_ignore_ascii_case(b"Lens/dot_r");
    let (mut pixels, mut w, mut h) = if !detail_mask && opts.half_resolution && repeat
        && tex.compressed.is_none() && tex.width.max(tex.height) <= 4096 {
        // RendOGL chooses the final square dimensions before resampling.
        // Halving both axes first would discard half of a 256x128 sky face's rows.
        let side = (tex.width.max(tex.height) / 2).max(1);
        (resize_square(&tex.pixels, tex.width as usize, tex.height as usize, side as usize), side, side)
    } else if !detail_mask && opts.half_resolution && (tex.width > 1 || tex.height > 1) {
        downsample_rgba_2x2(&tex.pixels, tex.width, tex.height)
    } else {
        (tex.pixels, tex.width, tex.height)
    };
    let out_w = w;
    let out_h = h;
    if repeat && w != h && w.max(h) <= 4096 && tex.compressed.is_none() {
        pixels = square_texture(&pixels, w as usize, h as usize);
        w = w.max(h);
        h = w;
    }
    let mut id = existing_id.unwrap_or(0);
    // Match RendOGL CreateOrUpdateTextureFromPixels (0x2007d6a0): uncompressed payloads
    // always upload as GL_RGBA; r_CompressTextures only gates pre-compressed DXT1/DXT3/DXT5
    // uploads via glCompressedTexImage2D (never GL_COMPRESSED_RGBA 0x84EE).
    let internal_format = GL_RGBA as c_int;
    unsafe {
        if existing_id.is_none() {
            glGenTextures(1, &mut id);
            if id == 0 {
                return Err("glGenTextures returned 0".to_string());
            }
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        if detail_mask {
            const GL_CLAMP: c_int = 0x2900;
            const GL_CLAMP_TO_BORDER: c_int = 0x812d;
            let wrap = if cfg!(target_os = "emscripten") {
                GL_CLAMP_TO_EDGE
            } else if crate::frontend::gl_backend::is_modern() {
                GL_CLAMP_TO_BORDER
            } else {
                GL_CLAMP
            };
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, wrap);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, wrap);
        } else if repeat {
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        }
        let mut uploaded_compressed = false;
        if let Some(comp) = tex.compressed.as_ref().filter(|_| opts.compressed && !opts.half_resolution) {
            if let Some(gl_compressed_tex_image_2d) = compressed_tex_image_2d_fn() {
                let mut offset = 0usize;
                let mut cw = tex.width as i32;
                let mut ch = tex.height as i32;
                let mut level = 0 as c_int;
                let block_bytes = comp.format.block_bytes();
                let gl_fmt = comp.format.gl_internal_format() as c_int;
                while (cw > 0 || ch > 0) && offset < comp.mip_data.len() {
                    let mw = cw.max(1);
                    let mh = ch.max(1);
                    let size = ((mw as usize + 3) >> 2) * ((mh as usize + 3) >> 2) * block_bytes;
                    if offset + size > comp.mip_data.len() {
                        break;
                    }
                    crate::frontend::gl_backend::flush();
                    gl_compressed_tex_image_2d(
                        GL_TEXTURE_2D,
                        level,
                        gl_fmt,
                        mw,
                        mh,
                        0,
                        size as c_int,
                        comp.mip_data[offset..offset + size].as_ptr().cast(),
                    );
                    crate::frontend::gl_backend::note_texture_level(id, level, mw, mh);
                    uploaded_compressed = true;
                    if !opts.generate_mipmaps || comp.no_mipmaps {
                        break;
                    }
                    offset += size;
                    level += 1;
                    cw >>= 1;
                    ch >>= 1;
                }
            }
        }
        if !uploaded_compressed {
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                internal_format,
                w as c_int,
                h as c_int,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                pixels.as_ptr().cast(),
            );
            if opts.generate_mipmaps {
                let mut level = 1 as c_int;
                while w > 1 || h > 1 {
                    let (next_pixels, nw, nh) = if opts.simple_mipmaps {
                        downsample_rgba_2x2(&pixels, w, h)
                    } else {
                        downsample_rgba_3x3_weighted(&pixels, w, h)
                    };
                    pixels = next_pixels;
                    w = nw;
                    h = nh;
                    glTexImage2D(
                        GL_TEXTURE_2D,
                        level,
                        internal_format,
                        w as c_int,
                        h as c_int,
                        0,
                        GL_RGBA,
                        GL_UNSIGNED_BYTE,
                        pixels.as_ptr().cast(),
                    );
                    level += 1;
                }
            }
        }
    }
    Ok(GlTexture {
        id,
        width: out_w,
        height: out_h,
    })
}

pub(super) fn load_bitmap_font_named(
    textures_dir: &Path,
    system_dir: &Path,
    tex_name: &[u8],
    ofs_name: &str,
) -> Option<BitmapFont> {
    let texture = upload_rgba_texture(textures_dir, tex_name, false)?;
    unsafe {
        glBindTexture(GL_TEXTURE_2D, texture.id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    }
    let ofs_bytes = std::fs::read(system_dir.join(ofs_name)).ok()?;
    let metrics = FontMetrics::parse(&ofs_bytes).ok()?;
    let glyphs = metrics
        .glyphs
        .iter()
        .map(|g| FontGlyph32 {
            x: i16::from_le_bytes([g[0], g[1]]),
            y: i16::from_le_bytes([g[2], g[3]]),
            width: i16::from_le_bytes([g[4], g[5]]),
            height: i16::from_le_bytes([g[6], g[7]]),
        })
        .collect();
    Some(BitmapFont { texture, glyphs })
}

pub(super) fn resolve_font_effector_texture(
    data_dir: Option<&Path>,
    effector_name: &str,
    fallback_tex: &'static [u8],
) -> Vec<u8> {
    if let Some(dir) = data_dir {
        if let Ok(index) = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(dir) {
            if let Some(body) = index.get(effector_name) {
                if let Ok(parsed) = crate::renderer::formats::effector::parse_ui_effector_body(body) {
                    if let Some(tex) = parsed.texture_name {
                        return tex;
                    }
                }
            }
        }
    }
    fallback_tex.to_vec()
}

pub(super) fn load_all_renderer_fonts(
    textures_dir: &Path,
    system_dir: &Path,
    effectors_dir: Option<&Path>,
) -> [Option<BitmapFont>; 4] {
    let slots = [
        ("Font_medium", b"interface/font_menu".as_slice(), "font_medium.ofs"),
        ("Font_large", b"interface/font_large".as_slice(), "font_large.ofs"),
        ("Font_menu", b"interface/stfont1".as_slice(), "font_menu.ofs"),
        ("Font_boldmenu", b"interface/stfont2".as_slice(), "font_boldmenu.ofs"),
    ];
    slots.map(|(eff_name, fallback_tex, ofs_name)| {
        let tex_name = resolve_font_effector_texture(effectors_dir, eff_name, fallback_tex);
        load_bitmap_font_named(textures_dir, system_dir, &tex_name, ofs_name)
    })
}

#[allow(dead_code)]
pub(super) fn load_bitmap_font(textures_dir: &Path, system_dir: &Path) -> Option<BitmapFont> {
    load_bitmap_font_named(textures_dir, system_dir, b"interface/stfont1", "font_menu.ofs")
}

pub(super) unsafe fn draw_tinted_textured_rect(
    tex: GlTexture,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    color: [f32; 4],
) { unsafe {
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, tex.id);
    glColor4f(color[0], color[1], color[2], color[3]);
    glBegin(GL_QUADS);
    glTexCoord2f(u0, v0);
    glVertex2f(x, y);
    glTexCoord2f(u1, v0);
    glVertex2f(x + w, y);
    glTexCoord2f(u1, v1);
    glVertex2f(x + w, y + h);
    glTexCoord2f(u0, v1);
    glVertex2f(x, y + h);
    glEnd();
    glDisable(GL_TEXTURE_2D);
}}

pub(super) unsafe fn draw_textured_rect(tex: GlTexture, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, alpha: f32) { unsafe {
    draw_tinted_textured_rect(tex, x, y, w, h, u0, v0, u1, v1, [1.0, 1.0, 1.0, alpha]);
}}

pub(super) unsafe fn draw_iface_hud_number(
    iface: GlTexture,
    x: f32,
    y: f32,
    text: &str,
    large: bool,
    right_align: bool,
    color: [f32; 4],
) { unsafe {
    // Subrects from Interface/iface (`ClientDrawFormattedLargeHudNumber` 0x10023580
    // and `ClientDrawFormattedSmallHudNumber` 0x100237c0).
    let glyph_rect = |b: u8| -> Option<(f32, f32, f32, f32)> {
        if large {
            match b {
                b'0' => Some((172.0, 30.0, 19.0, 16.0)),
                b'1'..=b'9' => Some((1.0 + f32::from(b - b'1') * 19.0, 30.0, 19.0, 16.0)),
                b'-' => Some((194.0, 30.0, 19.0, 16.0)),
                _ => None,
            }
        } else {
            match b {
                b'0' => Some((127.0, 46.0, 14.0, 12.0)),
                b'1'..=b'9' => Some((1.0 + f32::from(b - b'1') * 14.0, 46.0, 14.0, 12.0)),
                b'-' => Some((141.0, 46.0, 14.0, 12.0)),
                _ => None,
            }
        }
    };
    let default_w = if large { 19.0 } else { 14.0 };
    let total_w: f32 = text
        .bytes()
        .map(|b| glyph_rect(b).map(|(_, _, w, _)| w).unwrap_or(default_w) + 2.0)
        .sum();
    let mut cx = if right_align { x - total_w } else { x };
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    for b in text.bytes() {
        if let Some((sx, sy, sw, sh)) = glyph_rect(b) {
            draw_tinted_textured_rect(
                iface,
                cx,
                y,
                sw,
                sh,
                sx / tw,
                sy / th,
                (sx + sw) / tw,
                (sy + sh) / th,
                color,
            );
            cx += sw + 2.0;
        } else {
            cx += default_w + 2.0;
        }
    }
}}

pub(super) unsafe fn draw_ctf_hud_flag_icon(iface: GlTexture, x: f32, y: f32, size_scale: f32, color: [f32; 4]) { unsafe {
    // Source rect (7, 94, 29, 28) in Interface/iface (`ClientDrawTimedHudAndTeamIndicators` 0x10023e20).
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    draw_tinted_textured_rect(
        iface,
        x,
        y,
        29.0 * size_scale,
        28.0 * size_scale,
        7.0 / tw,
        94.0 / th,
        36.0 / tw,
        122.0 / th,
        color,
    );
}}

/// Tactical body-region HUD diagram and medipack active icon (`ClientDrawHudAtlasIcon` `0x10022ff0`).
pub(super) unsafe fn draw_tactical_body_diagram_hud(
    iface: GlTexture,
    win_w: f32,
    win_h: f32,
    organ_bits: u32,
    tactical_mode: bool,
    blink_on: bool,
) { unsafe {
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    let draw_part = |dx: f32, dy: f32, sx: f32, sy: f32, pw: f32, ph: f32, color: [f32; 4]| {
        draw_tinted_textured_rect(
            iface,
            dx,
            dy,
            pw,
            ph,
            sx / tw,
            sy / th,
            (sx + pw) / tw,
            (sy + ph) / th,
            color,
        );
    };
    if tactical_mode {
        let x_base = win_w - 60.0;
        let y_base = 100.0;
        let region_style = |bits: u32| -> Option<[f32; 4]> {
            let v = bits & 7;
            if !blink_on && v >= 4 {
                return None;
            }
            let color = if (v & 1) != 0 {
                [0.3, 0.3, 0.0, 0.4]
            } else if (v & 2) != 0 {
                [0.3, 0.0, 0.0, 0.4]
            } else {
                [0.3, 0.3, 0.3, 0.4]
            };
            Some(color)
        };
        if let Some(col) = region_style(organ_bits >> 9) {
            draw_part(win_w - 41.0, y_base, 194.0, 63.0, 19.0, 22.0, col);
        }
        if let Some(col) = region_style(organ_bits) {
            draw_part(x_base + 5.0, y_base + 20.0, 180.0, 85.0, 47.0, 39.0, col);
            draw_part(x_base + 14.0, y_base + 59.0, 189.0, 125.0, 29.0, 19.0, col);
        }
        if let Some(col) = region_style(organ_bits >> 3) {
            draw_part(x_base, y_base + 34.0, 158.0, 102.0, 12.0, 57.0, col);
            draw_part(x_base + 43.0, y_base + 34.0, 243.0, 102.0, 12.0, 57.0, col);
        }
        if let Some(col) = region_style(organ_bits >> 6) {
            draw_part(x_base + 8.0, y_base + 66.0, 170.0, 134.0, 19.0, 87.0, col);
            draw_part(x_base + 29.0, y_base + 66.0, 220.0, 134.0, 23.0, 87.0, col);
        }
    }
    if (organ_bits & 0x4000) != 0 {
        draw_part(21.0, win_h - 130.0, 21.0, 125.0, 18.0, 18.0, [0.8039, 0.1961, 0.0, 0.85]);
    }
}}

/// Domination control-point HUD indicator (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`).
pub(super) unsafe fn draw_domination_hud_point_icon(iface: GlTexture, x: f32, y: f32, color: [f32; 4]) { unsafe {
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    draw_tinted_textured_rect(
        iface,
        x,
        y,
        29.0,
        28.0,
        37.0 / tw,
        94.0 / th,
        66.0 / tw,
        122.0 / th,
        color,
    );
}}

pub(super) unsafe fn draw_solid_rect(x: f32, y: f32, w: f32, h: f32, r: f32, g: f32, b: f32, a: f32) { unsafe {
    glColor4f(r, g, b, a);
    glBegin(GL_QUADS);
    glVertex2f(x, y);
    glVertex2f(x + w, y);
    glVertex2f(x + w, y + h);
    glVertex2f(x, y + h);
    glEnd();
}}

pub(super) unsafe fn draw_bevel_box(x: f32, y: f32, w: f32, h: f32, fill: [f32; 4], sunken: bool) { unsafe {
    draw_solid_rect(x, y, w, h, fill[0], fill[1], fill[2], fill[3]);
    // Outer 1px black border
    draw_solid_rect(x, y, w, 1.0, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x, y + h - 1.0, w, 1.0, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x, y, 1.0, h, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x + w - 1.0, y, 1.0, h, 0.04, 0.05, 0.07, 0.95);
    let (tl, br) = if sunken {
        ([0.32, 0.34, 0.38, 0.92], [0.94, 0.95, 0.97, 0.92])
    } else {
        ([0.94, 0.95, 0.97, 0.92], [0.32, 0.34, 0.38, 0.92])
    };
    draw_solid_rect(x + 1.0, y + 1.0, (w - 2.0).max(0.0), 1.0, tl[0], tl[1], tl[2], tl[3]);
    draw_solid_rect(x + 1.0, y + 1.0, 1.0, (h - 2.0).max(0.0), tl[0], tl[1], tl[2], tl[3]);
    draw_solid_rect(x + 1.0, y + h - 2.0, (w - 2.0).max(0.0), 1.0, br[0], br[1], br[2], br[3]);
    draw_solid_rect(x + w - 2.0, y + 1.0, 1.0, (h - 2.0).max(0.0), br[0], br[1], br[2], br[3]);
}}

// 1003e510 binds WindowBackground separately from the desktop logo. Both
// use Sparks::Fire3, but the menu uses its own pale indexed palette.
pub(super) struct WindowBackground {
    fire: DeskFire,
    frame: Option<u32>,
    pub(super) texture: GlTexture,
}

impl WindowBackground {
    pub(super) fn load(textures: &Path, effectors: &Path) -> Option<Self> {
        let source = load_named_texture_source(textures, b"test/skygradient2_2", 32 << 20, 8 << 20).ok()?;
        let palette = source.indexed?.palette;
        let script = std::fs::read(effectors.join("RudyBear/Procedures4.ses")).ok()?;
        let fire = DeskFire::from_script(&script, palette).ok()?;
        let mut id = 0;
        unsafe {
            glGenTextures(1, &mut id);
            if id == 0 { return None; }
            glBindTexture(GL_TEXTURE_2D, id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        }
        Some(Self { fire, frame: None, texture: GlTexture { id, width: 128, height: 128 } })
    }

    pub(super) unsafe fn update(&mut self, time: f64) { unsafe {
        let frame = (time * 25.) as u32;
        if self.frame == Some(frame) { return; }
        let pixels = self.fire.advance(frame);
        glBindTexture(GL_TEXTURE_2D, self.texture.id);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
        self.frame = Some(frame);
    }}
}

pub(super) unsafe fn draw_og_window(x: f32, y: f32, w: f32, h: f32, title: &[u8], font: Option<&BitmapFont>, background: Option<&WindowBackground>) { unsafe {
    draw_bevel_box(x, y, w, h, [0.76, 0.78, 0.81, 0.88], false);
    if let Some(bg) = background {
        // 1003e810 / 1003b980 use identical source and destination sizes.
        let (bw, bh) = (w - 4., h - 23.);
        draw_textured_rect(bg.texture, x + 2., y + 21., bw, bh, 0., 0.,
            bw / bg.texture.width as f32, bh / bg.texture.height as f32, 1.);
    }
    draw_solid_rect(x + 2.0, y + 2.0, (w - 4.0).max(0.0), 18.0, 0.24, 0.28, 0.34, 0.92);
    if let Some(font) = font {
        draw_bitmap_text_colored(font, title, x + 6.0, y + 4.0, 1.0, 1.0, [0.95, 0.97, 1.0, 1.0]);
    }
}}

// 1003fc20 and 1003f780: focused text and a 1px strip share the sine
// alpha. Draw the strip over the native bevel fill so it remains visible.
unsafe fn draw_button_focus(x: f32, y: f32, w: f32, h: f32, pulse: Option<f32>) { unsafe {
    if let Some(alpha) = pulse {
        draw_solid_rect(x + 6., y + h - 5., (w - 12.).max(0.), 1., 1., 1., 1., alpha);
    }
}}

pub(super) unsafe fn draw_og_button(x: f32, y: f32, w: f32, h: f32, label: &[u8], pulse: Option<f32>, font: Option<&BitmapFont>) { unsafe {
    let fill = if pulse.is_some() { [0.88, 0.90, 0.94, 0.96] } else { [0.80, 0.82, 0.85, 0.92] };
    draw_bevel_box(x, y, w, h, fill, false);
    draw_button_focus(x, y, w, h, pulse);
    if let Some(font) = font {
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((w - tw) * 0.5).max(4.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.05, 0.05, 0.06, pulse.unwrap_or(1.)]);
    }
}}

pub(super) unsafe fn draw_desk_button(x: f32, y: f32, w: f32, h: f32, label: &[u8], active: bool, pulse: Option<f32>, font: Option<&BitmapFont>) { unsafe {
    let fill = if active || pulse.is_some() {
        [0.14, 0.20, 0.28, 0.84]
    } else {
        [0.05, 0.07, 0.11, 0.68]
    };
    draw_solid_rect(x, y, w, h, fill[0], fill[1], fill[2], fill[3]);
    draw_solid_rect(x, y, w, 1.0, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x, y + h - 1.0, w, 1.0, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x, y, 1.0, h, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x + w - 1.0, y, 1.0, h, 0.72, 0.76, 0.82, 0.85);
    if let Some(font) = font {
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((w - tw) * 0.5).max(4.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.92, 0.96, 1.0, pulse.unwrap_or(1.)]);
    }
}}

pub(super) unsafe fn draw_og_checkbox_state(x: f32, y: f32, checked: bool, enabled: bool, label: &[u8], pulse: Option<f32>, font: Option<&BitmapFont>) { unsafe {
    let box_fill = if enabled { [0.92, 0.93, 0.95, 0.95] } else { [0.76, 0.77, 0.79, 0.85] };
    let check_col = if enabled { [0.06, 0.07, 0.09, 1.0] } else { [0.46, 0.47, 0.49, 0.90] };
    let text_col = if enabled { [0.05, 0.05, 0.06, pulse.unwrap_or(1.)] } else { [0.45, 0.46, 0.48, 1.0] };
    draw_bevel_box(x, y + 2.0, 12.0, 12.0, box_fill, true);
    if checked {
        draw_solid_rect(x + 3.0, y + 5.0, 6.0, 6.0, check_col[0], check_col[1], check_col[2], check_col[3]);
    }
    if let Some(font) = font {
        draw_bitmap_text_colored(font, label, x + 18.0, y + 1.0, 1.0, 1.0, text_col);
    }
}}

pub(super) unsafe fn draw_og_checkbox(x: f32, y: f32, checked: bool, label: &[u8], font: Option<&BitmapFont>) { unsafe {
    draw_og_checkbox_state(x, y, checked, true, label, None, font);
}}

pub(super) unsafe fn draw_og_dropdown_button(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &[u8],
    open: bool,
    pulse: Option<f32>,
    font: Option<&BitmapFont>,
) { unsafe {
    let fill = if pulse.is_some() || open {
        [0.88, 0.90, 0.94, 0.96]
    } else {
        [0.80, 0.82, 0.85, 0.92]
    };
    draw_bevel_box(x, y, w, h, fill, open);
    // Small down/up arrow indicator on the right side
    let arrow_w = 18.0;
    draw_button_focus(x, y, w - arrow_w, h, pulse);
    let ax = x + w - arrow_w;
    draw_solid_rect(ax, y + 2.0, 1.0, (h - 4.0).max(0.0), 0.40, 0.42, 0.46, 0.80);
    let cx = ax + arrow_w * 0.5;
    let cy = y + h * 0.5;
    glColor4f(0.08, 0.09, 0.12, 0.95);
    glBegin(GL_TRIANGLES);
    if open {
        glVertex2f(cx, cy - 3.0);
        glVertex2f(cx + 4.0, cy + 3.0);
        glVertex2f(cx - 4.0, cy + 3.0);
    } else {
        glVertex2f(cx - 4.0, cy - 2.5);
        glVertex2f(cx + 4.0, cy - 2.5);
        glVertex2f(cx, cy + 3.5);
    }
    glEnd();
    if let Some(font) = font {
        let content_w = (w - arrow_w).max(0.0);
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((content_w - tw) * 0.5).max(6.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.05, 0.05, 0.06, pulse.unwrap_or(1.)]);
    }
}}

pub(super) unsafe fn draw_og_slider(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &[u8],
    value_label: &[u8],
    fraction: f32,
    track_offset_x: f32,
    track_w: f32,
    pulse: Option<f32>,
    font: Option<&BitmapFont>,
) { unsafe {
    let frac = fraction.clamp(0.0, 1.0);
    let bg = if pulse.is_some() {
        [0.84, 0.86, 0.90, 0.94]
    } else {
        [0.78, 0.80, 0.84, 0.90]
    };
    draw_bevel_box(x, y, w, h, bg, false);
    let track_x = x + track_offset_x;
    let track_y = y + (h - 8.0) * 0.5;
    draw_bevel_box(track_x, track_y, track_w, 8.0, [0.22, 0.24, 0.28, 0.95], true);
    let fill_w = ((track_w - 2.0) * frac).max(0.0);
    if fill_w > 0.0 {
        draw_solid_rect(track_x + 1.0, track_y + 1.0, fill_w, 6.0, 0.32, 0.48, 0.72, 0.95);
    }
    let thumb_w = DISPLAY_SLIDER_THUMB_W;
    let thumb_h = 16.0;
    let thumb_x = track_x + frac * track_w - thumb_w * 0.5;
    let thumb_y = y + (h - thumb_h) * 0.5;
    let thumb_fill = if let Some(alpha) = pulse {
        [0.92, 0.94, 0.98, alpha]
    } else {
        [0.82, 0.84, 0.88, 0.98]
    };
    draw_bevel_box(thumb_x, thumb_y, thumb_w, thumb_h, thumb_fill, false);
    if let Some(font) = font {
        let text_col = [0.05, 0.05, 0.06, 1.0];
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, x + 6.0, ty, 1.0, 1.0, text_col);
        let vw = measure_bitmap_text_width(font, value_label, 1.0);
        let vx = (x + w - 6.0 - vw).max(track_x + track_w + 4.0);
        draw_bitmap_text_colored(font, value_label, vx, ty, 1.0, 1.0, text_col);
    }
}}

pub(super) fn format_local_hhmmss() -> String {
    #[repr(C)]
    struct CTm {
        pub(super) tm_sec: c_int,
        pub(super) tm_min: c_int,
        pub(super) tm_hour: c_int,
        pub(super) _rest: [c_int; 6],
    }
    unsafe extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime(t: *const i64) -> *const CTm;
    }
    unsafe {
        let mut now: i64 = 0;
        time(&mut now);
        let tm = localtime(&now);
        if tm.is_null() {
            return "00:00:00".to_string();
        }
        format!("{:02}:{:02}:{:02}", (*tm).tm_hour, (*tm).tm_min, (*tm).tm_sec)
    }
}

const FONT_GLYPH_SPACING: f32 = 2.0;
const FONT_SPACE_ADVANCE: f32 = 4.0;

fn parse_font_color_escape(bytes: &[u8], scale: f32) -> Option<([f32; 4], usize)> {
    let end = bytes.iter().position(|&b| b == b'|')?;
    let s = std::str::from_utf8(&bytes[..end]).ok()?;
    let mut parts = s.split('/');
    let r: f32 = parts.next()?.trim().parse().ok()?;
    let g: f32 = parts.next()?.trim().parse().ok()?;
    let b: f32 = parts.next()?.trim().parse().ok()?;
    let a: f32 = parts.next()?.trim().parse().ok()?;
    Some((
        [
            (r * scale).clamp(0.0, 1.0),
            (g * scale).clamp(0.0, 1.0),
            (b * scale).clamp(0.0, 1.0),
            (a * scale).clamp(0.0, 1.0),
        ],
        end + 1,
    ))
}

fn skip_font_color_escape(bytes: &[u8]) -> usize {
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'|' {
            return idx + 1;
        }
        if b < 0x0b {
            return idx;
        }
    }
    bytes.len()
}

fn font_glyph_for_byte(font: &BitmapFont, ch: u8) -> Option<&FontGlyph32> {
    let idx = usize::from(ch.wrapping_sub(0x21));
    font.glyphs.get(idx).or_else(|| font.glyphs.first())
}

/// Pixel-accurate line wrapping matching `RendOGL.dll` `MeasureAndWrapFontText` (`0x20045550`).
pub(super) fn measure_and_wrap_font_text(font: &BitmapFont, text: &[u8], max_width: f32) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    if text.is_empty() {
        return lines;
    }
    let mut line_start = 0usize;
    let mut i = 0usize;
    let mut cur_x = 0.0f32;
    let mut last_space_idx: Option<usize> = None;

    while i < text.len() {
        let ch = text[i];
        if ch == b'\n' {
            lines.push(text[line_start..i].to_vec());
            i += 1;
            line_start = i;
            cur_x = 0.0;
            last_space_idx = None;
            continue;
        }
        if ch == b'\r' {
            i += 1;
            continue;
        }
        if ch == b'\\' && i + 1 < text.len() {
            let kind = text[i + 1];
            if kind == b't' {
                let mut j = i + 2;
                let mut tab_x = 0i32;
                while j < text.len() && text[j].is_ascii_digit() {
                    tab_x = tab_x.saturating_mul(10).saturating_add(i32::from(text[j] - b'0'));
                    j += 1;
                }
                if j < text.len() && text[j] == b'|' {
                    j += 1;
                }
                if tab_x > 0 {
                    cur_x = tab_x as f32;
                }
                i = j;
                continue;
            }
            if kind == b'b' || kind == b'c' {
                let consumed = skip_font_color_escape(&text[i + 2..]);
                i += 2 + consumed;
                continue;
            }
        }
        if ch == b' ' {
            last_space_idx = Some(i);
            cur_x += FONT_SPACE_ADVANCE;
            i += 1;
            continue;
        }
        let adv = font_glyph_for_byte(font, ch)
            .map(|g| g.width.max(0) as f32 + FONT_GLYPH_SPACING)
            .unwrap_or(FONT_SPACE_ADVANCE);
        let next_x = cur_x + adv;
        if next_x > max_width && i > line_start {
            if let Some(sp) = last_space_idx {
                lines.push(text[line_start..sp].to_vec());
                line_start = sp + 1;
                i = line_start;
            } else {
                lines.push(text[line_start..i].to_vec());
                line_start = i;
            }
            cur_x = 0.0;
            last_space_idx = None;
            continue;
        }
        cur_x = next_x;
        i += 1;
    }
    if line_start < text.len() {
        lines.push(text[line_start..].to_vec());
    }
    lines
}

pub(super) fn measure_bitmap_text_width(font: &BitmapFont, text: &[u8], scale_x: f32) -> f32 {
    let mut w = 0.0f32;
    let mut max_w = 0.0f32;
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i];
        if ch == b'\n' {
            max_w = max_w.max(w);
            w = 0.0;
            i += 1;
            continue;
        }
        if ch == b'\r' {
            i += 1;
            continue;
        }
        if ch == b'\\' && i + 1 < text.len() {
            let kind = text[i + 1];
            if kind == b't' {
                let mut j = i + 2;
                let mut tab_x = 0i32;
                while j < text.len() && text[j].is_ascii_digit() {
                    tab_x = tab_x.saturating_mul(10).saturating_add(i32::from(text[j] - b'0'));
                    j += 1;
                }
                if j < text.len() && text[j] == b'|' {
                    j += 1;
                }
                if tab_x > 0 {
                    w = tab_x as f32 * scale_x;
                }
                i = j;
                continue;
            }
            if kind == b'b' || kind == b'c' {
                i += 2 + skip_font_color_escape(&text[i + 2..]);
                continue;
            }
        }
        if ch == b' ' {
            w += FONT_SPACE_ADVANCE * scale_x;
            i += 1;
            continue;
        }
        if let Some(g) = font_glyph_for_byte(font, ch) {
            w += (g.width.max(0) as f32 + FONT_GLYPH_SPACING) * scale_x;
        } else {
            w += FONT_SPACE_ADVANCE * scale_x;
        }
        i += 1;
    }
    max_w.max(w)
}

pub(super) unsafe fn draw_bitmap_text(font: &BitmapFont, text: &[u8], x: f32, y: f32, scale_x: f32, scale_y: f32) { unsafe {
    draw_bitmap_text_colored(font, text, x, y, scale_x, scale_y, [0.92, 0.96, 1.0, 1.0]);
}}

pub(super) unsafe fn draw_bitmap_text_colored(
    font: &BitmapFont,
    text: &[u8],
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    color: [f32; 4],
) { unsafe {
    let origin_x = x.round();
    let mut x = origin_x;
    let y = y.round();
    let mut cur_color = color;
    let max_gx = font.glyphs.iter().map(|g| g.x + g.width).max().unwrap_or(0) as u32;
    let max_gy = font.glyphs.iter().map(|g| g.y + g.height).max().unwrap_or(0) as u32;
    let inv_w = 1.0 / if max_gx > font.texture.width { 256.0 } else { font.texture.width.max(1) as f32 };
    let inv_h = 1.0 / if max_gy > font.texture.height { 256.0 } else { font.texture.height.max(1) as f32 };
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, font.texture.id);
    glColor4f(cur_color[0], cur_color[1], cur_color[2], cur_color[3]);
    glBegin(GL_QUADS);
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i];
        if ch == b'\r' {
            i += 1;
            continue;
        }
        if ch == b'\\' && i + 1 < text.len() {
            let kind = text[i + 1];
            if kind == b'b' || kind == b'c' {
                let scale = if kind == b'b' { 1.0 / 255.0 } else { 1.0 / 7.0 };
                if let Some((new_col, consumed)) = parse_font_color_escape(&text[i + 2..], scale) {
                    cur_color = new_col;
                    glColor4f(cur_color[0], cur_color[1], cur_color[2], cur_color[3]);
                    i += 2 + consumed;
                    continue;
                }
                i += 2 + skip_font_color_escape(&text[i + 2..]);
                continue;
            }
            if kind == b't' {
                let mut j = i + 2;
                let mut tab_x = 0i32;
                while j < text.len() && text[j].is_ascii_digit() {
                    tab_x = tab_x.saturating_mul(10).saturating_add(i32::from(text[j] - b'0'));
                    j += 1;
                }
                if j < text.len() && text[j] == b'|' {
                    j += 1;
                }
                if tab_x > 0 {
                    x = origin_x + tab_x as f32 * scale_x;
                }
                i = j;
                continue;
            }
        }
        if ch == b' ' {
            x += FONT_SPACE_ADVANCE * scale_x;
            i += 1;
            continue;
        }
        let Some(g) = font_glyph_for_byte(font, ch) else {
            x += FONT_SPACE_ADVANCE * scale_x;
            i += 1;
            continue;
        };
        if g.width <= 0 || g.height <= 0 {
            x += (g.width.max(0) as f32 + FONT_GLYPH_SPACING) * scale_x;
            i += 1;
            continue;
        }
        let u0 = g.x as f32 * inv_w;
        let v0 = g.y as f32 * inv_h;
        let u1 = (g.x + g.width) as f32 * inv_w;
        let v1 = (g.y + g.height) as f32 * inv_h;
        let dw = g.width as f32 * scale_x;
        let dh = g.height as f32 * scale_y;
        glTexCoord2f(u0, v0);
        glVertex2f(x, y);
        glTexCoord2f(u1, v0);
        glVertex2f(x + dw, y);
        glTexCoord2f(u1, v1);
        glVertex2f(x + dw, y + dh);
        glTexCoord2f(u0, v1);
        glVertex2f(x, y + dh);
        x += dw + FONT_GLYPH_SPACING * scale_x;
        i += 1;
    }
    glEnd();
    glDisable(GL_TEXTURE_2D);
}}

pub(super) struct DeskLogo3D {
    pub(super) model: SmdModelData,
    pub(super) texture: GlTexture,
    pub(super) fire: Option<DeskFire>,
    pub(super) fire_texture_id: u32,
}

pub(super) fn default_fire_palette() -> [[u8; 4]; 256] {
    std::array::from_fn(|i| {
        let v = i as u8;
        if i < 64 {
            [v * 4, 0, 0, 255]
        } else if i < 128 {
            [255, ((i - 64) * 4).min(255) as u8, 0, 255]
        } else if i < 192 {
            [255, 255, ((i - 128) * 4).min(255) as u8, 255]
        } else {
            [255, 255, 255, 255]
        }
    })
}

pub(super) fn load_desk_logo_3d(
    models_dir: Option<&Path>,
    tex_dir: Option<&Path>,
    effectors_dir: Option<&Path>,
) -> Option<DeskLogo3D> {
    let bytes = std::fs::read(models_dir?.join("DeskLogo.smd")).ok()?;
    let model = SmdModelData::parse(&bytes).ok()?;
    let texture = upload_rgba_texture(tex_dir?, b"interface2/desklogo", false)?;
    let fire_palette = load_named_texture_source(
        tex_dir?,
        b"test/desk_logo",
        32 * 1024 * 1024,
        8 * 1024 * 1024,
    )
    .ok()
    .and_then(|src| src.indexed.map(|idx| idx.palette))
    .unwrap_or_else(default_fire_palette);
    let fire = effectors_dir
        .and_then(|d| std::fs::read(d.join("RudyBear/Procedures4.ses")).ok())
        .and_then(|script| DeskFire::from_script(&script, fire_palette).ok());
    let mut fire_texture_id = 0u32;
    if fire.is_some() {
        unsafe {
            glGenTextures(1, &mut fire_texture_id);
            if fire_texture_id != 0 {
                glBindTexture(GL_TEXTURE_2D, fire_texture_id);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
            }
        }
    }
    Some(DeskLogo3D {
        model,
        texture,
        fire,
        fire_texture_id,
    })
}

pub(super) fn fire_uv_for_face(
    v0: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
    tc: [[f32; 2]; 3],
    inv_span: f32,
) -> [[f32; 2]; 3] {
    let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
    let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let area_3d = 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let uv_area = 0.5
        * ((tc[1][0] - tc[0][0]) * (tc[2][1] - tc[0][1])
            - (tc[2][0] - tc[0][0]) * (tc[1][1] - tc[0][1]))
            .abs();
    let expected_uv_area = area_3d * inv_span * inv_span;
    if expected_uv_area > 0.0 && uv_area >= expected_uv_area * 0.2 {
        return tc;
    }
    let ax = n[0].abs();
    let ay = n[1].abs();
    let az = n[2].abs();
    let project = |v: [f32; 3]| -> [f32; 2] {
        if ax >= ay && ax >= az {
            [v[2] * inv_span, v[1] * inv_span]
        } else if ay >= ax && ay >= az {
            [v[0] * inv_span, v[2] * inv_span]
        } else {
            [v[0] * inv_span, v[1] * inv_span]
        }
    };
    [project(v0), project(v1), project(v2)]
}

pub(super) struct PlayerPreview3D {
    pub(super) model_name: Vec<u8>,
    pub(super) color: i32,
    pub(super) mesh: SmdModelData,
    pub(super) texture: Option<GlTexture>,
}

/// Resolves the actual 3D UV skin texture in `Player.stx` for a `(model, color)` pair,
/// translating `Menus.ses` 2D `Interface/*` effector names when needed.
pub(super) fn player_skin_texture_candidates(model: &[u8], color: i32, effector_tex: Option<&[u8]>) -> Vec<String> {
    let mut cands = Vec::new();
    let lower_model = String::from_utf8_lossy(model).to_ascii_lowercase();
    let mapped = match (lower_model.as_str(), color) {
        ("baster", 0) => Some("player/BasterSkin"),
        ("baster", 1) => Some("player/BasterBLUE"),
        ("baster", 2) => Some("player/BasterRED"),
        ("lr300", 0) => Some("player/roboDEFAULT"),
        ("lr300", 1) => Some("player/roboBLUE"),
        ("lr300", 2) => Some("player/roboRED"),
        ("cat", 0) => Some("player/GirlSkin2"),
        ("cat", 1) => Some("player/GirlBLUE"),
        ("cat", 2) => Some("player/GirlRED"),
        ("cat", 3) => Some("player/GirlSkin"),
        ("ron", 0) => Some("player/MakSkin"),
        ("ron", 1) => Some("player/MakBLUE"),
        ("ron", 2) => Some("player/MakRED"),
        ("ron", 3) => Some("player/MakSkin3"),
        ("fatman", 0) => Some("player/Fatman_default"),
        ("fatman", 1) => Some("player/Fatman_blue"),
        ("fatman", 2) => Some("player/Fatman_red"),
        ("fatman", 3) => Some("player/Fatman_green"),
        ("fatman", 4) => Some("player/Fatman_sand"),
        ("fatman", 5) => Some("player/Fatman_blood"),
        ("kc_301f", 0) => Some("player/KC_301F_default"),
        ("kc_301f", 1) => Some("player/KC_301F_blue"),
        ("kc_301f", 2) => Some("player/KC_301F_red"),
        ("paul", 0) => Some("player/paul_default"),
        ("paul", 1) => Some("player/paul_blue"),
        ("paul", 2) => Some("player/PAUL_RED"),
        ("rd_600m", 0) => Some("player/RD_600M_default"),
        ("rd_600m", 1) => Some("player/RD_600M_blue"),
        ("rd_600m", 2) => Some("player/RD_600M_red"),
        ("rock_ray", 0) => Some("player/Rock_Ray_default"),
        ("rock_ray", 1) => Some("player/Rock_Ray_blue"),
        ("rock_ray", 2) => Some("player/Rock_Ray_red"),
        _ => None,
    };
    if let Some(m) = mapped {
        cands.push(m.to_string());
    }
    if let Some(eff_tex) = effector_tex {
        let s = String::from_utf8_lossy(eff_tex);
        if let Some(stem) = s.strip_prefix("Interface/").or_else(|| s.strip_prefix("interface/")) {
            cands.push(format!("player/{stem}"));
        } else {
            cands.push(s.into_owned());
        }
    }
    cands
}

pub(super) fn load_player_preview_3d(
    data_dir: Option<&Path>,
    tex_dir: Option<&Path>,
    model: &[u8],
    color: i32,
    effector_name: Option<&[u8]>,
) -> Option<PlayerPreview3D> {
    let data = data_dir?;
    let safe_name = !model.is_empty() && model.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if !safe_name {
        return None;
    }
    let filename = format!("{}.smd", String::from_utf8_lossy(model));
    let model_path = find_path_ci(data, &["models", "players", &filename])?;
    let bytes = std::fs::read(model_path).ok()?;
    let mut mesh = SmdModelData::parse(&bytes).ok()?;
    mesh.prepare_rigid_player_preview();

    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(data).ok();
    let mut eff_tex: Option<Vec<u8>> = None;
    if let Some(idx) = scripts.as_ref() {
        let eff_candidates: Vec<String> = {
            let mut c = Vec::new();
            if let Some(eff) = effector_name && !eff.is_empty() {
                c.push(String::from_utf8_lossy(eff).into_owned());
            }
            let default_eff = String::from_utf8_lossy(&mesh.default_effector).into_owned();
            if !default_eff.is_empty() {
                c.push(default_eff);
            }
            c
        };
        for cand in &eff_candidates {
            if let Some(body) = idx.get(cand)
                && let Ok(parsed) = crate::renderer::formats::effector::parse_ui_effector_body(body)
                && let Some(tex_name) = parsed.texture_name
            {
                eff_tex = Some(tex_name);
                break;
            }
        }
    }
    let mut texture = None;
    if let Some(td) = tex_dir {
        for tex_name in player_skin_texture_candidates(model, color, eff_tex.as_deref()) {
            if let Some(t) = upload_rgba_texture(td, tex_name.as_bytes(), false) {
                texture = Some(t);
                break;
            }
        }
    }
    Some(PlayerPreview3D {
        model_name: model.to_vec(),
        color,
        mesh,
        texture,
    })
}

fn find_path_ci(base: &Path, parts: &[&str]) -> Option<std::path::PathBuf> {
    let mut cur = base.to_path_buf();
    for part in parts {
        let direct = cur.join(part);
        if direct.exists() {
            cur = direct;
            continue;
        }
        let mut found = None;
        for entry in std::fs::read_dir(&cur).ok()?.flatten() {
            if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part) {
                found = Some(entry.path());
                break;
            }
        }
        cur = found?;
    }
    Some(cur)
}

pub(super) unsafe fn draw_player_preview_3d(
    preview: &PlayerPreview3D,
    vp: (i32, i32, i32, i32),
    elapsed_s: f32,
) { unsafe {
    let (vx, vy, vw, vh) = vp;
    if vw <= 1 || vh <= 1 {
        return;
    }
    let (bmin, bmax) = (preview.mesh.bounds_min, preview.mesh.bounds_max);
    let cx = (bmin[0] + bmax[0]) * 0.5;
    let cy = (bmin[1] + bmax[1]) * 0.5;
    let cz = (bmin[2] + bmax[2]) * 0.5;
    let span_x = (bmax[0] - bmin[0]).abs();
    let span_y = (bmax[1] - bmin[1]).abs();
    let span_z = (bmax[2] - bmin[2]).abs();
    let height = span_z.max(1.0);
    let radius = span_x.max(span_y).max(height * 0.5).max(1.0);

    crate::frontend::gl_backend::flush();
    glViewport(vx, vy, vw, vh);
    glClear(GL_DEPTH_BUFFER_BIT);

    let aspect = (vw as f64) / (vh as f64);
    let near = 1.0f64;
    let top = near * 0.45;
    let right = top * aspect;
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glFrustum(-right, right, -top, top, near, f64::from(radius * 20.0));

    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    let dist = (height * 0.62 / 0.45).max(radius * 2.1);
    glTranslatef(0.0, 0.0, -dist);
    glRotatef(-90.0, 1.0, 0.0, 0.0);
    glRotatef(180.0 + elapsed_s * 35.0, 0.0, 0.0, 1.0);
    glTranslatef(-cx, -cy, -cz);

    glDisable(GL_BLEND);
    glEnable(GL_DEPTH_TEST);
    glDepthFunc(GL_LEQUAL);
    glColor4f(1.0, 1.0, 1.0, 1.0);

    if let Some(tex) = preview.texture {
        glEnable(GL_TEXTURE_2D);
        glBindTexture(GL_TEXTURE_2D, tex.id);
    } else {
        glDisable(GL_TEXTURE_2D);
    }

    glBegin(GL_TRIANGLES);
    for &(vi, ti) in &preview.mesh.faces {
        for corner in 0..3 {
            if let Some(tc) = preview.mesh.texcoords.get(usize::from(ti[corner])) {
                glTexCoord2f(tc[0], tc[1]);
            }
            if let Some(v) = preview.mesh.vertices.get(usize::from(vi[corner])) {
                glVertex3f(v[0], v[1], v[2]);
            }
        }
    }
    glEnd();

    glDisable(GL_TEXTURE_2D);
    glDepthFunc(GL_LESS);
    glDisable(GL_DEPTH_TEST);
    crate::frontend::gl_backend::flush();
}}

pub(super) unsafe fn draw_desk_logo_3d(logo: &mut DeskLogo3D, win_w: i32, win_h: i32, elapsed_s: f32) { unsafe {
    let (bmin, bmax) = (logo.model.bounds_min, logo.model.bounds_max);
    let cx = (bmin[0] + bmax[0]) * 0.5;
    let cy = (bmin[1] + bmax[1]) * 0.5;
    let cz = (bmin[2] + bmax[2]) * 0.5;
    let half_w = (bmax[0] - bmin[0]) * 0.5;
    let half_h = (bmax[1] - bmin[1]) * 0.5;
    let half_d = (bmax[2] - bmin[2]) * 0.5;
    let extent = half_w.max(half_h).max(half_d).max(1.0);


    let aspect = (win_w.max(1) as f64) / (win_h.max(1) as f64);
    let near = 0.5f64;
    let top = near * 0.55;
    let right = top * aspect;
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glFrustum(-right, right, -top, top, near, 500.0);

    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    glTranslatef(0.0, -extent * 0.08, -extent * 2.15);
    glRotatef(elapsed_s * 45.0, 0.0, 1.0, 0.0);
    glRotatef(180.0, 0.0, 0.0, 1.0);
    glTranslatef(-cx, -cy, -cz);

    glDisable(GL_BLEND);
    glEnable(GL_DEPTH_TEST);
    glDepthFunc(GL_LEQUAL);
    glEnable(GL_TEXTURE_2D);
    glColor4f(1.0, 1.0, 1.0, 1.0);

    if let Some(fire) = &mut logo.fire {
        if logo.fire_texture_id != 0 {
            let target_frame = (elapsed_s * 25.0) as u32;
            let pixels = fire.advance(target_frame);
            glBindTexture(GL_TEXTURE_2D, logo.fire_texture_id);
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA as c_int,
                128,
                128,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                pixels.as_ptr().cast(),
            );
            let inv_span = 0.5 / extent;
            glBegin(GL_TRIANGLES);
            for &(vi, ti) in &logo.model.faces {
                let v0 = logo.model.vertices[vi[0] as usize];
                let v1 = logo.model.vertices[vi[1] as usize];
                let v2 = logo.model.vertices[vi[2] as usize];
                let tc0 = logo.model.texcoords[ti[0] as usize];
                let tc1 = logo.model.texcoords[ti[1] as usize];
                let tc2 = logo.model.texcoords[ti[2] as usize];
                let fire_tcs = fire_uv_for_face(v0, v1, v2, [tc0, tc1, tc2], inv_span);
                let verts = [v0, v1, v2];
                for k in 0..3 {
                    glTexCoord2f(fire_tcs[k][0] * 4.0, fire_tcs[k][1] * 4.0);
                    glVertex3f(verts[k][0], verts[k][1], verts[k][2]);
                }
            }
            glEnd();
        }
    }

    glEnable(GL_BLEND);
    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    glBindTexture(GL_TEXTURE_2D, logo.texture.id);
    glBegin(GL_TRIANGLES);
    for &(vi, ti) in &logo.model.faces {
        for k in 0..3 {
            let v = logo.model.vertices[vi[k] as usize];
            let tc = logo.model.texcoords[ti[k] as usize];
            glTexCoord2f(tc[0], tc[1]);
            glVertex3f(v[0], v[1], v[2]);
        }
    }
    glEnd();
    glDepthFunc(GL_LESS);
    glDisable(GL_TEXTURE_2D);
    glDisable(GL_DEPTH_TEST);
}}

const GL_RGB: u32 = 0x1907;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_RENDERBUFFER: u32 = 0x8D41;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_DEPTH_STENCIL_ATTACHMENT: u32 = 0x821A;
const GL_DEPTH24_STENCIL8: u32 = 0x88F0;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;

type GlCreateShaderFn = unsafe extern "system" fn(u32) -> u32;
type GlShaderSourceFn = unsafe extern "system" fn(u32, c_int, *const *const std::ffi::c_char, *const c_int);
type GlCompileShaderFn = unsafe extern "system" fn(u32);
type GlGetShaderivFn = unsafe extern "system" fn(u32, u32, *mut c_int);
type GlDeleteShaderFn = unsafe extern "system" fn(u32);
type GlCreateProgramFn = unsafe extern "system" fn() -> u32;
type GlAttachShaderFn = unsafe extern "system" fn(u32, u32);
type GlLinkProgramFn = unsafe extern "system" fn(u32);
type GlGetProgramivFn = unsafe extern "system" fn(u32, u32, *mut c_int);
type GlUseProgramFn = unsafe extern "system" fn(u32);
type GlDeleteProgramFn = unsafe extern "system" fn(u32);
type GlGetUniformLocationFn = unsafe extern "system" fn(u32, *const std::ffi::c_char) -> c_int;
type GlUniform1iFn = unsafe extern "system" fn(c_int, c_int);
type GlUniform1fFn = unsafe extern "system" fn(c_int, f32);

type GlGenFramebuffersFn = unsafe extern "system" fn(c_int, *mut u32);
type GlDeleteFramebuffersFn = unsafe extern "system" fn(c_int, *const u32);
type GlBindFramebufferFn = unsafe extern "system" fn(u32, u32);
type GlFramebufferTexture2DFn = unsafe extern "system" fn(u32, u32, u32, u32, c_int);
type GlGenRenderbuffersFn = unsafe extern "system" fn(c_int, *mut u32);
type GlDeleteRenderbuffersFn = unsafe extern "system" fn(c_int, *const u32);
type GlBindRenderbufferFn = unsafe extern "system" fn(u32, u32);
type GlRenderbufferStorageFn = unsafe extern "system" fn(u32, u32, c_int, c_int);
type GlFramebufferRenderbufferFn = unsafe extern "system" fn(u32, u32, u32, u32);
type GlCheckFramebufferStatusFn = unsafe extern "system" fn(u32) -> u32;

struct GammaShaderProcs {
    use_program: GlUseProgramFn,
    delete_program: GlDeleteProgramFn,
    uniform_1i: GlUniform1iFn,
    uniform_1f: GlUniform1fFn,
}

struct FboProcs {
    gen_framebuffers: GlGenFramebuffersFn,
    delete_framebuffers: GlDeleteFramebuffersFn,
    bind_framebuffer: GlBindFramebufferFn,
    framebuffer_texture_2d: GlFramebufferTexture2DFn,
    gen_renderbuffers: GlGenRenderbuffersFn,
    delete_renderbuffers: GlDeleteRenderbuffersFn,
    bind_renderbuffer: GlBindRenderbufferFn,
    renderbuffer_storage: GlRenderbufferStorageFn,
    framebuffer_renderbuffer: GlFramebufferRenderbufferFn,
    check_framebuffer_status: GlCheckFramebufferStatusFn,
}

#[derive(Default)]
pub(super) struct GammaPostProcess {
    attempted: bool,
    fbo_attempted: bool,
    modern_ready: bool,
    program: u32,
    tex_id: u32,
    tex_w: i32,
    tex_h: i32,
    fbo: u32,
    rbo: u32,
    fbo_w: i32,
    fbo_h: i32,
    fbo_ready: bool,
    tex_loc: c_int,
    inv_gamma_loc: c_int,
    procs: Option<GammaShaderProcs>,
    fbo_procs: Option<FboProcs>,
}

unsafe fn gl_proc<T>(name: &[u8]) -> Option<T> {
    let ptr = unsafe { SDL_GL_GetProcAddress(name.as_ptr().cast()) };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&ptr) })
    }
}

impl GammaPostProcess {
    unsafe fn ensure_init(&mut self) -> bool {
        if self.modern_ready || self.procs.is_some() {
            return true;
        }
        if self.attempted {
            return false;
        }
        self.attempted = true;

        if crate::frontend::gl_backend::is_modern() {
            let mut tex_id = 0u32;
            unsafe {
                glGenTextures(1, &mut tex_id);
                glBindTexture(GL_TEXTURE_2D, tex_id);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            }
            if tex_id == 0 {
                return false;
            }
            self.tex_id = tex_id;
            self.modern_ready = true;
            return true;
        }

        let (
            Some(create_shader),
            Some(shader_source),
            Some(compile_shader),
            Some(get_shaderiv),
            Some(delete_shader),
            Some(create_program),
            Some(attach_shader),
            Some(link_program),
            Some(get_programiv),
            Some(use_program),
            Some(delete_program),
            Some(get_uniform_location),
            Some(uniform_1i),
            Some(uniform_1f),
        ) = (unsafe {
            (
                gl_proc::<GlCreateShaderFn>(b"glCreateShader\0"),
                gl_proc::<GlShaderSourceFn>(b"glShaderSource\0"),
                gl_proc::<GlCompileShaderFn>(b"glCompileShader\0"),
                gl_proc::<GlGetShaderivFn>(b"glGetShaderiv\0"),
                gl_proc::<GlDeleteShaderFn>(b"glDeleteShader\0"),
                gl_proc::<GlCreateProgramFn>(b"glCreateProgram\0"),
                gl_proc::<GlAttachShaderFn>(b"glAttachShader\0"),
                gl_proc::<GlLinkProgramFn>(b"glLinkProgram\0"),
                gl_proc::<GlGetProgramivFn>(b"glGetProgramiv\0"),
                gl_proc::<GlUseProgramFn>(b"glUseProgram\0"),
                gl_proc::<GlDeleteProgramFn>(b"glDeleteProgram\0"),
                gl_proc::<GlGetUniformLocationFn>(b"glGetUniformLocation\0"),
                gl_proc::<GlUniform1iFn>(b"glUniform1i\0"),
                gl_proc::<GlUniform1fFn>(b"glUniform1f\0"),
            )
        }) else {
            return false;
        };

        let src = b"#version 110\n\
            uniform sampler2D tex;\n\
            uniform float inv_gamma;\n\
            void main() {\n\
                vec4 c = texture2D(tex, gl_TexCoord[0].xy);\n\
                gl_FragColor = vec4(pow(max(c.rgb, vec3(0.0)), vec3(inv_gamma)), 1.0);\n\
            }\0";

        let fs = unsafe { create_shader(GL_FRAGMENT_SHADER) };
        if fs == 0 {
            return false;
        }
        let ptr = src.as_ptr().cast::<std::ffi::c_char>();
        unsafe {
            shader_source(fs, 1, &ptr, std::ptr::null());
            compile_shader(fs);
        }
        let mut ok = 0;
        unsafe { get_shaderiv(fs, GL_COMPILE_STATUS, &mut ok) };
        if ok == 0 {
            unsafe { delete_shader(fs) };
            return false;
        }

        let prog = unsafe { create_program() };
        if prog == 0 {
            unsafe { delete_shader(fs) };
            return false;
        }
        unsafe {
            attach_shader(prog, fs);
            link_program(prog);
            delete_shader(fs);
            get_programiv(prog, GL_LINK_STATUS, &mut ok);
        }
        if ok == 0 {
            unsafe { delete_program(prog) };
            return false;
        }

        let tex_loc = unsafe { get_uniform_location(prog, c"tex".as_ptr()) };
        let inv_gamma_loc = unsafe { get_uniform_location(prog, c"inv_gamma".as_ptr()) };
        if tex_loc < 0 || inv_gamma_loc < 0 {
            unsafe { delete_program(prog) };
            return false;
        }

        let mut tex_id = 0u32;
        unsafe {
            glGenTextures(1, &mut tex_id);
            glBindTexture(GL_TEXTURE_2D, tex_id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        }

        self.program = prog;
        self.tex_id = tex_id;
        self.tex_loc = tex_loc;
        self.inv_gamma_loc = inv_gamma_loc;
        self.procs = Some(GammaShaderProcs { use_program, delete_program, uniform_1i, uniform_1f });
        true
    }

    unsafe fn ensure_fbo(&mut self, vp_w: i32, vp_h: i32) -> bool {
        if !unsafe { self.ensure_init() } {
            return false;
        }
        if !self.fbo_attempted {
            self.fbo_attempted = true;
            #[cfg(target_os = "emscripten")]
            {
                unsafe extern "system" {
                    fn glGenFramebuffers(n: c_int, framebuffers: *mut u32);
                    fn glDeleteFramebuffers(n: c_int, framebuffers: *const u32);
                    fn glBindFramebuffer(target: u32, framebuffer: u32);
                    fn glFramebufferTexture2D(
                        target: u32,
                        attachment: u32,
                        textarget: u32,
                        texture: u32,
                        level: c_int,
                    );
                    fn glGenRenderbuffers(n: c_int, renderbuffers: *mut u32);
                    fn glDeleteRenderbuffers(n: c_int, renderbuffers: *const u32);
                    fn glBindRenderbuffer(target: u32, renderbuffer: u32);
                    fn glRenderbufferStorage(
                        target: u32,
                        internalformat: u32,
                        width: c_int,
                        height: c_int,
                    );
                    fn glFramebufferRenderbuffer(
                        target: u32,
                        attachment: u32,
                        renderbuffertarget: u32,
                        renderbuffer: u32,
                    );
                    fn glCheckFramebufferStatus(target: u32) -> u32;
                }
                self.fbo_procs = Some(FboProcs {
                    gen_framebuffers: glGenFramebuffers,
                    delete_framebuffers: glDeleteFramebuffers,
                    bind_framebuffer: glBindFramebuffer,
                    framebuffer_texture_2d: glFramebufferTexture2D,
                    gen_renderbuffers: glGenRenderbuffers,
                    delete_renderbuffers: glDeleteRenderbuffers,
                    bind_renderbuffer: glBindRenderbuffer,
                    renderbuffer_storage: glRenderbufferStorage,
                    framebuffer_renderbuffer: glFramebufferRenderbuffer,
                    check_framebuffer_status: glCheckFramebufferStatus,
                });
            }
            #[cfg(not(target_os = "emscripten"))]
            if let (
                Some(gen_framebuffers),
                Some(delete_framebuffers),
                Some(bind_framebuffer),
                Some(framebuffer_texture_2d),
                Some(gen_renderbuffers),
                Some(delete_renderbuffers),
                Some(bind_renderbuffer),
                Some(renderbuffer_storage),
                Some(framebuffer_renderbuffer),
                Some(check_framebuffer_status),
            ) = unsafe {
                (
                    gl_proc::<GlGenFramebuffersFn>(b"glGenFramebuffers\0"),
                    gl_proc::<GlDeleteFramebuffersFn>(b"glDeleteFramebuffers\0"),
                    gl_proc::<GlBindFramebufferFn>(b"glBindFramebuffer\0"),
                    gl_proc::<GlFramebufferTexture2DFn>(b"glFramebufferTexture2D\0"),
                    gl_proc::<GlGenRenderbuffersFn>(b"glGenRenderbuffers\0"),
                    gl_proc::<GlDeleteRenderbuffersFn>(b"glDeleteRenderbuffers\0"),
                    gl_proc::<GlBindRenderbufferFn>(b"glBindRenderbuffer\0"),
                    gl_proc::<GlRenderbufferStorageFn>(b"glRenderbufferStorage\0"),
                    gl_proc::<GlFramebufferRenderbufferFn>(b"glFramebufferRenderbuffer\0"),
                    gl_proc::<GlCheckFramebufferStatusFn>(b"glCheckFramebufferStatus\0"),
                )
            } {
                self.fbo_procs = Some(FboProcs {
                    gen_framebuffers,
                    delete_framebuffers,
                    bind_framebuffer,
                    framebuffer_texture_2d,
                    gen_renderbuffers,
                    delete_renderbuffers,
                    bind_renderbuffer,
                    renderbuffer_storage,
                    framebuffer_renderbuffer,
                    check_framebuffer_status,
                });
            }
        }
        let Some(ref fp) = self.fbo_procs else { return false };
        if vp_w <= 0 || vp_h <= 0 {
            return false;
        }
        if self.fbo_ready && self.fbo_w == vp_w && self.fbo_h == vp_h {
            return true;
        }
        let (fbo_internal_fmt, fbo_pixel_fmt) = if crate::frontend::gl_backend::is_modern() {
            (GL_RGBA8, GL_RGBA)
        } else {
            (GL_RGB8, GL_RGB)
        };
        unsafe {
            if self.fbo == 0 {
                (fp.gen_framebuffers)(1, &mut self.fbo);
            }
            if self.rbo == 0 {
                (fp.gen_renderbuffers)(1, &mut self.rbo);
            }
            glBindTexture(GL_TEXTURE_2D, self.tex_id);
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                fbo_internal_fmt,
                vp_w,
                vp_h,
                0,
                fbo_pixel_fmt,
                GL_UNSIGNED_BYTE,
                std::ptr::null(),
            );
            self.tex_w = vp_w;
            self.tex_h = vp_h;
            (fp.bind_renderbuffer)(GL_RENDERBUFFER, self.rbo);
            (fp.renderbuffer_storage)(GL_RENDERBUFFER, GL_DEPTH24_STENCIL8, vp_w, vp_h);
            (fp.bind_framebuffer)(GL_FRAMEBUFFER, self.fbo);
            (fp.framebuffer_texture_2d)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, self.tex_id, 0);
            (fp.framebuffer_renderbuffer)(GL_FRAMEBUFFER, GL_DEPTH_STENCIL_ATTACHMENT, GL_RENDERBUFFER, self.rbo);
            let status = (fp.check_framebuffer_status)(GL_FRAMEBUFFER);
            (fp.bind_framebuffer)(GL_FRAMEBUFFER, 0);
            (fp.bind_renderbuffer)(GL_RENDERBUFFER, 0);
            self.fbo_w = vp_w;
            self.fbo_h = vp_h;
            self.fbo_ready = status == GL_FRAMEBUFFER_COMPLETE;
            self.fbo_ready
        }
    }

    /// Bind the offscreen FBO so the 3D scene renders directly into `self.tex_id`,
    /// avoiding a synchronous per-frame `glCopyTexSubImage2D` from the backbuffer.
    pub(super) unsafe fn begin_scene(&mut self, vp: (i32, i32, i32, i32)) -> bool {
        let (_, _, vp_w, vp_h) = vp;
        if !unsafe { self.ensure_fbo(vp_w, vp_h) } {
            return false;
        }
        crate::frontend::gl_backend::flush();
        let Some(ref fp) = self.fbo_procs else { return false };
        unsafe {
            (fp.bind_framebuffer)(GL_FRAMEBUFFER, self.fbo);
            glViewport(0, 0, vp_w, vp_h);
        }
        true
    }

    /// Unbind the FBO and draw the scene texture onto the default framebuffer with
    /// `pow(rgb, 1.0 / gamma)` (call with 2D ortho projection already configured).
    pub(super) unsafe fn end_scene_and_apply(&mut self, vp: (i32, i32, i32, i32), w: f32, h: f32, gamma: f32) {
        let (vp_x, vp_y, vp_w, vp_h) = vp;
        crate::frontend::gl_backend::flush();
        if let Some(ref fp) = self.fbo_procs {
            unsafe {
                (fp.bind_framebuffer)(GL_FRAMEBUFFER, 0);
                glViewport(vp_x, vp_y, vp_w, vp_h);
            }
        }
        unsafe { self.draw_gamma_quad(w, h, gamma) };
    }

    unsafe fn draw_gamma_quad(&self, w: f32, h: f32, gamma: f32) {
        if crate::frontend::gl_backend::is_modern() {
            if !self.modern_ready {
                return;
            }
            unsafe {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, self.tex_id);
                glDisable(GL_BLEND);
                crate::frontend::gl_backend::set_gamma_override(1.0 / gamma);

                glColor4f(1.0, 1.0, 1.0, 1.0);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 1.0);
                glVertex2f(0.0, 0.0);
                glTexCoord2f(1.0, 1.0);
                glVertex2f(w, 0.0);
                glTexCoord2f(1.0, 0.0);
                glVertex2f(w, h);
                glTexCoord2f(0.0, 0.0);
                glVertex2f(0.0, h);
                glEnd();

                crate::frontend::gl_backend::set_gamma_override(1.0);
                glEnable(GL_BLEND);
                glDisable(GL_TEXTURE_2D);
            }
            return;
        }
        let Some(ref procs) = self.procs else { return };
        unsafe {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, self.tex_id);
            glDisable(GL_BLEND);
            (procs.use_program)(self.program);
            (procs.uniform_1i)(self.tex_loc, 0);
            (procs.uniform_1f)(self.inv_gamma_loc, 1.0 / gamma);

            glColor4f(1.0, 1.0, 1.0, 1.0);
            glBegin(GL_QUADS);
            glTexCoord2f(0.0, 1.0);
            glVertex2f(0.0, 0.0);
            glTexCoord2f(1.0, 1.0);
            glVertex2f(w, 0.0);
            glTexCoord2f(1.0, 0.0);
            glVertex2f(w, h);
            glTexCoord2f(0.0, 0.0);
            glVertex2f(0.0, h);
            glEnd();

            (procs.use_program)(0);
            glEnable(GL_BLEND);
            glDisable(GL_TEXTURE_2D);
        }
    }

    /// Copy the current 3D viewport and redraw it with `pow(rgb, 1.0 / gamma)`
    /// to match `RendOGL`'s `UpdateRendererGammaTables` curve (fallback when FBO unavailable).
    pub(super) unsafe fn apply(&mut self, vp: (i32, i32, i32, i32), w: f32, h: f32, gamma: f32) -> bool {
        if !unsafe { self.ensure_init() } {
            return false;
        }
        let (vp_x, vp_y, vp_w, vp_h) = vp;
        if vp_w <= 0 || vp_h <= 0 {
            return false;
        }

        let copy_fmt = if crate::frontend::gl_backend::is_modern() { GL_RGBA8 } else { GL_RGB8 };
        unsafe {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, self.tex_id);
            if self.tex_w != vp_w || self.tex_h != vp_h {
                glCopyTexImage2D(GL_TEXTURE_2D, 0, copy_fmt, vp_x, vp_y, vp_w, vp_h, 0);
                self.tex_w = vp_w;
                self.tex_h = vp_h;
            } else {
                glCopyTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, vp_x, vp_y, vp_w, vp_h);
            }
            self.draw_gamma_quad(w, h, gamma);
        }
        true
    }

    pub(super) unsafe fn destroy(&mut self) {
        self.modern_ready = false;
        if let Some(fp) = self.fbo_procs.take() {
            if self.fbo != 0 {
                unsafe { (fp.delete_framebuffers)(1, &self.fbo) };
                self.fbo = 0;
            }
            if self.rbo != 0 {
                unsafe { (fp.delete_renderbuffers)(1, &self.rbo) };
                self.rbo = 0;
            }
        }
        self.fbo_ready = false;
        if let Some(procs) = self.procs.take() {
            if self.program != 0 {
                unsafe { (procs.delete_program)(self.program) };
                self.program = 0;
            }
        }
        if self.tex_id != 0 {
            unsafe { glDeleteTextures(1, &self.tex_id) };
            self.tex_id = 0;
        }
    }
}
