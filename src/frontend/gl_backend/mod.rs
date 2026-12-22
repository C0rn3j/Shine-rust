//! Unified OpenGL backend: Legacy OpenGL 1.1 passthrough and Modern OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 shim.

pub(crate) mod math;
pub(crate) mod raw;

use std::ffi::{c_int, c_void, CStr};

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
pub const GL_NEVER: u32 = 0x0200;
pub const GL_LESS: u32 = 0x0201;
pub const GL_EQUAL: u32 = 0x0202;
pub const GL_LEQUAL: u32 = 0x0203;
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
pub const GL_TEXTURE_ENV_COLOR: u32 = 0x2201;
pub const GL_MODULATE: i32 = 0x2100;
pub const GL_COMBINE: i32 = 0x8570;
pub const GL_COMBINE_RGB: u32 = 0x8571;
pub const GL_DOT3_RGB: i32 = 0x86AE;
pub const GL_INTERPOLATE: i32 = 0x8575;
pub const GL_SOURCE0_RGB: u32 = 0x8580;
pub const GL_SOURCE1_RGB: u32 = 0x8581;
pub const GL_SOURCE2_RGB: u32 = 0x8582;
pub const GL_OPERAND0_RGB: u32 = 0x8590;
pub const GL_OPERAND1_RGB: u32 = 0x8591;
pub const GL_OPERAND2_RGB: u32 = 0x8592;
pub const GL_TEXTURE: i32 = 0x1702;
pub const GL_CONSTANT: i32 = 0x8576;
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

/// Resolves which backend should be used for window/context creation.
#[allow(dead_code)]
pub fn requested_backend() -> GlBackendKind {
    #[cfg(target_os = "emscripten")]
    {
        return GlBackendKind::Modern;
    }
    #[cfg(not(target_os = "emscripten"))]
    {
        if let Ok(val) = std::env::var("SHINE_GL_BACKEND") {
            match val.trim().to_ascii_lowercase().as_str() {
                "modern" | "gl3" | "gl33" | "core" | "gles3" | "webgl2" => {
                    return GlBackendKind::Modern;
                }
                "legacy" | "gl11" | "compat" => return GlBackendKind::Legacy,
                _ => {}
            }
        }
        #[cfg(target_os = "macos")]
        {
            GlBackendKind::Modern
        }
        #[cfg(not(target_os = "macos"))]
        {
            GlBackendKind::Legacy
        }
    }
}

/// Checks whether an OpenGL/WebGL extension is supported by the active context.
/// Handles both legacy `glGetString(GL_EXTENSIONS)` and WebGL aliases.
pub unsafe fn has_extension(name: &str) -> bool {
    let ext_ptr = unsafe { raw::glGetString(GL_EXTENSIONS) };
    if ext_ptr.is_null() {
        return false;
    }
    let exts = unsafe { CStr::from_ptr(ext_ptr.cast()) }.to_string_lossy();
    exts.split_whitespace().any(|ext| extension_matches(ext, name))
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

// Legacy passthrough wrappers (Milestone 3 adds Modern dispatch here).

#[allow(non_snake_case)]
pub unsafe fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int) {
    unsafe { raw::glViewport(x, y, width, height) };
}

#[allow(non_snake_case)]
pub unsafe fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32) {
    unsafe { raw::glClearColor(red, green, blue, alpha) };
}

#[allow(non_snake_case)]
pub unsafe fn glClear(mask: u32) {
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
    unsafe { raw::glDeleteTextures(n, textures) };
}

#[allow(non_snake_case)]
pub unsafe fn glBindTexture(target: u32, texture: u32) {
    unsafe { raw::glBindTexture(target, texture) };
}

#[allow(non_snake_case)]
pub unsafe fn glTexParameteri(target: u32, pname: u32, param: c_int) {
    unsafe { raw::glTexParameteri(target, pname, param) };
}

#[allow(non_snake_case)]
pub unsafe fn glTexParameterf(target: u32, pname: u32, param: f32) {
    unsafe { raw::glTexParameterf(target, pname, param) };
}

#[allow(non_snake_case)]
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
    unsafe { raw::glCopyTexSubImage2D(target, level, xoffset, yoffset, x, y, width, height) };
}

#[allow(non_snake_case)]
pub unsafe fn glEnable(cap: u32) {
    unsafe { raw::glEnable(cap) };
}

#[allow(non_snake_case)]
pub unsafe fn glDisable(cap: u32) {
    unsafe { raw::glDisable(cap) };
}

#[allow(non_snake_case)]
pub unsafe fn glDepthFunc(func: u32) {
    unsafe { raw::glDepthFunc(func) };
}

#[allow(non_snake_case)]
pub unsafe fn glDepthMask(flag: u8) {
    unsafe { raw::glDepthMask(flag) };
}

#[allow(non_snake_case)]
pub unsafe fn glPolygonOffset(factor: f32, units: f32) {
    unsafe { raw::glPolygonOffset(factor, units) };
}

#[allow(non_snake_case)]
pub unsafe fn glColorMask(red: u8, green: u8, blue: u8, alpha: u8) {
    unsafe { raw::glColorMask(red, green, blue, alpha) };
}

#[allow(non_snake_case)]
pub unsafe fn glStencilFunc(func: u32, r#ref: c_int, mask: u32) {
    unsafe { raw::glStencilFunc(func, r#ref, mask) };
}

#[allow(non_snake_case)]
pub unsafe fn glStencilOp(fail: u32, zfail: u32, zpass: u32) {
    unsafe { raw::glStencilOp(fail, zfail, zpass) };
}

#[allow(non_snake_case)]
pub unsafe fn glStencilMask(mask: u32) {
    unsafe { raw::glStencilMask(mask) };
}

#[allow(non_snake_case)]
pub unsafe fn glCullFace(mode: u32) {
    unsafe { raw::glCullFace(mode) };
}

#[allow(non_snake_case)]
pub unsafe fn glFrontFace(mode: u32) {
    unsafe { raw::glFrontFace(mode) };
}

#[allow(non_snake_case)]
pub unsafe fn glBlendFunc(sfactor: u32, dfactor: u32) {
    unsafe { raw::glBlendFunc(sfactor, dfactor) };
}

#[allow(non_snake_case)]
pub unsafe fn glGetFloatv(pname: u32, params: *mut f32) {
    unsafe { raw::glGetFloatv(pname, params) };
}

#[allow(non_snake_case)]
pub unsafe fn glGetIntegerv(pname: u32, params: *mut c_int) {
    unsafe { raw::glGetIntegerv(pname, params) };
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
    unsafe { raw::glReadPixels(x, y, width, height, format, r#type, pixels) };
}

#[allow(non_snake_case)]
pub unsafe fn glLineWidth(width: f32) {
    unsafe { raw::glLineWidth(width) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glGetTexLevelParameteriv(target: u32, level: c_int, pname: u32, params: *mut c_int) {
    unsafe { raw::glGetTexLevelParameteriv(target, level, pname, params) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glTexEnvi(target: u32, pname: u32, param: c_int) {
    unsafe { raw::glTexEnvi(target, pname, param) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glTexEnvfv(target: u32, pname: u32, params: *const f32) {
    unsafe { raw::glTexEnvfv(target, pname, params) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glTexGeni(coord: u32, pname: u32, param: c_int) {
    unsafe { raw::glTexGeni(coord, pname, param) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glClipPlane(plane: u32, equation: *const f64) {
    unsafe { raw::glClipPlane(plane, equation) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glAlphaFunc(func: u32, reference: f32) {
    unsafe { raw::glAlphaFunc(func, reference) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glMatrixMode(mode: u32) {
    unsafe { raw::glMatrixMode(mode) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glLoadIdentity() {
    unsafe { raw::glLoadIdentity() };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64) {
    unsafe { raw::glOrtho(left, right, bottom, top, near_val, far_val) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glFrustum(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64) {
    unsafe { raw::glFrustum(left, right, bottom, top, near_val, far_val) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glTranslatef(x: f32, y: f32, z: f32) {
    unsafe { raw::glTranslatef(x, y, z) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glRotatef(angle: f32, x: f32, y: f32, z: f32) {
    unsafe { raw::glRotatef(angle, x, y, z) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glMultMatrixf(matrix: *const f32) {
    unsafe { raw::glMultMatrixf(matrix) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glPushMatrix() {
    unsafe { raw::glPushMatrix() };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glPopMatrix() {
    unsafe { raw::glPopMatrix() };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glBegin(mode: u32) {
    unsafe { raw::glBegin(mode) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glEnd() {
    unsafe { raw::glEnd() };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glTexCoord2f(s: f32, t: f32) {
    unsafe { raw::glTexCoord2f(s, t) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glVertex2f(x: f32, y: f32) {
    unsafe { raw::glVertex2f(x, y) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glVertex3f(x: f32, y: f32, z: f32) {
    unsafe { raw::glVertex3f(x, y, z) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glNormal3f(x: f32, y: f32, z: f32) {
    unsafe { raw::glNormal3f(x, y, z) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glColor4f(red: f32, green: f32, blue: f32, alpha: f32) {
    unsafe { raw::glColor4f(red, green, blue, alpha) };
}

#[cfg(not(target_os = "emscripten"))]
#[allow(non_snake_case)]
pub unsafe fn glPointSize(size: f32) {
    unsafe { raw::glPointSize(size) };
}
