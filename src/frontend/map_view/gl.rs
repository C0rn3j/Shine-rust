use std::ffi::c_void;
use std::os::raw::c_int;

pub(super) const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
pub(super) const GL_DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
pub(super) const GL_POINTS: u32 = 0x0000;
pub(super) const GL_LINES: u32 = 0x0001;
pub(super) const GL_TRIANGLES: u32 = 0x0004;
pub(super) const GL_QUADS: u32 = 0x0007;
pub(super) const GL_POINT_SMOOTH: u32 = 0x0B10;
pub(super) const GL_LINE_SMOOTH: u32 = 0x0B20;
pub(super) const GL_TEXTURE_2D: u32 = 0x0DE1;
#[cfg(not(target_os = "emscripten"))]
pub(super) const GL_TEXTURE_GEN_S: u32 = 0x0C60;
#[cfg(not(target_os = "emscripten"))]
pub(super) const GL_TEXTURE_GEN_T: u32 = 0x0C61;
#[cfg(not(target_os = "emscripten"))]
pub(super) const GL_S: u32 = 0x2000;
#[cfg(not(target_os = "emscripten"))]
pub(super) const GL_T: u32 = 0x2001;
#[cfg(not(target_os = "emscripten"))]
pub(super) const GL_TEXTURE_GEN_MODE: u32 = 0x2500;
#[cfg(not(target_os = "emscripten"))]
pub(super) const GL_SPHERE_MAP: i32 = 0x2402;
pub(super) const GL_DEPTH_TEST: u32 = 0x0B71;
pub(super) const GL_LEQUAL: u32 = 0x0203;
pub(super) const GL_EQUAL: u32 = 0x0202;
pub(super) const GL_GEQUAL: u32 = 0x0206;
pub(super) const GL_ALPHA_TEST: u32 = 0x0BC0;
pub(super) const GL_BLEND: u32 = 0x0BE2;
pub(super) const GL_ZERO: u32 = 0;
pub(super) const GL_ONE: u32 = 1;
pub(super) const GL_TEXTURE_ENV: u32 = 0x2300;
pub(super) const GL_TEXTURE_ENV_MODE: u32 = 0x2200;
pub(super) const GL_TEXTURE_ENV_COLOR: u32 = 0x2201;
pub(super) const GL_MODULATE: i32 = 0x2100;
pub(super) const GL_COMBINE: i32 = 0x8570;
pub(super) const GL_COMBINE_RGB: u32 = 0x8571;
pub(super) const GL_DOT3_RGB: i32 = 0x86AE;
pub(super) const GL_INTERPOLATE: i32 = 0x8575;
pub(super) const GL_SOURCE0_RGB: u32 = 0x8580;
pub(super) const GL_SOURCE1_RGB: u32 = 0x8581;
pub(super) const GL_SOURCE2_RGB: u32 = 0x8582;
pub(super) const GL_OPERAND0_RGB: u32 = 0x8590;
pub(super) const GL_OPERAND1_RGB: u32 = 0x8591;
pub(super) const GL_OPERAND2_RGB: u32 = 0x8592;
pub(super) const GL_TEXTURE: i32 = 0x1702;
pub(super) const GL_CONSTANT: i32 = 0x8576;
pub(super) const GL_PRIMARY_COLOR: i32 = 0x8577;
pub(super) const GL_SRC_COLOR: u32 = 0x0300;
pub(super) const GL_ONE_MINUS_SRC_COLOR: u32 = 0x0301;
pub(super) const GL_SRC_ALPHA: u32 = 0x0302;
pub(super) const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub(super) const GL_DST_COLOR: u32 = 0x0306;
pub(super) const GL_RGBA: u32 = 0x1908;
pub(super) const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub(super) const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub(super) const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub(super) const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub(super) const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub(super) const GL_CLAMP_TO_EDGE: i32 = 0x812F;
pub(super) const GL_REPEAT: i32 = 0x2901;
pub(super) const GL_LINEAR: i32 = 0x2601;
pub(super) const GL_MODELVIEW: u32 = 0x1700;
pub(super) const GL_MODELVIEW_MATRIX: u32 = 0x0BA6;
pub(super) const GL_PROJECTION: u32 = 0x1701;
pub(super) const GL_PROJECTION_MATRIX: u32 = 0x0BA7;
pub(super) const GL_VIEWPORT: u32 = 0x0BA2;
pub(super) const GL_DEPTH_COMPONENT: u32 = 0x1902;
pub(super) const GL_FLOAT: u32 = 0x1406;
pub(super) const GL_STENCIL_BUFFER_BIT: u32 = 0x0400;
pub(super) const GL_STENCIL_TEST: u32 = 0x0B90;
pub(super) const GL_KEEP: u32 = 0x1E00;
pub(super) const GL_INCR: u32 = 0x1E02;
pub(super) const GL_DECR: u32 = 0x1E03;
pub(super) const GL_NOTEQUAL: u32 = 0x0205;
pub(super) const GL_ALWAYS: u32 = 0x0207;
pub(super) const GL_CULL_FACE: u32 = 0x0B44;
pub(super) const GL_FRONT: u32 = 0x0404;
pub(super) const GL_BACK: u32 = 0x0405;
pub(super) const GL_POLYGON_OFFSET_FILL: u32 = 0x8037;

#[cfg_attr(target_os = "linux", link(name = "GL"))]
#[cfg_attr(target_os = "macos", link(name = "OpenGL", kind = "framework"))]
#[cfg_attr(target_os = "windows", link(name = "opengl32"))]
unsafe extern "system" {
    pub(super) fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32);
    pub(super) fn glClear(mask: u32);
    pub(super) fn glGenTextures(n: c_int, textures: *mut u32);
    pub(super) fn glDeleteTextures(n: c_int, textures: *const u32);
    pub(super) fn glBindTexture(target: u32, texture: u32);
    pub(super) fn glTexParameteri(target: u32, pname: u32, param: c_int);
    pub(super) fn glTexParameterf(target: u32, pname: u32, param: f32);
    pub(super) fn glGetString(name: u32) -> *const u8;
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn glGetTexLevelParameteriv(target: u32, level: c_int, pname: u32, params: *mut c_int);
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn glTexEnvi(target: u32, pname: u32, param: c_int);
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn glTexEnvfv(target: u32, pname: u32, params: *const f32);
    #[cfg(not(target_os = "emscripten"))]
    pub(super) fn glTexGeni(coord: u32, pname: u32, param: c_int);
    pub(super) fn glTexImage2D(
        target: u32,
        level: c_int,
        internalformat: c_int,
        width: c_int,
        height: c_int,
        border: c_int,
        format: u32,
        r#type: u32,
        pixels: *const c_void,
    );
    pub(super) fn glTexSubImage2D(target: u32, level: c_int, xoffset: c_int, yoffset: c_int,
        width: c_int, height: c_int, format: u32, r#type: u32, pixels: *const c_void);
    pub(super) fn glEnable(cap: u32);
    pub(super) fn glDisable(cap: u32);
    pub(super) fn glDepthFunc(func: u32);
    pub(super) fn glDepthMask(flag: u8);
    pub(super) fn glPolygonOffset(factor: f32, units: f32);
    pub(super) fn glColorMask(red: u8, green: u8, blue: u8, alpha: u8);
    pub(super) fn glClearStencil(s: c_int);
    pub(super) fn glStencilFunc(func: u32, r#ref: c_int, mask: u32);
    pub(super) fn glStencilOp(fail: u32, zfail: u32, zpass: u32);
    pub(super) fn glStencilMask(mask: u32);
    pub(super) fn glCullFace(mode: u32);
    pub(super) fn glFrontFace(mode: u32);
    pub(super) fn glClipPlane(plane: u32, equation: *const f64);
    pub(super) fn glAlphaFunc(func: u32, reference: f32);
    pub(super) fn glBlendFunc(sfactor: u32, dfactor: u32);
    pub(super) fn glMatrixMode(mode: u32);
    pub(super) fn glGetFloatv(pname: u32, params: *mut f32);
    pub(super) fn glGetIntegerv(pname: u32, params: *mut c_int);
    pub(super) fn glReadPixels(
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        format: u32,
        r#type: u32,
        pixels: *mut c_void,
    );
    pub(super) fn glLoadIdentity();
    pub(super) fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    pub(super) fn glFrustum(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    pub(super) fn glTranslatef(x: f32, y: f32, z: f32);
    pub(super) fn glRotatef(angle: f32, x: f32, y: f32, z: f32);
    pub(super) fn glMultMatrixf(matrix: *const f32);
    pub(super) fn glPushMatrix();
    pub(super) fn glPopMatrix();
    pub(super) fn glBegin(mode: u32);
    pub(super) fn glEnd();
    pub(super) fn glTexCoord2f(s: f32, t: f32);
    pub(super) fn glVertex3f(x: f32, y: f32, z: f32);
    pub(super) fn glNormal3f(x: f32, y: f32, z: f32);
    pub(super) fn glColor4f(red: f32, green: f32, blue: f32, alpha: f32);
    pub(super) fn glLineWidth(width: f32);
    pub(super) fn glPointSize(size: f32);
}
