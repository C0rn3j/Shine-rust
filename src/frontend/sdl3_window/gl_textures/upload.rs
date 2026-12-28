//! Texture upload, resampling, compression, and PNG loading helpers.

use std::ffi::{c_int, c_void};
use std::path::{Path, PathBuf};
use crate::renderer::formats::resource::{
    decode_png_archived_texture, load_named_texture_source_from_dirs,
};
use super::super::ffi::*;
use super::super::settings::*;

#[derive(Clone, Copy)]
pub(in crate::frontend::sdl3_window) struct TextureUploadOptions {
    pub(in crate::frontend::sdl3_window) half_resolution: bool,
    pub(in crate::frontend::sdl3_window) generate_mipmaps: bool,
    pub(in crate::frontend::sdl3_window) simple_mipmaps: bool,
    pub(in crate::frontend::sdl3_window) compressed: bool,
}

pub(in crate::frontend::sdl3_window) fn downsample_rgba_2x2(pixels: &[[u8; 4]], width: u32, height: u32) -> (Vec<[u8; 4]>, u32, u32) {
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

pub(in crate::frontend::sdl3_window) fn downsample_rgba_3x3_weighted(pixels: &[[u8; 4]], width: u32, height: u32) -> (Vec<[u8; 4]>, u32, u32) {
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

pub(in crate::frontend::sdl3_window) type GlCompressedTexImage2DFn = unsafe extern "system" fn(
    target: u32,
    level: c_int,
    internalformat: c_int,
    width: c_int,
    height: c_int,
    border: c_int,
    image_size: c_int,
    data: *const c_void,
);

pub(in crate::frontend::sdl3_window) unsafe fn compressed_tex_image_2d_fn() -> Option<GlCompressedTexImage2DFn> {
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

pub(in crate::frontend::sdl3_window) fn upload_rgba_texture(textures_dir: &Path, name: &[u8], repeat: bool) -> Option<GlTexture> {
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

pub(in crate::frontend::sdl3_window) fn upload_rgba_texture_with_options(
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

pub(in crate::frontend::sdl3_window) fn upload_rgba_texture_from_dirs(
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

pub(in crate::frontend::sdl3_window) fn reupload_rgba_texture_with_options(
    id: u32,
    textures_dir: &Path,
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    reupload_rgba_texture_from_dirs(id, &[textures_dir.to_path_buf()], name, repeat, opts)
}

pub(in crate::frontend::sdl3_window) fn reupload_rgba_texture_from_dirs(
    id: u32,
    textures_dirs: &[PathBuf],
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    upload_rgba_texture_to_id(Some(id), textures_dirs, name, repeat, opts)
}

pub(in crate::frontend::sdl3_window) fn try_upload_rgba_texture_with_options(
    textures_dir: &Path,
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    try_upload_rgba_texture_from_dirs(&[textures_dir.to_path_buf()], name, repeat, opts)
}

pub(in crate::frontend::sdl3_window) fn try_upload_rgba_texture_from_dirs(
    textures_dirs: &[PathBuf],
    name: &[u8],
    repeat: bool,
    opts: TextureUploadOptions,
) -> Result<GlTexture, String> {
    upload_rgba_texture_to_id(None, textures_dirs, name, repeat, opts)
}

/// Load a standalone PNG image file (such as a custom map `preview.png`) as a
/// non-repeating RGBA GL texture.
pub(in crate::frontend::sdl3_window) fn upload_png_file_texture(path: &Path) -> Option<GlTexture> {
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
    let (mut pixels, mut w, mut h) = if repeat && name.starts_with(b"iweapon/si_")
        && tex.compressed.is_none() && tex.width.max(tex.height) <= 4096
    {
        // The simple-item atlas includes 96x96 ammo and health images.
        // Choose the power-of-two upload size before building the mip chain.
        let side = (tex.width.max(tex.height).next_power_of_two() >> usize::from(opts.half_resolution)).max(1);
        (resize_square(&tex.pixels, tex.width as usize, tex.height as usize, side as usize), side, side)
    } else if !detail_mask && opts.half_resolution && repeat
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
