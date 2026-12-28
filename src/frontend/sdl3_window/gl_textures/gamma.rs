//! Optional FBO-based gamma post-processing pass.

use std::ffi::{c_int, c_void};
use super::super::ffi::*;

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
pub(in crate::frontend::sdl3_window) struct GammaPostProcess {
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
    pub(in crate::frontend::sdl3_window) unsafe fn begin_scene(&mut self, vp: (i32, i32, i32, i32)) -> bool {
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
    pub(in crate::frontend::sdl3_window) unsafe fn end_scene_and_apply(&mut self, vp: (i32, i32, i32, i32), w: f32, h: f32, gamma: f32) {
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
    pub(in crate::frontend::sdl3_window) unsafe fn apply(&mut self, vp: (i32, i32, i32, i32), w: f32, h: f32, gamma: f32) -> bool {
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

    pub(in crate::frontend::sdl3_window) unsafe fn destroy(&mut self) {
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
