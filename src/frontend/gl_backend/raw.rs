//! Raw OpenGL FFI bindings and dynamic GL 3.3 / GLES 3.0 / WebGL 2.0 procedure loader.

use std::ffi::{c_char, c_int, c_void};

// Common OpenGL 1.1 / GL 3.3 Core / GLES 3.0 / WebGL 2.0 core symbols available on all targets.
#[cfg_attr(target_os = "linux", link(name = "GL"))]
#[cfg_attr(target_os = "macos", link(name = "OpenGL", kind = "framework"))]
#[cfg_attr(target_os = "windows", link(name = "opengl32"))]
unsafe extern "system" {
    pub(crate) fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    pub(crate) fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32);
    pub(crate) fn glClear(mask: u32);
    pub(crate) fn glClearStencil(s: c_int);
    pub(crate) fn glGenTextures(n: c_int, textures: *mut u32);
    pub(crate) fn glDeleteTextures(n: c_int, textures: *const u32);
    pub(crate) fn glBindTexture(target: u32, texture: u32);
    pub(crate) fn glTexParameteri(target: u32, pname: u32, param: c_int);
    pub(crate) fn glTexParameterf(target: u32, pname: u32, param: f32);
    pub(crate) fn glTexImage2D(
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
    pub(crate) fn glTexSubImage2D(
        target: u32,
        level: c_int,
        xoffset: c_int,
        yoffset: c_int,
        width: c_int,
        height: c_int,
        format: u32,
        r#type: u32,
        pixels: *const c_void,
    );
    pub(crate) fn glCopyTexImage2D(
        target: u32,
        level: c_int,
        internalformat: c_int,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        border: c_int,
    );
    pub(crate) fn glCopyTexSubImage2D(
        target: u32,
        level: c_int,
        xoffset: c_int,
        yoffset: c_int,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
    );
    pub(crate) fn glEnable(cap: u32);
    pub(crate) fn glDisable(cap: u32);
    pub(crate) fn glDepthFunc(func: u32);
    pub(crate) fn glDepthMask(flag: u8);
    pub(crate) fn glPolygonOffset(factor: f32, units: f32);
    pub(crate) fn glColorMask(red: u8, green: u8, blue: u8, alpha: u8);
    pub(crate) fn glStencilFunc(func: u32, r#ref: c_int, mask: u32);
    pub(crate) fn glStencilOp(fail: u32, zfail: u32, zpass: u32);
    pub(crate) fn glStencilMask(mask: u32);
    pub(crate) fn glCullFace(mode: u32);
    pub(crate) fn glFrontFace(mode: u32);
    pub(crate) fn glBlendFunc(sfactor: u32, dfactor: u32);
    pub(crate) fn glGetString(name: u32) -> *const u8;
    pub(crate) fn glGetFloatv(pname: u32, params: *mut f32);
    pub(crate) fn glGetIntegerv(pname: u32, params: *mut c_int);
    pub(crate) fn glReadPixels(
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        format: u32,
        r#type: u32,
        pixels: *mut c_void,
    );
    pub(crate) fn glLineWidth(width: f32);
    #[allow(dead_code)]
    pub(crate) fn glGetError() -> u32;
    #[allow(dead_code)]
    pub(crate) fn glDrawArrays(mode: u32, first: c_int, count: c_int);
}

// Desktop OpenGL 1.1 fixed-function symbols (never linked on Emscripten WebGL 2.0).
#[cfg(not(target_os = "emscripten"))]
#[cfg_attr(target_os = "linux", link(name = "GL"))]
#[cfg_attr(target_os = "macos", link(name = "OpenGL", kind = "framework"))]
#[cfg_attr(target_os = "windows", link(name = "opengl32"))]
unsafe extern "system" {
    pub(crate) fn glGetTexLevelParameteriv(target: u32, level: c_int, pname: u32, params: *mut c_int);
    pub(crate) fn glTexEnvi(target: u32, pname: u32, param: c_int);
    pub(crate) fn glTexEnvfv(target: u32, pname: u32, params: *const f32);
    pub(crate) fn glTexGeni(coord: u32, pname: u32, param: c_int);
    pub(crate) fn glClipPlane(plane: u32, equation: *const f64);
    pub(crate) fn glAlphaFunc(func: u32, reference: f32);
    pub(crate) fn glMatrixMode(mode: u32);
    pub(crate) fn glLoadIdentity();
    pub(crate) fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    pub(crate) fn glFrustum(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    pub(crate) fn glTranslatef(x: f32, y: f32, z: f32);
    pub(crate) fn glRotatef(angle: f32, x: f32, y: f32, z: f32);
    pub(crate) fn glMultMatrixf(matrix: *const f32);
    pub(crate) fn glPushMatrix();
    pub(crate) fn glPopMatrix();
    pub(crate) fn glBegin(mode: u32);
    pub(crate) fn glEnd();
    pub(crate) fn glTexCoord2f(s: f32, t: f32);
    pub(crate) fn glVertex2f(x: f32, y: f32);
    pub(crate) fn glVertex3f(x: f32, y: f32, z: f32);
    pub(crate) fn glNormal3f(x: f32, y: f32, z: f32);
    pub(crate) fn glColor4f(red: f32, green: f32, blue: f32, alpha: f32);
    pub(crate) fn glPointSize(size: f32);
}

// Emscripten native WebGL 2.0 / GLES 3.0 entry points.
#[cfg(target_os = "emscripten")]
unsafe extern "system" {
    fn glCreateShader(r#type: u32) -> u32;
    fn glShaderSource(shader: u32, count: c_int, string: *const *const c_char, length: *const c_int);
    fn glCompileShader(shader: u32);
    fn glGetShaderiv(shader: u32, pname: u32, params: *mut c_int);
    fn glGetShaderInfoLog(shader: u32, buf_size: c_int, length: *mut c_int, info_log: *mut c_char);
    fn glDeleteShader(shader: u32);
    fn glCreateProgram() -> u32;
    fn glAttachShader(program: u32, shader: u32);
    fn glLinkProgram(program: u32);
    fn glGetProgramiv(program: u32, pname: u32, params: *mut c_int);
    fn glGetProgramInfoLog(program: u32, buf_size: c_int, length: *mut c_int, info_log: *mut c_char);
    fn glUseProgram(program: u32);
    fn glDeleteProgram(program: u32);
    fn glGetUniformLocation(program: u32, name: *const c_char) -> c_int;
    fn glUniform1i(location: c_int, v0: c_int);
    fn glUniform1f(location: c_int, v0: f32);
    fn glUniform4fv(location: c_int, count: c_int, value: *const f32);
    fn glUniformMatrix3fv(location: c_int, count: c_int, transpose: u8, value: *const f32);
    fn glUniformMatrix4fv(location: c_int, count: c_int, transpose: u8, value: *const f32);
    fn glGenVertexArrays(n: c_int, arrays: *mut u32);
    fn glDeleteVertexArrays(n: c_int, arrays: *const u32);
    fn glBindVertexArray(array: u32);
    fn glGenBuffers(n: c_int, buffers: *mut u32);
    fn glDeleteBuffers(n: c_int, buffers: *const u32);
    fn glBindBuffer(target: u32, buffer: u32);
    fn glBufferData(target: u32, size: isize, data: *const c_void, usage: u32);
    fn glBufferSubData(target: u32, offset: isize, size: isize, data: *const c_void);
    fn glEnableVertexAttribArray(index: u32);
    fn glVertexAttribPointer(
        index: u32,
        size: c_int,
        r#type: u32,
        normalized: u8,
        stride: c_int,
        pointer: *const c_void,
    );
    fn glActiveTexture(texture: u32);
}

#[allow(dead_code)]
pub(crate) type GlCreateShaderFn = unsafe extern "system" fn(u32) -> u32;
#[allow(dead_code)]
pub(crate) type GlShaderSourceFn = unsafe extern "system" fn(u32, c_int, *const *const c_char, *const c_int);
#[allow(dead_code)]
pub(crate) type GlCompileShaderFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlGetShaderivFn = unsafe extern "system" fn(u32, u32, *mut c_int);
#[allow(dead_code)]
pub(crate) type GlGetShaderInfoLogFn = unsafe extern "system" fn(u32, c_int, *mut c_int, *mut c_char);
#[allow(dead_code)]
pub(crate) type GlDeleteShaderFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlCreateProgramFn = unsafe extern "system" fn() -> u32;
#[allow(dead_code)]
pub(crate) type GlAttachShaderFn = unsafe extern "system" fn(u32, u32);
#[allow(dead_code)]
pub(crate) type GlLinkProgramFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlGetProgramivFn = unsafe extern "system" fn(u32, u32, *mut c_int);
#[allow(dead_code)]
pub(crate) type GlGetProgramInfoLogFn = unsafe extern "system" fn(u32, c_int, *mut c_int, *mut c_char);
#[allow(dead_code)]
pub(crate) type GlUseProgramFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlDeleteProgramFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlGetUniformLocationFn = unsafe extern "system" fn(u32, *const c_char) -> c_int;
#[allow(dead_code)]
pub(crate) type GlUniform1iFn = unsafe extern "system" fn(c_int, c_int);
#[allow(dead_code)]
pub(crate) type GlUniform1fFn = unsafe extern "system" fn(c_int, f32);
#[allow(dead_code)]
pub(crate) type GlUniform4fvFn = unsafe extern "system" fn(c_int, c_int, *const f32);
#[allow(dead_code)]
pub(crate) type GlUniformMatrix3fvFn = unsafe extern "system" fn(c_int, c_int, u8, *const f32);
#[allow(dead_code)]
pub(crate) type GlUniformMatrix4fvFn = unsafe extern "system" fn(c_int, c_int, u8, *const f32);
#[allow(dead_code)]
pub(crate) type GlGenVertexArraysFn = unsafe extern "system" fn(c_int, *mut u32);
#[allow(dead_code)]
pub(crate) type GlDeleteVertexArraysFn = unsafe extern "system" fn(c_int, *const u32);
#[allow(dead_code)]
pub(crate) type GlBindVertexArrayFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlGenBuffersFn = unsafe extern "system" fn(c_int, *mut u32);
#[allow(dead_code)]
pub(crate) type GlDeleteBuffersFn = unsafe extern "system" fn(c_int, *const u32);
#[allow(dead_code)]
pub(crate) type GlBindBufferFn = unsafe extern "system" fn(u32, u32);
#[allow(dead_code)]
pub(crate) type GlBufferDataFn = unsafe extern "system" fn(u32, isize, *const c_void, u32);
#[allow(dead_code)]
pub(crate) type GlBufferSubDataFn = unsafe extern "system" fn(u32, isize, isize, *const c_void);
#[allow(dead_code)]
pub(crate) type GlEnableVertexAttribArrayFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlVertexAttribPointerFn =
    unsafe extern "system" fn(u32, c_int, u32, u8, c_int, *const c_void);
#[allow(dead_code)]
pub(crate) type GlActiveTextureFn = unsafe extern "system" fn(u32);
#[allow(dead_code)]
pub(crate) type GlGetStringiFn = unsafe extern "system" fn(u32, u32) -> *const u8;

#[allow(dead_code)]
pub(crate) struct ModernProcs {
    pub create_shader: GlCreateShaderFn,
    pub shader_source: GlShaderSourceFn,
    pub compile_shader: GlCompileShaderFn,
    pub get_shaderiv: GlGetShaderivFn,
    pub get_shader_info_log: GlGetShaderInfoLogFn,
    pub delete_shader: GlDeleteShaderFn,
    pub create_program: GlCreateProgramFn,
    pub attach_shader: GlAttachShaderFn,
    pub link_program: GlLinkProgramFn,
    pub get_programiv: GlGetProgramivFn,
    pub get_program_info_log: GlGetProgramInfoLogFn,
    pub use_program: GlUseProgramFn,
    pub delete_program: GlDeleteProgramFn,
    pub get_uniform_location: GlGetUniformLocationFn,
    pub uniform_1i: GlUniform1iFn,
    pub uniform_1f: GlUniform1fFn,
    pub uniform_4fv: GlUniform4fvFn,
    pub uniform_matrix_3fv: GlUniformMatrix3fvFn,
    pub uniform_matrix_4fv: GlUniformMatrix4fvFn,
    pub gen_vertex_arrays: GlGenVertexArraysFn,
    pub delete_vertex_arrays: GlDeleteVertexArraysFn,
    pub bind_vertex_array: GlBindVertexArrayFn,
    pub gen_buffers: GlGenBuffersFn,
    pub delete_buffers: GlDeleteBuffersFn,
    pub bind_buffer: GlBindBufferFn,
    pub buffer_data: GlBufferDataFn,
    pub buffer_sub_data: GlBufferSubDataFn,
    pub enable_vertex_attrib_array: GlEnableVertexAttribArrayFn,
    pub vertex_attrib_pointer: GlVertexAttribPointerFn,
    pub active_texture: GlActiveTextureFn,
    pub get_stringi: Option<GlGetStringiFn>,
}

#[allow(dead_code)]
impl ModernProcs {
    #[cfg(target_os = "emscripten")]
    pub(crate) unsafe fn load<F>(_get_proc: F) -> Result<Self, String>
    where
        F: FnMut(&[u8]) -> *mut c_void,
    {
        Ok(Self {
            create_shader: glCreateShader,
            shader_source: glShaderSource,
            compile_shader: glCompileShader,
            get_shaderiv: glGetShaderiv,
            get_shader_info_log: glGetShaderInfoLog,
            delete_shader: glDeleteShader,
            create_program: glCreateProgram,
            attach_shader: glAttachShader,
            link_program: glLinkProgram,
            get_programiv: glGetProgramiv,
            get_program_info_log: glGetProgramInfoLog,
            use_program: glUseProgram,
            delete_program: glDeleteProgram,
            get_uniform_location: glGetUniformLocation,
            uniform_1i: glUniform1i,
            uniform_1f: glUniform1f,
            uniform_4fv: glUniform4fv,
            uniform_matrix_3fv: glUniformMatrix3fv,
            uniform_matrix_4fv: glUniformMatrix4fv,
            gen_vertex_arrays: glGenVertexArrays,
            delete_vertex_arrays: glDeleteVertexArrays,
            bind_vertex_array: glBindVertexArray,
            gen_buffers: glGenBuffers,
            delete_buffers: glDeleteBuffers,
            bind_buffer: glBindBuffer,
            buffer_data: glBufferData,
            buffer_sub_data: glBufferSubData,
            enable_vertex_attrib_array: glEnableVertexAttribArray,
            vertex_attrib_pointer: glVertexAttribPointer,
            active_texture: glActiveTexture,
            get_stringi: None,
        })
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) unsafe fn load<F>(mut get_proc: F) -> Result<Self, String>
    where
        F: FnMut(&[u8]) -> *mut c_void,
    {
        unsafe fn load_req<T, F: FnMut(&[u8]) -> *mut c_void>(
            get_proc: &mut F,
            name: &[u8],
        ) -> Result<T, String> {
            let ptr = get_proc(name);
            if ptr.is_null() {
                let s = String::from_utf8_lossy(&name[..name.len().saturating_sub(1)]);
                return Err(format!("missing required GL procedure '{s}'"));
            }
            Ok(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&ptr) })
        }
        unsafe fn load_opt<T, F: FnMut(&[u8]) -> *mut c_void>(
            get_proc: &mut F,
            name: &[u8],
        ) -> Option<T> {
            let ptr = get_proc(name);
            if ptr.is_null() {
                None
            } else {
                Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&ptr) })
            }
        }

        unsafe {
            Ok(Self {
                create_shader: load_req(&mut get_proc, b"glCreateShader\0")?,
                shader_source: load_req(&mut get_proc, b"glShaderSource\0")?,
                compile_shader: load_req(&mut get_proc, b"glCompileShader\0")?,
                get_shaderiv: load_req(&mut get_proc, b"glGetShaderiv\0")?,
                get_shader_info_log: load_req(&mut get_proc, b"glGetShaderInfoLog\0")?,
                delete_shader: load_req(&mut get_proc, b"glDeleteShader\0")?,
                create_program: load_req(&mut get_proc, b"glCreateProgram\0")?,
                attach_shader: load_req(&mut get_proc, b"glAttachShader\0")?,
                link_program: load_req(&mut get_proc, b"glLinkProgram\0")?,
                get_programiv: load_req(&mut get_proc, b"glGetProgramiv\0")?,
                get_program_info_log: load_req(&mut get_proc, b"glGetProgramInfoLog\0")?,
                use_program: load_req(&mut get_proc, b"glUseProgram\0")?,
                delete_program: load_req(&mut get_proc, b"glDeleteProgram\0")?,
                get_uniform_location: load_req(&mut get_proc, b"glGetUniformLocation\0")?,
                uniform_1i: load_req(&mut get_proc, b"glUniform1i\0")?,
                uniform_1f: load_req(&mut get_proc, b"glUniform1f\0")?,
                uniform_4fv: load_req(&mut get_proc, b"glUniform4fv\0")?,
                uniform_matrix_3fv: load_req(&mut get_proc, b"glUniformMatrix3fv\0")?,
                uniform_matrix_4fv: load_req(&mut get_proc, b"glUniformMatrix4fv\0")?,
                gen_vertex_arrays: load_req(&mut get_proc, b"glGenVertexArrays\0")?,
                delete_vertex_arrays: load_req(&mut get_proc, b"glDeleteVertexArrays\0")?,
                bind_vertex_array: load_req(&mut get_proc, b"glBindVertexArray\0")?,
                gen_buffers: load_req(&mut get_proc, b"glGenBuffers\0")?,
                delete_buffers: load_req(&mut get_proc, b"glDeleteBuffers\0")?,
                bind_buffer: load_req(&mut get_proc, b"glBindBuffer\0")?,
                buffer_data: load_req(&mut get_proc, b"glBufferData\0")?,
                buffer_sub_data: load_req(&mut get_proc, b"glBufferSubData\0")?,
                enable_vertex_attrib_array: load_req(&mut get_proc, b"glEnableVertexAttribArray\0")?,
                vertex_attrib_pointer: load_req(&mut get_proc, b"glVertexAttribPointer\0")?,
                active_texture: load_req(&mut get_proc, b"glActiveTexture\0")?,
                get_stringi: load_opt(&mut get_proc, b"glGetStringi\0"),
            })
        }
    }
}
