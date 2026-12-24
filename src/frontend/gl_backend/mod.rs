//! Unified OpenGL backend: Legacy OpenGL 1.1 passthrough and Modern OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 shim.

pub(crate) mod math;
pub(crate) mod modern;
pub(crate) mod raw;
pub(crate) mod shaders;

use std::cell::RefCell;
use std::ffi::{c_int, c_void, CStr};

use modern::ModernGlState;

pub const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
pub const GL_DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
pub const GL_STENCIL_BUFFER_BIT: u32 = 0x0400;
pub const GL_POINTS: u32 = 0x0000;
pub const GL_LINES: u32 = 0x0001;
pub const GL_LINE_LOOP: u32 = 0x0002;
pub const GL_LINE_STRIP: u32 = 0x0003;
pub const GL_TRIANGLES: u32 = 0x0004;
pub const GL_TRIANGLE_STRIP: u32 = 0x0005;
pub const GL_TRIANGLE_FAN: u32 = 0x0006;
pub const GL_QUADS: u32 = 0x0007;
pub const GL_POLYGON: u32 = 0x0009;
pub const GL_POINT_SMOOTH: u32 = 0x0B10;
pub const GL_LINE_SMOOTH: u32 = 0x0B20;
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_TEXTURE_GEN_S: u32 = 0x0C60;
pub const GL_TEXTURE_GEN_T: u32 = 0x0C61;
pub const GL_S: u32 = 0x2000;
pub const GL_T: u32 = 0x2001;
pub const GL_TEXTURE_GEN_MODE: u32 = 0x2500;
pub const GL_SPHERE_MAP: i32 = 0x2402;
pub const GL_DEPTH_TEST: u32 = 0x0B71;
#[allow(dead_code)]
pub const GL_NEVER: u32 = 0x0200;
pub const GL_LESS: u32 = 0x0201;
pub const GL_EQUAL: u32 = 0x0202;
pub const GL_LEQUAL: u32 = 0x0203;
#[allow(dead_code)]
pub const GL_GREATER: u32 = 0x0204;
pub const GL_NOTEQUAL: u32 = 0x0205;
pub const GL_GEQUAL: u32 = 0x0206;
pub const GL_ALWAYS: u32 = 0x0207;
pub const GL_ALPHA_TEST: u32 = 0x0BC0;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_ZERO: u32 = 0;
pub const GL_ONE: u32 = 1;
pub const GL_TEXTURE_ENV: u32 = 0x2300;
pub const GL_TEXTURE_ENV_MODE: u32 = 0x2200;
pub const GL_MODULATE: i32 = 0x2100;
pub const GL_COMBINE: i32 = 0x8570;
pub const GL_COMBINE_RGB: u32 = 0x8571;
pub const GL_INTERPOLATE: i32 = 0x8575;
pub const GL_SOURCE0_RGB: u32 = 0x8580;
pub const GL_SOURCE1_RGB: u32 = 0x8581;
pub const GL_SOURCE2_RGB: u32 = 0x8582;
pub const GL_OPERAND0_RGB: u32 = 0x8590;
pub const GL_OPERAND1_RGB: u32 = 0x8591;
pub const GL_OPERAND2_RGB: u32 = 0x8592;
pub const GL_TEXTURE: i32 = 0x1702;
pub const GL_PRIMARY_COLOR: i32 = 0x8577;
pub const GL_SRC_COLOR: u32 = 0x0300;
pub const GL_ONE_MINUS_SRC_COLOR: u32 = 0x0301;
pub const GL_SRC_ALPHA: u32 = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const GL_DST_COLOR: u32 = 0x0306;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_RGB8: c_int = 0x8051;
pub const GL_RGBA8: c_int = 0x8058;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub const GL_CLAMP_TO_EDGE: i32 = 0x812F;
pub const GL_REPEAT: i32 = 0x2901;
pub const GL_NEAREST: i32 = 0x2600;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_MODELVIEW: u32 = 0x1700;
pub const GL_MODELVIEW_MATRIX: u32 = 0x0BA6;
pub const GL_PROJECTION: u32 = 0x1701;
pub const GL_PROJECTION_MATRIX: u32 = 0x0BA7;
pub const GL_VIEWPORT: u32 = 0x0BA2;
pub const GL_DEPTH_COMPONENT: u32 = 0x1902;
pub const GL_FLOAT: u32 = 0x1406;
pub const GL_STENCIL_TEST: u32 = 0x0B90;
pub const GL_KEEP: u32 = 0x1E00;
pub const GL_INCR: u32 = 0x1E02;
pub const GL_DECR: u32 = 0x1E03;
pub const GL_CULL_FACE: u32 = 0x0B44;
pub const GL_FRONT: u32 = 0x0404;
pub const GL_BACK: u32 = 0x0405;
pub const GL_POLYGON_OFFSET_FILL: u32 = 0x8037;
pub const GL_CLIP_PLANE0: u32 = 0x3000;
pub const GL_EXTENSIONS: u32 = 0x1F03;
pub const GL_NUM_EXTENSIONS: u32 = 0x821D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlBackendKind {
    Legacy,
    Modern,
}

impl GlBackendKind {
    pub fn default_for_platform() -> Self {
        #[cfg(any(target_os = "emscripten", target_os = "macos"))]
        {
            Self::Modern
        }
        #[cfg(not(any(target_os = "emscripten", target_os = "macos")))]
        {
            Self::Legacy
        }
    }

    pub fn parse_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "modern" | "gl3" | "gl33" | "core" | "gles3" | "webgl2" | "1" => Some(Self::Modern),
            "legacy" | "gl11" | "compat" | "0" => Some(Self::Legacy),
            _ => None,
        }
    }

    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::Legacy => "gl11",
            Self::Modern => "gl33",
        }
    }
}

enum ActiveBackend {
    Legacy,
    Modern(Box<ModernGlState>),
}

#[derive(Clone, Copy)]
struct LegacyMultitexture {
    active: unsafe extern "system" fn(u32),
    coord: unsafe extern "system" fn(u32, f32, f32),
}

thread_local! {
    static LEGACY_MULTI: std::cell::Cell<Option<LegacyMultitexture>> = const { std::cell::Cell::new(None) };
    static ACTIVE_BACKEND: RefCell<ActiveBackend> = const { RefCell::new(ActiveBackend::Legacy) };
}

/// Resolves which backend should be requested for SDL3 GL context creation.
/// Precedence: `SHINE_GL_BACKEND` env var > saved `DisplaySettings` > platform default
/// (always `Modern` on Emscripten).
pub fn requested_backend_with_setting(saved: GlBackendKind) -> GlBackendKind {
    #[cfg(target_os = "emscripten")]
    {
        let _ = saved;
        return GlBackendKind::Modern;
    }
    #[cfg(not(target_os = "emscripten"))]
    {
        if let Ok(val) = std::env::var("SHINE_GL_BACKEND")
            && let Some(kind) = GlBackendKind::parse_config(&val)
        {
            return kind;
        }
        saved
    }
}

pub fn active_backend() -> GlBackendKind {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow() {
        ActiveBackend::Legacy => GlBackendKind::Legacy,
        ActiveBackend::Modern(_) => GlBackendKind::Modern,
    })
}

pub fn is_modern() -> bool {
    active_backend() == GlBackendKind::Modern
}

/// Initializes the active GL backend immediately after `SDL_GL_CreateContext`.
pub unsafe fn init<F>(kind: GlBackendKind, mut get_proc: F) -> Result<(), String>
where
    F: FnMut(&[u8]) -> *mut c_void,
{
    let ver = unsafe {
        let p = raw::glGetString(0x1F02); // GL_VERSION
        if p.is_null() {
            "<null>".to_string()
        } else {
            CStr::from_ptr(p.cast()).to_string_lossy().into_owned()
        }
    };
    let rend = unsafe {
        let p = raw::glGetString(0x1F01); // GL_RENDERER
        if p.is_null() {
            "<null>".to_string()
        } else {
            CStr::from_ptr(p.cast()).to_string_lossy().into_owned()
        }
    };
    crate::frontend::log_line(&format!(
        "Shine: GL backend={kind:?} version='{ver}' renderer='{rend}'"
    ));

    match kind {
        GlBackendKind::Legacy => {
            let active = get_proc(b"glActiveTexture\0");
            let coord = get_proc(b"glMultiTexCoord2f\0");
            LEGACY_MULTI.set((!active.is_null() && !coord.is_null()).then(|| unsafe {
                LegacyMultitexture {
                    active: std::mem::transmute::<*mut c_void, unsafe extern "system" fn(u32)>(active),
                    coord: std::mem::transmute::<*mut c_void, unsafe extern "system" fn(u32, f32, f32)>(coord),
                }
            }));
            ACTIVE_BACKEND.with(|cell| {
                *cell.borrow_mut() = ActiveBackend::Legacy;
            });
            Ok(())
        }
        GlBackendKind::Modern => {
            LEGACY_MULTI.set(None);
            let state = unsafe { ModernGlState::init(get_proc) }?;
            ACTIVE_BACKEND.with(|cell| {
                *cell.borrow_mut() = ActiveBackend::Modern(Box::new(state));
            });
            Ok(())
        }
    }
}

/// Releases shim GPU objects before `SDL_GL_DestroyContext`.
pub unsafe fn shutdown() {
    LEGACY_MULTI.set(None);
    ACTIVE_BACKEND.with(|cell| {
        let prev = std::mem::replace(&mut *cell.borrow_mut(), ActiveBackend::Legacy);
        if let ActiveBackend::Modern(mut state) = prev {
            unsafe { state.destroy() };
        }
    });
}

/// Executes all queued deferred draws/state changes on the GPU.
/// Must be called before buffer swaps (`SDL_GL_SwapWindow`) or raw FBO switches.
pub fn flush() {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut state) = *cell.borrow_mut() {
            unsafe { state.execute_queue(false) };
        }
    });
}

/// Executes all queued draws and marks a frame boundary for optional `SHINE_GL_STATS=1` logging.
pub fn flush_frame() {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut state) = *cell.borrow_mut() {
            unsafe { state.execute_queue(true) };
        }
    });
}

/// Binds a secondary lightmap texture on unit 1 for single-pass diffuse*lightmap rendering
/// in Modern mode (`0` disables the secondary lightmap sampler). No-op in Legacy mode.
pub fn set_lightmap_texture(texture: u32) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut state) = *cell.borrow_mut() {
            state.set_lightmap_texture(texture);
        }
    });
}

/// RendOGL 20080c80 mode 5: detail * mask + primary * (1 - mask).
/// Legacy uses unit 1's INTERPOLATE with unit 0's unmodified detail RGB.
pub unsafe fn set_detail_mask(texture: u32) -> bool {
    const UNIT0: u32 = 0x84c0;
    const UNIT1: u32 = 0x84c1;
    const PREVIOUS: i32 = 0x8578;
    const REPLACE: i32 = 0x1e01;
    unsafe {
        if is_modern() {
            set_lightmap_texture(texture);
            glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, if texture == 0 { GL_MODULATE } else { GL_COMBINE });
            if texture != 0 {
                glTexEnvi(GL_TEXTURE_ENV, GL_COMBINE_RGB, GL_INTERPOLATE);
            }
        } else {
            let Some(multi) = LEGACY_MULTI.get() else { return false };
            glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, if texture == 0 { GL_MODULATE } else { REPLACE });
            (multi.active)(UNIT1);
            if texture == 0 {
                glDisable(GL_TEXTURE_2D);
                glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
            } else {
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, texture);
                glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_COMBINE);
                glTexEnvi(GL_TEXTURE_ENV, GL_COMBINE_RGB, GL_INTERPOLATE);
                glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE0_RGB, PREVIOUS);
                glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE1_RGB, GL_PRIMARY_COLOR);
                glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE2_RGB, GL_TEXTURE);
                glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND0_RGB, GL_SRC_COLOR as i32);
                glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND1_RGB, GL_SRC_COLOR as i32);
                glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND2_RGB, GL_SRC_COLOR as i32);
            }
            (multi.active)(UNIT0);
        }
    }
    true
}

#[inline]
pub unsafe fn detail_mask_uv(s: f32, t: f32) {
    if let Some(multi) = LEGACY_MULTI.get() {
        unsafe { (multi.coord)(0x84c1, s, t) };
    } else {
        glTexCoord2fLightmap(s, t);
    }
}

/// Sets the secondary lightmap UV coordinate for the next `glVertex*` in Modern mode.
/// No-op in Legacy mode.
#[inline]
#[allow(non_snake_case)]
pub fn glTexCoord2fLightmap(s_coord: f32, t_coord: f32) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut state) = *cell.borrow_mut() {
            state.texcoord2f_lm(s_coord, t_coord);
        }
    });
}

/// Notifies the backend of an uploaded mip level (used by compressed texture uploads).
pub fn note_texture_level(tex_id: u32, level: c_int, width: c_int, height: c_int) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut state) = *cell.borrow_mut() {
            state.note_texture_level(tex_id, level, width, height);
        }
    });
}

/// Sets the gamma exponent override (`1.0 / gamma`) for the modern shim shader during
/// `GammaPostProcess` fullscreen quad drawing. Reset to `1.0` immediately afterward.
pub fn set_gamma_override(inv_gamma: f32) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut state) = *cell.borrow_mut() {
            state.set_gamma_override(inv_gamma);
        }
    });
}

/// Checks whether an OpenGL/WebGL extension is supported by the active context.
/// Handles GL 1.1 `glGetString(GL_EXTENSIONS)`, GL 3.3 Core `glGetStringi`, and WebGL aliases.
pub unsafe fn has_extension(name: &str) -> bool {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow() {
        ActiveBackend::Modern(ref state) => unsafe { state.has_extension(name) },
        ActiveBackend::Legacy => {
            let ext_ptr = unsafe { raw::glGetString(GL_EXTENSIONS) };
            if ext_ptr.is_null() {
                return false;
            }
            let exts = unsafe { CStr::from_ptr(ext_ptr.cast()) }.to_string_lossy();
            exts.split_whitespace().any(|ext| extension_matches(ext, name))
        }
    })
}

pub(crate) fn extension_matches(actual: &str, requested: &str) -> bool {
    if actual == requested {
        return true;
    }
    match requested {
        "GL_EXT_texture_compression_s3tc" => {
            matches!(actual, "WEBGL_compressed_texture_s3tc" | "EXT_texture_compression_s3tc")
        }
        "GL_EXT_texture_filter_anisotropic" => actual == "EXT_texture_filter_anisotropic",
        _ => false,
    }
}

// ============================================================================
// Dispatched OpenGL Entry Points
// ============================================================================

#[allow(non_snake_case)]
pub unsafe fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_viewport(x, y, width, height),
        ActiveBackend::Legacy => unsafe { raw::glViewport(x, y, width, height) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32) {
    unsafe { raw::glClearColor(red, green, blue, alpha) };
}

#[allow(non_snake_case)]
pub unsafe fn glClear(mask: u32) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
        }
    });
    unsafe { raw::glClear(mask) };
}

#[allow(non_snake_case)]
pub unsafe fn glClearStencil(s: c_int) {
    unsafe { raw::glClearStencil(s) };
}

#[allow(non_snake_case)]
pub unsafe fn glGenTextures(n: c_int, textures: *mut u32) {
    unsafe { raw::glGenTextures(n, textures) };
}

#[allow(non_snake_case)]
pub unsafe fn glDeleteTextures(n: c_int, textures: *const u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => unsafe { s.delete_textures(n, textures) },
        ActiveBackend::Legacy => unsafe { raw::glDeleteTextures(n, textures) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glBindTexture(target: u32, texture: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.bind_texture(target, texture),
        ActiveBackend::Legacy => unsafe { raw::glBindTexture(target, texture) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glTexParameteri(target: u32, pname: u32, param: c_int) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
        }
    });
    unsafe { raw::glTexParameteri(target, pname, param) };
}

#[allow(non_snake_case)]
pub unsafe fn glTexParameterf(target: u32, pname: u32, param: f32) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
        }
    });
    unsafe { raw::glTexParameterf(target, pname, param) };
}

#[allow(non_snake_case, dead_code)]
pub unsafe fn glGetString(name: u32) -> *const u8 {
    unsafe { raw::glGetString(name) }
}

#[allow(non_snake_case)]
pub unsafe fn glTexImage2D(
    target: u32,
    level: c_int,
    internalformat: c_int,
    width: c_int,
    height: c_int,
    border: c_int,
    format: u32,
    r#type: u32,
    pixels: *const c_void,
) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
            s.note_bound_texture_level(target, level, width, height);
        }
    });
    unsafe { raw::glTexImage2D(target, level, internalformat, width, height, border, format, r#type, pixels) };
}

#[allow(non_snake_case)]
pub unsafe fn glTexSubImage2D(
    target: u32,
    level: c_int,
    xoffset: c_int,
    yoffset: c_int,
    width: c_int,
    height: c_int,
    format: u32,
    r#type: u32,
    pixels: *const c_void,
) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
        }
    });
    unsafe { raw::glTexSubImage2D(target, level, xoffset, yoffset, width, height, format, r#type, pixels) };
}

#[allow(non_snake_case)]
pub unsafe fn glCopyTexImage2D(
    target: u32,
    level: c_int,
    internalformat: c_int,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    border: c_int,
) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
        }
    });
    unsafe { raw::glCopyTexImage2D(target, level, internalformat, x, y, width, height, border) };
}

#[allow(non_snake_case)]
pub unsafe fn glCopyTexSubImage2D(
    target: u32,
    level: c_int,
    xoffset: c_int,
    yoffset: c_int,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
        }
    });
    unsafe { raw::glCopyTexSubImage2D(target, level, xoffset, yoffset, x, y, width, height) };
}

#[allow(non_snake_case)]
pub unsafe fn glEnable(cap: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_cap(cap, true),
        ActiveBackend::Legacy => unsafe { raw::glEnable(cap) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glDisable(cap: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_cap(cap, false),
        ActiveBackend::Legacy => unsafe { raw::glDisable(cap) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glDepthFunc(func: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_depth_func(func),
        ActiveBackend::Legacy => unsafe { raw::glDepthFunc(func) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glDepthMask(flag: u8) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_depth_mask(flag),
        ActiveBackend::Legacy => unsafe { raw::glDepthMask(flag) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glPolygonOffset(factor: f32, units: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_polygon_offset(factor, units),
        ActiveBackend::Legacy => unsafe { raw::glPolygonOffset(factor, units) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glColorMask(red: u8, green: u8, blue: u8, alpha: u8) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_color_mask(red, green, blue, alpha),
        ActiveBackend::Legacy => unsafe { raw::glColorMask(red, green, blue, alpha) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glStencilFunc(func: u32, r#ref: c_int, mask: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_stencil_func(func, r#ref, mask),
        ActiveBackend::Legacy => unsafe { raw::glStencilFunc(func, r#ref, mask) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glStencilOp(fail: u32, zfail: u32, zpass: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_stencil_op(fail, zfail, zpass),
        ActiveBackend::Legacy => unsafe { raw::glStencilOp(fail, zfail, zpass) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glStencilMask(mask: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_stencil_mask(mask),
        ActiveBackend::Legacy => unsafe { raw::glStencilMask(mask) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glCullFace(mode: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_cull_face(mode),
        ActiveBackend::Legacy => unsafe { raw::glCullFace(mode) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glFrontFace(mode: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_front_face(mode),
        ActiveBackend::Legacy => unsafe { raw::glFrontFace(mode) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glBlendFunc(sfactor: u32, dfactor: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_blend_func(sfactor, dfactor),
        ActiveBackend::Legacy => unsafe { raw::glBlendFunc(sfactor, dfactor) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glGetFloatv(pname: u32, params: *mut f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow() {
        ActiveBackend::Modern(ref s) => unsafe { s.get_floatv(pname, params) },
        ActiveBackend::Legacy => unsafe { raw::glGetFloatv(pname, params) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glGetIntegerv(pname: u32, params: *mut c_int) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow() {
        ActiveBackend::Modern(ref s) => unsafe { s.get_integerv(pname, params) },
        ActiveBackend::Legacy => unsafe { raw::glGetIntegerv(pname, params) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glReadPixels(
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    format: u32,
    r#type: u32,
    pixels: *mut c_void,
) {
    ACTIVE_BACKEND.with(|cell| {
        if let ActiveBackend::Modern(ref mut s) = *cell.borrow_mut() {
            unsafe { s.execute_queue(false) };
        }
    });
    unsafe { raw::glReadPixels(x, y, width, height, format, r#type, pixels) };
}

#[allow(non_snake_case)]
pub unsafe fn glLineWidth(width: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_line_width(width),
        ActiveBackend::Legacy => unsafe { raw::glLineWidth(width) },
    });
}

#[allow(non_snake_case)]
pub unsafe fn glGetTexLevelParameteriv(target: u32, level: c_int, pname: u32, params: *mut c_int) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow() {
        ActiveBackend::Modern(ref s) => unsafe {
            s.get_tex_level_parameteriv(target, level, pname, params);
        },
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glGetTexLevelParameteriv(target, level, pname, params);
            }
            #[cfg(target_os = "emscripten")]
            if !params.is_null() {
                unsafe { *params = 0 };
            }
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glTexEnvi(target: u32, pname: u32, param: c_int) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => {
            let _ = target;
            s.set_tex_env_i(pname, param);
        }
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glTexEnvi(target, pname, param);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (target, pname, param);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glTexGeni(coord: u32, pname: u32, param: c_int) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(_) => {
            // Only GL_SPHERE_MAP is used; active state is controlled via glEnable(GL_TEXTURE_GEN_S/T).
            let _ = (coord, pname, param);
        }
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glTexGeni(coord, pname, param);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (coord, pname, param);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glClipPlane(plane: u32, equation: *const f64) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => unsafe { s.set_clip_plane(plane, equation) },
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glClipPlane(plane, equation);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (plane, equation);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glAlphaFunc(func: u32, reference: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_alpha_func(func, reference),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glAlphaFunc(func, reference);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (func, reference);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glMatrixMode(mode: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.matrix_mode(mode),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glMatrixMode(mode);
            }
            #[cfg(target_os = "emscripten")]
            let _ = mode;
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glLoadIdentity() {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.load_identity(),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glLoadIdentity();
            }
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.ortho(left, right, bottom, top, near_val, far_val),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glOrtho(left, right, bottom, top, near_val, far_val);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (left, right, bottom, top, near_val, far_val);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glFrustum(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.frustum(left, right, bottom, top, near_val, far_val),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glFrustum(left, right, bottom, top, near_val, far_val);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (left, right, bottom, top, near_val, far_val);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glTranslatef(x: f32, y: f32, z: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.translate(x, y, z),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glTranslatef(x, y, z);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (x, y, z);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glRotatef(angle: f32, x: f32, y: f32, z: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.rotate(angle, x, y, z),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glRotatef(angle, x, y, z);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (angle, x, y, z);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glMultMatrixf(matrix: *const f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => unsafe { s.mult_matrix_f(matrix) },
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glMultMatrixf(matrix);
            }
            #[cfg(target_os = "emscripten")]
            let _ = matrix;
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glPushMatrix() {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.push_matrix(),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glPushMatrix();
            }
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glPopMatrix() {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.pop_matrix(),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glPopMatrix();
            }
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glBegin(mode: u32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.begin(mode),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glBegin(mode);
            }
            #[cfg(target_os = "emscripten")]
            let _ = mode;
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glEnd() {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.end(),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glEnd();
            }
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glTexCoord2f(s_coord: f32, t_coord: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.texcoord2f(s_coord, t_coord),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glTexCoord2f(s_coord, t_coord);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (s_coord, t_coord);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glVertex2f(x: f32, y: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.vertex3f(x, y, 0.0),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glVertex2f(x, y);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (x, y);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glVertex3f(x: f32, y: f32, z: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.vertex3f(x, y, z),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glVertex3f(x, y, z);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (x, y, z);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glNormal3f(x: f32, y: f32, z: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.normal3f(x, y, z),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glNormal3f(x, y, z);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (x, y, z);
        }
    });
}

#[allow(non_snake_case)]
pub unsafe fn glColor4f(red: f32, green: f32, blue: f32, alpha: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.color4f(red, green, blue, alpha),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glColor4f(red, green, blue, alpha);
            }
            #[cfg(target_os = "emscripten")]
            let _ = (red, green, blue, alpha);
        }
    });
}

#[allow(non_snake_case)]
#[allow(dead_code)]
pub unsafe fn glGetError() -> u32 {
    unsafe { raw::glGetError() }
}

#[allow(non_snake_case)]
pub unsafe fn glPointSize(size: f32) {
    ACTIVE_BACKEND.with(|cell| match *cell.borrow_mut() {
        ActiveBackend::Modern(ref mut s) => s.set_point_size(size),
        ActiveBackend::Legacy => {
            #[cfg(not(target_os = "emscripten"))]
            unsafe {
                raw::glPointSize(size);
            }
            #[cfg(target_os = "emscripten")]
            let _ = size;
        }
    });
}
