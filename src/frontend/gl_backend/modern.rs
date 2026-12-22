//! Modern OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 translation shim for GL 1.1 calls.

use std::collections::HashMap;
use std::ffi::{c_int, c_void, CStr};

use super::math::{self, Mat4, MatrixStack};
use super::raw::{self, ModernProcs};
use super::shaders::{self, ShimProgram};
use super::{
    extension_matches, GL_ALPHA_TEST, GL_ALWAYS, GL_BLEND, GL_CLAMP_TO_EDGE, GL_CLIP_PLANE0,
    GL_COMBINE, GL_COMBINE_RGB, GL_CULL_FACE, GL_DEPTH_TEST, GL_DOT3_RGB, GL_EXTENSIONS, GL_FLOAT,
    GL_INTERPOLATE, GL_LINES, GL_LINE_LOOP, GL_LINE_SMOOTH, GL_LINE_STRIP, GL_MODELVIEW,
    GL_MODELVIEW_MATRIX, GL_MODULATE, GL_NEAREST, GL_NUM_EXTENSIONS, GL_POINTS, GL_POINT_SMOOTH,
    GL_POLYGON, GL_POLYGON_OFFSET_FILL, GL_PROJECTION, GL_PROJECTION_MATRIX, GL_QUADS, GL_RGBA,
    GL_RGBA8, GL_STENCIL_TEST, GL_TEXTURE_2D, GL_TEXTURE_ENV_COLOR, GL_TEXTURE_ENV_MODE,
    GL_TEXTURE_GEN_S, GL_TEXTURE_GEN_T, GL_TEXTURE_MAG_FILTER, GL_TEXTURE_MIN_FILTER,
    GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T, GL_TRIANGLES, GL_TRIANGLE_FAN, GL_TRIANGLE_STRIP,
    GL_UNSIGNED_BYTE, GL_VIEWPORT,
};

const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_STREAM_DRAW: u32 = 0x88E0;
const GL_TEXTURE0: u32 = 0x84C0;
const GL_ALIASED_LINE_WIDTH_RANGE: u32 = 0x846E;
#[cfg(not(target_os = "emscripten"))]
const GL_PROGRAM_POINT_SIZE: u32 = 0x8642;

#[repr(C)]
#[derive(Clone, Copy)]
struct ShimVertex {
    pos: [f32; 3],    // location 0, offset 0
    uv: [f32; 2],     // location 1, offset 12
    color: [f32; 4],  // location 2, offset 20
    normal: [f32; 3], // location 3, offset 36
}

#[derive(Clone, Copy, Default)]
struct TextureMeta {
    widths: [c_int; 16],
    heights: [c_int; 16],
}

pub(crate) struct ModernGlState {
    procs: ModernProcs,
    shader: ShimProgram,
    vao: u32,
    vbo: u32,
    vbo_capacity_bytes: usize,
    fallback_white_tex: u32,
    line_width_range: [f32; 2],

    // Tracked GL state
    viewport: [c_int; 4],
    bound_tex_2d: u32,
    tex_meta: HashMap<u32, TextureMeta>,

    matrix_mode: u32,
    modelview: MatrixStack,
    projection: MatrixStack,

    texture_2d_enabled: bool,
    alpha_test_enabled: bool,
    alpha_func: u32,
    alpha_ref: f32,

    tex_env_mode: c_int,
    combine_rgb: c_int,
    tex_env_color: [f32; 4],

    texgen_s_enabled: bool,
    texgen_t_enabled: bool,

    clip_plane0_enabled: bool,
    clip_plane0_eye: [f32; 4],

    point_size: f32,
    point_smooth_enabled: bool,
    inv_gamma_override: f32,

    // Immediate-mode vertex assembly
    in_begin: bool,
    primitive_mode: u32,
    cur_color: [f32; 4],
    cur_uv: [f32; 2],
    cur_normal: [f32; 3],
    raw_vertices: Vec<ShimVertex>,
    expanded_vertices: Vec<ShimVertex>,
}

impl ModernGlState {
    pub(crate) unsafe fn init<F>(get_proc: F) -> Result<Self, String>
    where
        F: FnMut(&[u8]) -> *mut c_void,
    {
        let procs = unsafe { ModernProcs::load(get_proc) }?;
        let shader = unsafe { shaders::build_shim_program(&procs) }?;

        let mut vao = 0u32;
        let mut vbo = 0u32;
        let initial_cap = 256 * 1024usize;
        unsafe {
            (procs.gen_vertex_arrays)(1, &mut vao);
            (procs.gen_buffers)(1, &mut vbo);
            if vao == 0 || vbo == 0 {
                return Err("failed to create shim VAO/VBO".to_string());
            }
            (procs.bind_vertex_array)(vao);
            (procs.bind_buffer)(GL_ARRAY_BUFFER, vbo);
            (procs.buffer_data)(
                GL_ARRAY_BUFFER,
                initial_cap as isize,
                std::ptr::null(),
                GL_STREAM_DRAW,
            );

            let stride = std::mem::size_of::<ShimVertex>() as c_int;
            (procs.enable_vertex_attrib_array)(0);
            (procs.vertex_attrib_pointer)(0, 3, GL_FLOAT, 0, stride, std::ptr::null());
            (procs.enable_vertex_attrib_array)(1);
            (procs.vertex_attrib_pointer)(1, 2, GL_FLOAT, 0, stride, 12usize as *const c_void);
            (procs.enable_vertex_attrib_array)(2);
            (procs.vertex_attrib_pointer)(2, 4, GL_FLOAT, 0, stride, 20usize as *const c_void);
            (procs.enable_vertex_attrib_array)(3);
            (procs.vertex_attrib_pointer)(3, 3, GL_FLOAT, 0, stride, 36usize as *const c_void);

            #[cfg(not(target_os = "emscripten"))]
            {
                // Desktop GL 3.3 Core ignores gl_PointSize in vertex shaders unless enabled.
                raw::glEnable(GL_PROGRAM_POINT_SIZE);
            }
        }

        // 1x1 white fallback texture so texture unit 0 is always complete in WebGL 2.0
        // even when a draw occurs with bound_tex_2d == 0.
        let mut fallback_white_tex = 0u32;
        let white_px: [u8; 4] = [255, 255, 255, 255];
        unsafe {
            raw::glGenTextures(1, &mut fallback_white_tex);
            raw::glBindTexture(GL_TEXTURE_2D, fallback_white_tex);
            raw::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
            raw::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
            raw::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            raw::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            raw::glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA8,
                1,
                1,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                white_px.as_ptr().cast(),
            );
            raw::glBindTexture(GL_TEXTURE_2D, 0);
        }

        let mut viewport = [0 as c_int; 4];
        unsafe { raw::glGetIntegerv(GL_VIEWPORT, viewport.as_mut_ptr()) };

        let mut line_width_range = [1.0f32, 1.0f32];
        unsafe { raw::glGetFloatv(GL_ALIASED_LINE_WIDTH_RANGE, line_width_range.as_mut_ptr()) };
        if !line_width_range[0].is_finite() || line_width_range[0] <= 0.0 {
            line_width_range[0] = 1.0;
        }
        if !line_width_range[1].is_finite() || line_width_range[1] < line_width_range[0] {
            line_width_range[1] = line_width_range[0];
        }

        Ok(Self {
            procs,
            shader,
            vao,
            vbo,
            vbo_capacity_bytes: initial_cap,
            fallback_white_tex,
            line_width_range,
            viewport,
            bound_tex_2d: 0,
            tex_meta: HashMap::new(),
            matrix_mode: GL_MODELVIEW,
            modelview: MatrixStack::new(32),
            projection: MatrixStack::new(8),
            texture_2d_enabled: false,
            alpha_test_enabled: false,
            alpha_func: GL_ALWAYS,
            alpha_ref: 0.0,
            tex_env_mode: GL_MODULATE,
            combine_rgb: GL_MODULATE,
            tex_env_color: [0.0, 0.0, 0.0, 0.0],
            texgen_s_enabled: false,
            texgen_t_enabled: false,
            clip_plane0_enabled: false,
            clip_plane0_eye: [0.0, 0.0, 0.0, 1.0],
            point_size: 1.0,
            point_smooth_enabled: false,
            inv_gamma_override: 1.0,
            in_begin: false,
            primitive_mode: GL_TRIANGLES,
            cur_color: [1.0, 1.0, 1.0, 1.0],
            cur_uv: [0.0, 0.0],
            cur_normal: [0.0, 0.0, 1.0],
            raw_vertices: Vec::with_capacity(1024),
            expanded_vertices: Vec::with_capacity(2048),
        })
    }

    pub(crate) unsafe fn destroy(&mut self) {
        unsafe {
            if self.fallback_white_tex != 0 {
                raw::glDeleteTextures(1, &self.fallback_white_tex);
                self.fallback_white_tex = 0;
            }
            if self.vbo != 0 {
                (self.procs.delete_buffers)(1, &self.vbo);
                self.vbo = 0;
            }
            if self.vao != 0 {
                (self.procs.delete_vertex_arrays)(1, &self.vao);
                self.vao = 0;
            }
            if self.shader.program != 0 {
                (self.procs.delete_program)(self.shader.program);
                self.shader.program = 0;
            }
        }
    }

    pub(crate) unsafe fn has_extension(&self, name: &str) -> bool {
        if let Some(get_stringi) = self.procs.get_stringi {
            let mut count: c_int = 0;
            unsafe { raw::glGetIntegerv(GL_NUM_EXTENSIONS, &mut count) };
            for i in 0..count.max(0) as u32 {
                let ptr = unsafe { get_stringi(GL_EXTENSIONS, i) };
                if !ptr.is_null() {
                    let ext = unsafe { CStr::from_ptr(ptr.cast()) }.to_string_lossy();
                    if extension_matches(&ext, name) {
                        return true;
                    }
                }
            }
            false
        } else {
            let ext_ptr = unsafe { raw::glGetString(GL_EXTENSIONS) };
            if ext_ptr.is_null() {
                return false;
            }
            let exts = unsafe { CStr::from_ptr(ext_ptr.cast()) }.to_string_lossy();
            exts.split_whitespace().any(|ext| extension_matches(ext, name))
        }
    }

    pub(crate) fn set_viewport(&mut self, x: c_int, y: c_int, w: c_int, h: c_int) {
        self.viewport = [x, y, w, h];
        unsafe { raw::glViewport(x, y, w, h) };
    }

    pub(crate) fn bind_texture(&mut self, target: u32, texture: u32) {
        if target == GL_TEXTURE_2D {
            self.bound_tex_2d = texture;
        }
        unsafe { raw::glBindTexture(target, texture) };
    }

    pub(crate) unsafe fn delete_textures(&mut self, n: c_int, textures: *const u32) {
        if n > 0 && !textures.is_null() {
            let slice = unsafe { std::slice::from_raw_parts(textures, n as usize) };
            for &id in slice {
                self.tex_meta.remove(&id);
                if self.bound_tex_2d == id {
                    self.bound_tex_2d = 0;
                }
            }
        }
        unsafe { raw::glDeleteTextures(n, textures) };
    }

    pub(crate) fn note_texture_level(&mut self, tex_id: u32, level: c_int, width: c_int, height: c_int) {
        if tex_id != 0 && (0..16).contains(&level) {
            let entry = self.tex_meta.entry(tex_id).or_default();
            entry.widths[level as usize] = width;
            entry.heights[level as usize] = height;
        }
    }

    pub(crate) fn note_bound_texture_level(&mut self, target: u32, level: c_int, width: c_int, height: c_int) {
        if target == GL_TEXTURE_2D {
            self.note_texture_level(self.bound_tex_2d, level, width, height);
        }
    }

    pub(crate) unsafe fn get_tex_level_parameteriv(
        &self,
        target: u32,
        level: c_int,
        pname: u32,
        params: *mut c_int,
    ) {
        if params.is_null() {
            return;
        }
        let val = if target == GL_TEXTURE_2D && (0..16).contains(&level) {
            self.tex_meta.get(&self.bound_tex_2d).map_or(0, |meta| match pname {
                0x1000 => meta.widths[level as usize],  // GL_TEXTURE_WIDTH
                0x1001 => meta.heights[level as usize], // GL_TEXTURE_HEIGHT
                _ => 0,
            })
        } else {
            0
        };
        unsafe { *params = val };
    }

    pub(crate) fn set_cap(&mut self, cap: u32, enable: bool) {
        match cap {
            GL_DEPTH_TEST | GL_BLEND | GL_STENCIL_TEST | GL_CULL_FACE | GL_POLYGON_OFFSET_FILL => {
                unsafe {
                    if enable {
                        raw::glEnable(cap);
                    } else {
                        raw::glDisable(cap);
                    }
                }
            }
            GL_TEXTURE_2D => self.texture_2d_enabled = enable,
            GL_ALPHA_TEST => self.alpha_test_enabled = enable,
            GL_CLIP_PLANE0 => self.clip_plane0_enabled = enable,
            GL_TEXTURE_GEN_S => self.texgen_s_enabled = enable,
            GL_TEXTURE_GEN_T => self.texgen_t_enabled = enable,
            GL_POINT_SMOOTH => self.point_smooth_enabled = enable,
            GL_LINE_SMOOTH => {
                #[cfg(not(target_os = "emscripten"))]
                unsafe {
                    if enable {
                        raw::glEnable(cap);
                    } else {
                        raw::glDisable(cap);
                    }
                }
            }
            _ => {}
        }
    }

    pub(crate) fn set_alpha_func(&mut self, func: u32, reference: f32) {
        self.alpha_func = func;
        self.alpha_ref = reference;
    }

    pub(crate) fn set_tex_env_i(&mut self, pname: u32, param: c_int) {
        match pname {
            GL_TEXTURE_ENV_MODE => self.tex_env_mode = param,
            GL_COMBINE_RGB => self.combine_rgb = param,
            _ => {}
        }
    }

    pub(crate) unsafe fn set_tex_env_fv(&mut self, pname: u32, params: *const f32) {
        if pname == GL_TEXTURE_ENV_COLOR && !params.is_null() {
            let s = unsafe { std::slice::from_raw_parts(params, 4) };
            self.tex_env_color = [s[0], s[1], s[2], s[3]];
        }
    }

    pub(crate) unsafe fn set_clip_plane(&mut self, plane: u32, equation: *const f64) {
        if plane == GL_CLIP_PLANE0 && !equation.is_null() {
            let eq = unsafe { std::slice::from_raw_parts(equation, 4) };
            self.clip_plane0_eye = math::transform_plane_to_eye(
                self.modelview.top(),
                [eq[0], eq[1], eq[2], eq[3]],
            );
        }
    }

    pub(crate) fn set_point_size(&mut self, size: f32) {
        self.point_size = size.max(1.0);
    }

    pub(crate) fn set_line_width(&self, width: f32) {
        let clamped = width.clamp(self.line_width_range[0], self.line_width_range[1]);
        unsafe { raw::glLineWidth(clamped) };
    }

    pub(crate) fn set_gamma_override(&mut self, inv_gamma: f32) {
        self.inv_gamma_override = inv_gamma;
    }

    fn active_stack_mut(&mut self) -> &mut MatrixStack {
        if self.matrix_mode == GL_PROJECTION {
            &mut self.projection
        } else {
            &mut self.modelview
        }
    }

    pub(crate) fn matrix_mode(&mut self, mode: u32) {
        self.matrix_mode = mode;
    }

    pub(crate) fn load_identity(&mut self) {
        self.active_stack_mut().load_identity();
    }

    pub(crate) fn push_matrix(&mut self) {
        self.active_stack_mut().push();
    }

    pub(crate) fn pop_matrix(&mut self) {
        self.active_stack_mut().pop();
    }

    pub(crate) fn ortho(&mut self, l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) {
        let m = math::ortho(l, r, b, t, n, f);
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn frustum(&mut self, l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) {
        let m = math::frustum(l, r, b, t, n, f);
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn translate(&mut self, x: f32, y: f32, z: f32) {
        let m = math::translate(x, y, z);
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn rotate(&mut self, angle: f32, x: f32, y: f32, z: f32) {
        let m = math::rotate(angle, x, y, z);
        self.active_stack_mut().mult(&m);
    }

    pub(crate) unsafe fn mult_matrix_f(&mut self, ptr: *const f32) {
        if ptr.is_null() {
            return;
        }
        let s = unsafe { std::slice::from_raw_parts(ptr, 16) };
        let mut m: Mat4 = [0.0; 16];
        m.copy_from_slice(s);
        self.active_stack_mut().mult(&m);
    }

    pub(crate) unsafe fn get_floatv(&self, pname: u32, params: *mut f32) {
        if params.is_null() {
            return;
        }
        match pname {
            GL_MODELVIEW_MATRIX => {
                unsafe { std::ptr::copy_nonoverlapping(self.modelview.top().as_ptr(), params, 16) };
            }
            GL_PROJECTION_MATRIX => {
                unsafe { std::ptr::copy_nonoverlapping(self.projection.top().as_ptr(), params, 16) };
            }
            _ => unsafe { raw::glGetFloatv(pname, params) },
        }
    }

    pub(crate) unsafe fn get_integerv(&self, pname: u32, params: *mut c_int) {
        if params.is_null() {
            return;
        }
        match pname {
            GL_VIEWPORT => {
                unsafe { std::ptr::copy_nonoverlapping(self.viewport.as_ptr(), params, 4) };
            }
            _ => unsafe { raw::glGetIntegerv(pname, params) },
        }
    }

    pub(crate) fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.cur_color = [r, g, b, a];
    }

    pub(crate) fn texcoord2f(&mut self, s: f32, t: f32) {
        self.cur_uv = [s, t];
    }

    pub(crate) fn normal3f(&mut self, x: f32, y: f32, z: f32) {
        self.cur_normal = [x, y, z];
    }

    pub(crate) fn vertex3f(&mut self, x: f32, y: f32, z: f32) {
        if !self.in_begin {
            return;
        }
        self.raw_vertices.push(ShimVertex {
            pos: [x, y, z],
            uv: self.cur_uv,
            color: self.cur_color,
            normal: self.cur_normal,
        });
    }

    pub(crate) fn begin(&mut self, mode: u32) {
        self.raw_vertices.clear();
        self.primitive_mode = mode;
        self.in_begin = true;
    }

    pub(crate) unsafe fn end(&mut self) {
        if !self.in_begin {
            return;
        }
        self.in_begin = false;
        if self.raw_vertices.is_empty() {
            return;
        }

        self.expanded_vertices.clear();
        let gpu_mode = match self.primitive_mode {
            GL_POINTS => {
                self.expanded_vertices.extend_from_slice(&self.raw_vertices);
                GL_POINTS
            }
            GL_LINES => {
                let count = self.raw_vertices.len() & !1;
                self.expanded_vertices.extend_from_slice(&self.raw_vertices[..count]);
                GL_LINES
            }
            GL_LINE_LOOP => {
                self.expanded_vertices.extend_from_slice(&self.raw_vertices);
                GL_LINE_LOOP
            }
            GL_LINE_STRIP => {
                self.expanded_vertices.extend_from_slice(&self.raw_vertices);
                GL_LINE_STRIP
            }
            GL_TRIANGLES => {
                let count = self.raw_vertices.len() - (self.raw_vertices.len() % 3);
                self.expanded_vertices.extend_from_slice(&self.raw_vertices[..count]);
                GL_TRIANGLES
            }
            GL_TRIANGLE_STRIP => {
                self.expanded_vertices.extend_from_slice(&self.raw_vertices);
                GL_TRIANGLE_STRIP
            }
            GL_TRIANGLE_FAN | GL_POLYGON => {
                if self.raw_vertices.len() >= 3 {
                    let v0 = self.raw_vertices[0];
                    for i in 1..(self.raw_vertices.len() - 1) {
                        self.expanded_vertices.push(v0);
                        self.expanded_vertices.push(self.raw_vertices[i]);
                        self.expanded_vertices.push(self.raw_vertices[i + 1]);
                    }
                }
                GL_TRIANGLES
            }
            GL_QUADS => {
                for quad in self.raw_vertices.chunks_exact(4) {
                    self.expanded_vertices.push(quad[0]);
                    self.expanded_vertices.push(quad[1]);
                    self.expanded_vertices.push(quad[2]);
                    self.expanded_vertices.push(quad[0]);
                    self.expanded_vertices.push(quad[2]);
                    self.expanded_vertices.push(quad[3]);
                }
                GL_TRIANGLES
            }
            _ => return,
        };

        if self.expanded_vertices.is_empty() {
            return;
        }

        let byte_len = self.expanded_vertices.len() * std::mem::size_of::<ShimVertex>();
        let u = &self.shader.uniforms;
        let p = &self.procs;

        let tex_enabled = if self.texture_2d_enabled && self.bound_tex_2d != 0 { 1 } else { 0 };
        let tex_env_mode = if self.tex_env_mode == GL_COMBINE && self.combine_rgb == GL_DOT3_RGB {
            1
        } else if self.tex_env_mode == GL_COMBINE && self.combine_rgb == GL_INTERPOLATE {
            2
        } else {
            0
        };
        let alpha_func_code = self.alpha_func.saturating_sub(0x0200).min(7) as c_int;
        let point_smooth = if gpu_mode == GL_POINTS && self.point_smooth_enabled { 1 } else { 0 };
        let use_texgen = self.texgen_s_enabled || self.texgen_t_enabled;

        unsafe {
            (p.use_program)(self.shader.program);
            (p.bind_vertex_array)(self.vao);
            (p.bind_buffer)(GL_ARRAY_BUFFER, self.vbo);

            if byte_len > self.vbo_capacity_bytes {
                self.vbo_capacity_bytes = byte_len.next_power_of_two().max(64 * 1024);
                (p.buffer_data)(
                    GL_ARRAY_BUFFER,
                    self.vbo_capacity_bytes as isize,
                    std::ptr::null(),
                    GL_STREAM_DRAW,
                );
            } else {
                // Buffer orphaning avoids GPU synchronization stalls on streaming VBOs.
                (p.buffer_data)(
                    GL_ARRAY_BUFFER,
                    self.vbo_capacity_bytes as isize,
                    std::ptr::null(),
                    GL_STREAM_DRAW,
                );
            }
            (p.buffer_sub_data)(
                GL_ARRAY_BUFFER,
                0,
                byte_len as isize,
                self.expanded_vertices.as_ptr().cast(),
            );

            (p.active_texture)(GL_TEXTURE0);
            let used_fallback = self.bound_tex_2d == 0;
            if used_fallback {
                raw::glBindTexture(GL_TEXTURE_2D, self.fallback_white_tex);
            }

            (p.uniform_matrix_4fv)(u.modelview, 1, 0, self.modelview.top().as_ptr());
            (p.uniform_matrix_4fv)(u.projection, 1, 0, self.projection.top().as_ptr());
            if use_texgen {
                let nmat = math::normal_matrix_3x3(self.modelview.top());
                (p.uniform_matrix_3fv)(u.normal_mat, 1, 0, nmat.as_ptr());
            }
            (p.uniform_1i)(u.texgen_s, i32::from(self.texgen_s_enabled));
            (p.uniform_1i)(u.texgen_t, i32::from(self.texgen_t_enabled));
            (p.uniform_1i)(u.clip_enabled, i32::from(self.clip_plane0_enabled));
            if self.clip_plane0_enabled {
                (p.uniform_4fv)(u.clip_plane_eye, 1, self.clip_plane0_eye.as_ptr());
            }
            (p.uniform_1f)(u.point_size, self.point_size);
            (p.uniform_1i)(u.tex_enabled, tex_enabled);
            (p.uniform_1i)(u.tex_env_mode, tex_env_mode);
            if tex_env_mode == 2 {
                (p.uniform_4fv)(u.tex_env_color, 1, self.tex_env_color.as_ptr());
            }
            (p.uniform_1i)(u.alpha_test, i32::from(self.alpha_test_enabled));
            (p.uniform_1i)(u.alpha_func, alpha_func_code);
            (p.uniform_1f)(u.alpha_ref, self.alpha_ref);
            (p.uniform_1i)(u.point_smooth, point_smooth);
            (p.uniform_1f)(u.inv_gamma, self.inv_gamma_override);

            raw::glDrawArrays(gpu_mode, 0, self.expanded_vertices.len() as c_int);

            if used_fallback {
                raw::glBindTexture(GL_TEXTURE_2D, 0);
            }
        }
    }
}
