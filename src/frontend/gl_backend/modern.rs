//! Modern OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 translation shim for GL 1.1 calls.
//!
//! Performance-critical design:
//! - Auto-batches consecutive `glBegin`/`glEnd` calls with identical GL state into a single
//!   `glDrawArrays` call (merging `GL_TRIANGLES`, `GL_QUADS`, `GL_TRIANGLE_FAN`, `GL_POLYGON`).
//! - Deduplicates no-op state transitions (`glBindTexture`, `glEnable`/`glDisable`, `glBlendFunc`,
//!   `glDepthFunc`, `glDepthMask`, matrix ops, etc.) so redundant calls neither flush nor touch GL.
//! - Uses a monotonically advancing 3 MB streaming VBO ring buffer (`glBufferSubData` at
//!   `vbo_write_offset`), orphaning via `glBufferData(..., NULL, GL_STREAM_DRAW)` **only** when the
//!   ring wraps (at most once every few frames instead of thousands of times per frame).
//! - Keeps the shim program, VAO, VBO, and `GL_TEXTURE0` permanently bound and caches every
//!   uniform value to eliminate redundant `glUniform*` traffic (critical for WebGL 2.0 / Firefox).

use std::collections::HashMap;
use std::ffi::{c_int, c_void, CStr};

use super::math::{self, Mat4, MatrixStack};
use super::raw::{self, ModernProcs};
use super::shaders::{self, ShimProgram};
use super::{
    extension_matches, GL_ALPHA_TEST, GL_ALWAYS, GL_BACK, GL_BLEND, GL_CLAMP_TO_EDGE,
    GL_CLIP_PLANE0, GL_COMBINE, GL_COMBINE_RGB, GL_CULL_FACE, GL_DEPTH_TEST, GL_DOT3_RGB,
    GL_EXTENSIONS, GL_FLOAT, GL_INTERPOLATE, GL_KEEP, GL_LESS, GL_LINES, GL_LINE_LOOP,
    GL_LINE_SMOOTH, GL_LINE_STRIP, GL_MODELVIEW, GL_MODELVIEW_MATRIX, GL_MODULATE, GL_NEAREST,
    GL_NUM_EXTENSIONS, GL_ONE, GL_POINTS, GL_POINT_SMOOTH, GL_POLYGON, GL_POLYGON_OFFSET_FILL,
    GL_PROJECTION, GL_PROJECTION_MATRIX, GL_QUADS, GL_RGBA, GL_RGBA8, GL_STENCIL_TEST,
    GL_TEXTURE_2D, GL_TEXTURE_ENV_COLOR, GL_TEXTURE_ENV_MODE, GL_TEXTURE_GEN_S, GL_TEXTURE_GEN_T,
    GL_TEXTURE_MAG_FILTER, GL_TEXTURE_MIN_FILTER, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T,
    GL_TRIANGLES, GL_TRIANGLE_FAN, GL_TRIANGLE_STRIP, GL_UNSIGNED_BYTE, GL_VIEWPORT, GL_ZERO,
};

const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_STREAM_DRAW: u32 = 0x88E0;
const GL_TEXTURE0: u32 = 0x84C0;
const GL_ALIASED_LINE_WIDTH_RANGE: u32 = 0x846E;
const GL_CCW: u32 = 0x0901;
#[cfg(not(target_os = "emscripten"))]
const GL_PROGRAM_POINT_SIZE: u32 = 0x8642;

const INITIAL_VBO_VERTICES: usize = 65_536; // 65,536 * 48 B = 3 MiB streaming ring buffer

#[repr(C)]
#[derive(Clone, Copy)]
struct ShimVertex {
    pos: [f32; 3],    // location 0, offset 0
    uv: [f32; 2],     // location 1, offset 12
    color: [f32; 4],  // location 2, offset 20
    normal: [f32; 3], // location 3, offset 36
}

const VERTEX_BYTES: usize = std::mem::size_of::<ShimVertex>();

#[derive(Clone, Copy, Default)]
struct TextureMeta {
    widths: [c_int; 16],
    heights: [c_int; 16],
}

/// Cached GPU uniform values so we only issue `glUniform*` when a value actually changed.
struct UniformCache {
    initialized: bool,
    modelview: Mat4,
    projection: Mat4,
    normal_mat_mv: Mat4,
    normal_mat_valid: bool,
    texgen_s: i32,
    texgen_t: i32,
    clip_enabled: i32,
    clip_plane_eye: [f32; 4],
    point_size: f32,
    tex_enabled: i32,
    tex_env_mode: i32,
    tex_env_color: [f32; 4],
    alpha_test: i32,
    alpha_func: i32,
    alpha_ref: f32,
    point_smooth: i32,
    inv_gamma: f32,
}

impl Default for UniformCache {
    fn default() -> Self {
        Self {
            initialized: false,
            modelview: [f32::NAN; 16],
            projection: [f32::NAN; 16],
            normal_mat_mv: [f32::NAN; 16],
            normal_mat_valid: false,
            texgen_s: -1,
            texgen_t: -1,
            clip_enabled: -1,
            clip_plane_eye: [f32::NAN; 4],
            point_size: f32::NAN,
            tex_enabled: -1,
            tex_env_mode: -1,
            tex_env_color: [f32::NAN; 4],
            alpha_test: -1,
            alpha_func: -1,
            alpha_ref: f32::NAN,
            point_smooth: -1,
            inv_gamma: f32::NAN,
        }
    }
}

pub(crate) struct ModernGlState {
    procs: ModernProcs,
    shader: ShimProgram,
    vao: u32,
    vbo: u32,
    vbo_capacity_verts: usize,
    vbo_write_vert: usize,
    fallback_white_tex: u32,
    line_width_range: [f32; 2],

    // Cached GPU-side state (for redundant call elision & auto-batching)
    viewport: [c_int; 4],
    bound_tex_2d: u32,
    gpu_bound_tex_2d: u32,
    tex_meta: HashMap<u32, TextureMeta>,

    cap_depth_test: bool,
    cap_blend: bool,
    cap_stencil_test: bool,
    cap_cull_face: bool,
    cap_polygon_offset_fill: bool,
    cap_line_smooth: bool,
    blend_src: u32,
    blend_dst: u32,
    depth_func: u32,
    depth_mask: bool,
    color_mask: [bool; 4],
    polygon_offset: [f32; 2],
    stencil_func: (u32, c_int, u32),
    stencil_op: (u32, u32, u32),
    stencil_mask: u32,
    cull_face: u32,
    front_face: u32,
    line_width: f32,

    // Emulated GL 1.1 state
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

    uniform_cache: UniformCache,

    // Immediate-mode vertex assembly & auto-batching
    in_begin: bool,
    primitive_mode: u32,
    batch_gpu_mode: u32,
    begin_start_vert: usize,
    quad_buf: [ShimVertex; 4],
    quad_len: usize,
    fan_v0: Option<ShimVertex>,
    fan_prev: Option<ShimVertex>,

    cur_color: [f32; 4],
    cur_uv: [f32; 2],
    cur_normal: [f32; 3],
    pending_vertices: Vec<ShimVertex>,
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
        let vbo_capacity_verts = INITIAL_VBO_VERTICES;
        let initial_cap_bytes = vbo_capacity_verts * VERTEX_BYTES;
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
                initial_cap_bytes as isize,
                std::ptr::null(),
                GL_STREAM_DRAW,
            );

            let stride = VERTEX_BYTES as c_int;
            (procs.enable_vertex_attrib_array)(0);
            (procs.vertex_attrib_pointer)(0, 3, GL_FLOAT, 0, stride, std::ptr::null());
            (procs.enable_vertex_attrib_array)(1);
            (procs.vertex_attrib_pointer)(1, 2, GL_FLOAT, 0, stride, 12usize as *const c_void);
            (procs.enable_vertex_attrib_array)(2);
            (procs.vertex_attrib_pointer)(2, 4, GL_FLOAT, 0, stride, 20usize as *const c_void);
            (procs.enable_vertex_attrib_array)(3);
            (procs.vertex_attrib_pointer)(3, 3, GL_FLOAT, 0, stride, 36usize as *const c_void);

            (procs.use_program)(shader.program);
            (procs.active_texture)(GL_TEXTURE0);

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

        let dummy_vert = ShimVertex {
            pos: [0.0; 3],
            uv: [0.0; 2],
            color: [1.0; 4],
            normal: [0.0, 0.0, 1.0],
        };

        Ok(Self {
            procs,
            shader,
            vao,
            vbo,
            vbo_capacity_verts,
            vbo_write_vert: 0,
            fallback_white_tex,
            line_width_range,
            viewport,
            bound_tex_2d: 0,
            gpu_bound_tex_2d: fallback_white_tex,
            tex_meta: HashMap::new(),
            cap_depth_test: false,
            cap_blend: false,
            cap_stencil_test: false,
            cap_cull_face: false,
            cap_polygon_offset_fill: false,
            cap_line_smooth: false,
            blend_src: GL_ONE,
            blend_dst: GL_ZERO,
            depth_func: GL_LESS,
            depth_mask: true,
            color_mask: [true, true, true, true],
            polygon_offset: [0.0, 0.0],
            stencil_func: (GL_ALWAYS, 0, !0),
            stencil_op: (GL_KEEP, GL_KEEP, GL_KEEP),
            stencil_mask: !0,
            cull_face: GL_BACK,
            front_face: GL_CCW,
            line_width: 1.0,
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
            uniform_cache: UniformCache::default(),
            in_begin: false,
            primitive_mode: GL_TRIANGLES,
            batch_gpu_mode: GL_TRIANGLES,
            begin_start_vert: 0,
            quad_buf: [dummy_vert; 4],
            quad_len: 0,
            fan_v0: None,
            fan_prev: None,
            cur_color: [1.0, 1.0, 1.0, 1.0],
            cur_uv: [0.0, 0.0],
            cur_normal: [0.0, 0.0, 1.0],
            pending_vertices: Vec::with_capacity(4096),
        })
    }

    pub(crate) unsafe fn destroy(&mut self) {
        unsafe { self.flush() };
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

    /// Flushes any queued vertices to the streaming ring VBO in a single `glDrawArrays`.
    pub(crate) unsafe fn flush(&mut self) {
        if self.pending_vertices.is_empty() {
            return;
        }
        let vert_count = self.pending_vertices.len();
        let byte_len = vert_count * VERTEX_BYTES;
        let u = &self.shader.uniforms;
        let p = &self.procs;
        let uc = &mut self.uniform_cache;

        let tex_enabled = i32::from(self.texture_2d_enabled && self.bound_tex_2d != 0);
        let tex_env_mode = if self.tex_env_mode == GL_COMBINE && self.combine_rgb == GL_DOT3_RGB {
            1
        } else if self.tex_env_mode == GL_COMBINE && self.combine_rgb == GL_INTERPOLATE {
            2
        } else {
            0
        };
        let alpha_func_code = self.alpha_func.saturating_sub(0x0200).min(7) as c_int;
        let point_smooth = i32::from(self.batch_gpu_mode == GL_POINTS && self.point_smooth_enabled);
        let texgen_s = i32::from(self.texgen_s_enabled);
        let texgen_t = i32::from(self.texgen_t_enabled);
        let clip_enabled = i32::from(self.clip_plane0_enabled);
        let alpha_test = i32::from(self.alpha_test_enabled);
        let mv = *self.modelview.top();
        let proj = *self.projection.top();

        unsafe {
            // Ensure texture unit 0 always has a complete texture bound (prevents WebGL 2.0 warnings).
            let desired_gpu_tex = if self.bound_tex_2d != 0 {
                self.bound_tex_2d
            } else {
                self.fallback_white_tex
            };
            if self.gpu_bound_tex_2d != desired_gpu_tex {
                raw::glBindTexture(GL_TEXTURE_2D, desired_gpu_tex);
                self.gpu_bound_tex_2d = desired_gpu_tex;
            }

            // Ring-buffer sub-allocation: orphan ONLY when wrapping or growing.
            if vert_count > self.vbo_capacity_verts {
                self.vbo_capacity_verts = vert_count.next_power_of_two().max(INITIAL_VBO_VERTICES);
                self.vbo_write_vert = 0;
                (p.buffer_data)(
                    GL_ARRAY_BUFFER,
                    (self.vbo_capacity_verts * VERTEX_BYTES) as isize,
                    std::ptr::null(),
                    GL_STREAM_DRAW,
                );
            } else if self.vbo_write_vert + vert_count > self.vbo_capacity_verts {
                self.vbo_write_vert = 0;
                (p.buffer_data)(
                    GL_ARRAY_BUFFER,
                    (self.vbo_capacity_verts * VERTEX_BYTES) as isize,
                    std::ptr::null(),
                    GL_STREAM_DRAW,
                );
            }

            let byte_offset = (self.vbo_write_vert * VERTEX_BYTES) as isize;
            (p.buffer_sub_data)(
                GL_ARRAY_BUFFER,
                byte_offset,
                byte_len as isize,
                self.pending_vertices.as_ptr().cast(),
            );

            // Upload only uniforms whose values changed since the last draw.
            if !uc.initialized || uc.modelview != mv {
                (p.uniform_matrix_4fv)(u.modelview, 1, 0, mv.as_ptr());
                uc.modelview = mv;
            }
            if !uc.initialized || uc.projection != proj {
                (p.uniform_matrix_4fv)(u.projection, 1, 0, proj.as_ptr());
                uc.projection = proj;
            }
            if (texgen_s != 0 || texgen_t != 0) && (!uc.normal_mat_valid || uc.normal_mat_mv != mv) {
                let nmat = math::normal_matrix_3x3(&mv);
                (p.uniform_matrix_3fv)(u.normal_mat, 1, 0, nmat.as_ptr());
                uc.normal_mat_mv = mv;
                uc.normal_mat_valid = true;
            }
            if uc.texgen_s != texgen_s {
                (p.uniform_1i)(u.texgen_s, texgen_s);
                uc.texgen_s = texgen_s;
            }
            if uc.texgen_t != texgen_t {
                (p.uniform_1i)(u.texgen_t, texgen_t);
                uc.texgen_t = texgen_t;
            }
            if uc.clip_enabled != clip_enabled {
                (p.uniform_1i)(u.clip_enabled, clip_enabled);
                uc.clip_enabled = clip_enabled;
            }
            if clip_enabled != 0 && uc.clip_plane_eye != self.clip_plane0_eye {
                (p.uniform_4fv)(u.clip_plane_eye, 1, self.clip_plane0_eye.as_ptr());
                uc.clip_plane_eye = self.clip_plane0_eye;
            }
            if uc.point_size != self.point_size {
                (p.uniform_1f)(u.point_size, self.point_size);
                uc.point_size = self.point_size;
            }
            if uc.tex_enabled != tex_enabled {
                (p.uniform_1i)(u.tex_enabled, tex_enabled);
                uc.tex_enabled = tex_enabled;
            }
            if uc.tex_env_mode != tex_env_mode {
                (p.uniform_1i)(u.tex_env_mode, tex_env_mode);
                uc.tex_env_mode = tex_env_mode;
            }
            if tex_env_mode == 2 && uc.tex_env_color != self.tex_env_color {
                (p.uniform_4fv)(u.tex_env_color, 1, self.tex_env_color.as_ptr());
                uc.tex_env_color = self.tex_env_color;
            }
            if uc.alpha_test != alpha_test {
                (p.uniform_1i)(u.alpha_test, alpha_test);
                uc.alpha_test = alpha_test;
            }
            if alpha_test != 0 {
                if uc.alpha_func != alpha_func_code {
                    (p.uniform_1i)(u.alpha_func, alpha_func_code);
                    uc.alpha_func = alpha_func_code;
                }
                if uc.alpha_ref != self.alpha_ref {
                    (p.uniform_1f)(u.alpha_ref, self.alpha_ref);
                    uc.alpha_ref = self.alpha_ref;
                }
            }
            if uc.point_smooth != point_smooth {
                (p.uniform_1i)(u.point_smooth, point_smooth);
                uc.point_smooth = point_smooth;
            }
            if uc.inv_gamma != self.inv_gamma_override {
                (p.uniform_1f)(u.inv_gamma, self.inv_gamma_override);
                uc.inv_gamma = self.inv_gamma_override;
            }
            uc.initialized = true;

            raw::glDrawArrays(
                self.batch_gpu_mode,
                self.vbo_write_vert as c_int,
                vert_count as c_int,
            );
        }

        self.vbo_write_vert += vert_count;
        self.pending_vertices.clear();
    }

    pub(crate) fn set_viewport(&mut self, x: c_int, y: c_int, w: c_int, h: c_int) {
        let vp = [x, y, w, h];
        if self.viewport == vp {
            return;
        }
        unsafe { self.flush() };
        self.viewport = vp;
        unsafe { raw::glViewport(x, y, w, h) };
    }

    pub(crate) fn bind_texture(&mut self, target: u32, texture: u32) {
        if target == GL_TEXTURE_2D {
            if self.bound_tex_2d == texture {
                return;
            }
            unsafe { self.flush() };
            self.bound_tex_2d = texture;
            let gpu_tex = if texture != 0 { texture } else { self.fallback_white_tex };
            if self.gpu_bound_tex_2d != gpu_tex {
                unsafe { raw::glBindTexture(GL_TEXTURE_2D, gpu_tex) };
                self.gpu_bound_tex_2d = gpu_tex;
            }
        } else {
            unsafe {
                self.flush();
                raw::glBindTexture(target, texture);
            }
        }
    }

    pub(crate) unsafe fn delete_textures(&mut self, n: c_int, textures: *const u32) {
        unsafe { self.flush() };
        if n > 0 && !textures.is_null() {
            let slice = unsafe { std::slice::from_raw_parts(textures, n as usize) };
            for &id in slice {
                self.tex_meta.remove(&id);
                if self.bound_tex_2d == id {
                    self.bound_tex_2d = 0;
                }
                if self.gpu_bound_tex_2d == id {
                    self.gpu_bound_tex_2d = 0;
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
            GL_DEPTH_TEST => {
                if self.cap_depth_test == enable { return; }
                unsafe { self.flush() };
                self.cap_depth_test = enable;
                unsafe { if enable { raw::glEnable(cap) } else { raw::glDisable(cap) } };
            }
            GL_BLEND => {
                if self.cap_blend == enable { return; }
                unsafe { self.flush() };
                self.cap_blend = enable;
                unsafe { if enable { raw::glEnable(cap) } else { raw::glDisable(cap) } };
            }
            GL_STENCIL_TEST => {
                if self.cap_stencil_test == enable { return; }
                unsafe { self.flush() };
                self.cap_stencil_test = enable;
                unsafe { if enable { raw::glEnable(cap) } else { raw::glDisable(cap) } };
            }
            GL_CULL_FACE => {
                if self.cap_cull_face == enable { return; }
                unsafe { self.flush() };
                self.cap_cull_face = enable;
                unsafe { if enable { raw::glEnable(cap) } else { raw::glDisable(cap) } };
            }
            GL_POLYGON_OFFSET_FILL => {
                if self.cap_polygon_offset_fill == enable { return; }
                unsafe { self.flush() };
                self.cap_polygon_offset_fill = enable;
                unsafe { if enable { raw::glEnable(cap) } else { raw::glDisable(cap) } };
            }
            GL_TEXTURE_2D => {
                if self.texture_2d_enabled == enable { return; }
                unsafe { self.flush() };
                self.texture_2d_enabled = enable;
            }
            GL_ALPHA_TEST => {
                if self.alpha_test_enabled == enable { return; }
                unsafe { self.flush() };
                self.alpha_test_enabled = enable;
            }
            GL_CLIP_PLANE0 => {
                if self.clip_plane0_enabled == enable { return; }
                unsafe { self.flush() };
                self.clip_plane0_enabled = enable;
            }
            GL_TEXTURE_GEN_S => {
                if self.texgen_s_enabled == enable { return; }
                unsafe { self.flush() };
                self.texgen_s_enabled = enable;
            }
            GL_TEXTURE_GEN_T => {
                if self.texgen_t_enabled == enable { return; }
                unsafe { self.flush() };
                self.texgen_t_enabled = enable;
            }
            GL_POINT_SMOOTH => {
                if self.point_smooth_enabled == enable { return; }
                unsafe { self.flush() };
                self.point_smooth_enabled = enable;
            }
            GL_LINE_SMOOTH => {
                if self.cap_line_smooth == enable { return; }
                unsafe { self.flush() };
                self.cap_line_smooth = enable;
                #[cfg(not(target_os = "emscripten"))]
                unsafe {
                    if enable { raw::glEnable(cap) } else { raw::glDisable(cap) };
                }
            }
            _ => {}
        }
    }

    pub(crate) fn set_blend_func(&mut self, sfactor: u32, dfactor: u32) {
        if self.blend_src == sfactor && self.blend_dst == dfactor {
            return;
        }
        unsafe { self.flush() };
        self.blend_src = sfactor;
        self.blend_dst = dfactor;
        unsafe { raw::glBlendFunc(sfactor, dfactor) };
    }

    pub(crate) fn set_depth_func(&mut self, func: u32) {
        if self.depth_func == func {
            return;
        }
        unsafe { self.flush() };
        self.depth_func = func;
        unsafe { raw::glDepthFunc(func) };
    }

    pub(crate) fn set_depth_mask(&mut self, flag: u8) {
        let enabled = flag != 0;
        if self.depth_mask == enabled {
            return;
        }
        unsafe { self.flush() };
        self.depth_mask = enabled;
        unsafe { raw::glDepthMask(flag) };
    }

    pub(crate) fn set_polygon_offset(&mut self, factor: f32, units: f32) {
        let next = [factor, units];
        if self.polygon_offset == next {
            return;
        }
        unsafe { self.flush() };
        self.polygon_offset = next;
        unsafe { raw::glPolygonOffset(factor, units) };
    }

    pub(crate) fn set_color_mask(&mut self, r: u8, g: u8, b: u8, a: u8) {
        let next = [r != 0, g != 0, b != 0, a != 0];
        if self.color_mask == next {
            return;
        }
        unsafe { self.flush() };
        self.color_mask = next;
        unsafe { raw::glColorMask(r, g, b, a) };
    }

    pub(crate) fn set_stencil_func(&mut self, func: u32, r#ref: c_int, mask: u32) {
        let next = (func, r#ref, mask);
        if self.stencil_func == next {
            return;
        }
        unsafe { self.flush() };
        self.stencil_func = next;
        unsafe { raw::glStencilFunc(func, r#ref, mask) };
    }

    pub(crate) fn set_stencil_op(&mut self, fail: u32, zfail: u32, zpass: u32) {
        let next = (fail, zfail, zpass);
        if self.stencil_op == next {
            return;
        }
        unsafe { self.flush() };
        self.stencil_op = next;
        unsafe { raw::glStencilOp(fail, zfail, zpass) };
    }

    pub(crate) fn set_stencil_mask(&mut self, mask: u32) {
        if self.stencil_mask == mask {
            return;
        }
        unsafe { self.flush() };
        self.stencil_mask = mask;
        unsafe { raw::glStencilMask(mask) };
    }

    pub(crate) fn set_cull_face(&mut self, mode: u32) {
        if self.cull_face == mode {
            return;
        }
        unsafe { self.flush() };
        self.cull_face = mode;
        unsafe { raw::glCullFace(mode) };
    }

    pub(crate) fn set_front_face(&mut self, mode: u32) {
        if self.front_face == mode {
            return;
        }
        unsafe { self.flush() };
        self.front_face = mode;
        unsafe { raw::glFrontFace(mode) };
    }

    pub(crate) fn set_alpha_func(&mut self, func: u32, reference: f32) {
        if self.alpha_func == func && self.alpha_ref == reference {
            return;
        }
        unsafe { self.flush() };
        self.alpha_func = func;
        self.alpha_ref = reference;
    }

    pub(crate) fn set_tex_env_i(&mut self, pname: u32, param: c_int) {
        match pname {
            GL_TEXTURE_ENV_MODE => {
                if self.tex_env_mode != param {
                    unsafe { self.flush() };
                    self.tex_env_mode = param;
                }
            }
            GL_COMBINE_RGB => {
                if self.combine_rgb != param {
                    unsafe { self.flush() };
                    self.combine_rgb = param;
                }
            }
            _ => {}
        }
    }

    pub(crate) unsafe fn set_tex_env_fv(&mut self, pname: u32, params: *const f32) {
        if pname == GL_TEXTURE_ENV_COLOR && !params.is_null() {
            let s = unsafe { std::slice::from_raw_parts(params, 4) };
            let next = [s[0], s[1], s[2], s[3]];
            if self.tex_env_color != next {
                unsafe { self.flush() };
                self.tex_env_color = next;
            }
        }
    }

    pub(crate) unsafe fn set_clip_plane(&mut self, plane: u32, equation: *const f64) {
        if plane == GL_CLIP_PLANE0 && !equation.is_null() {
            let eq = unsafe { std::slice::from_raw_parts(equation, 4) };
            let next = math::transform_plane_to_eye(
                self.modelview.top(),
                [eq[0], eq[1], eq[2], eq[3]],
            );
            if self.clip_plane0_eye != next {
                unsafe { self.flush() };
                self.clip_plane0_eye = next;
            }
        }
    }

    pub(crate) fn set_point_size(&mut self, size: f32) {
        let clamped = size.max(1.0);
        if self.point_size == clamped {
            return;
        }
        unsafe { self.flush() };
        self.point_size = clamped;
    }

    pub(crate) fn set_line_width(&mut self, width: f32) {
        let clamped = width.clamp(self.line_width_range[0], self.line_width_range[1]);
        if self.line_width == clamped {
            return;
        }
        unsafe { self.flush() };
        self.line_width = clamped;
        unsafe { raw::glLineWidth(clamped) };
    }

    pub(crate) fn set_gamma_override(&mut self, inv_gamma: f32) {
        if self.inv_gamma_override == inv_gamma {
            return;
        }
        unsafe { self.flush() };
        self.inv_gamma_override = inv_gamma;
    }

    fn active_stack(&self) -> &MatrixStack {
        if self.matrix_mode == GL_PROJECTION {
            &self.projection
        } else {
            &self.modelview
        }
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
        if *self.active_stack().top() == math::IDENTITY {
            return;
        }
        unsafe { self.flush() };
        self.active_stack_mut().load_identity();
    }

    pub(crate) fn push_matrix(&mut self) {
        // Pushing copies the current top without changing it — no flush needed.
        self.active_stack_mut().push();
    }

    pub(crate) fn pop_matrix(&mut self) {
        let prev = *self.active_stack().top();
        let will_change = {
            // Peek without mutating first: only flush if top changes.
            let mut changed = false;
            if !self.pending_vertices.is_empty() {
                changed = true;
            }
            changed
        };
        if will_change {
            // Pop into a temporary check: flush only if the restored matrix differs from `prev`.
            self.active_stack_mut().pop();
            let restored = *self.active_stack().top();
            if restored != prev {
                // Temporarily put `prev` back so the queued batch renders with `prev`!
                self.active_stack_mut().push();
                self.active_stack_mut().load_identity();
                self.active_stack_mut().mult(&prev);
                unsafe { self.flush() };
                self.active_stack_mut().pop();
            }
        } else {
            self.active_stack_mut().pop();
        }
    }

    pub(crate) fn ortho(&mut self, l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) {
        let m = math::ortho(l, r, b, t, n, f);
        if m == math::IDENTITY {
            return;
        }
        unsafe { self.flush() };
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn frustum(&mut self, l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) {
        let m = math::frustum(l, r, b, t, n, f);
        if m == math::IDENTITY {
            return;
        }
        unsafe { self.flush() };
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn translate(&mut self, x: f32, y: f32, z: f32) {
        if x == 0.0 && y == 0.0 && z == 0.0 {
            return;
        }
        unsafe { self.flush() };
        let m = math::translate(x, y, z);
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn rotate(&mut self, angle: f32, x: f32, y: f32, z: f32) {
        if angle == 0.0 {
            return;
        }
        unsafe { self.flush() };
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
        if m == math::IDENTITY {
            return;
        }
        unsafe { self.flush() };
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

    pub(crate) fn begin(&mut self, mode: u32) {
        let gpu_mode = match mode {
            GL_POINTS => GL_POINTS,
            GL_LINES => GL_LINES,
            GL_LINE_LOOP => GL_LINE_LOOP,
            GL_LINE_STRIP => GL_LINE_STRIP,
            GL_TRIANGLES | GL_QUADS | GL_TRIANGLE_FAN | GL_POLYGON => GL_TRIANGLES,
            GL_TRIANGLE_STRIP => GL_TRIANGLE_STRIP,
            _ => return,
        };
        let non_mergeable = matches!(mode, GL_LINE_LOOP | GL_LINE_STRIP | GL_TRIANGLE_STRIP);
        if !self.pending_vertices.is_empty()
            && (non_mergeable
                || self.batch_gpu_mode != gpu_mode
                || self.pending_vertices.len() >= INITIAL_VBO_VERTICES / 2)
        {
            unsafe { self.flush() };
        }
        self.primitive_mode = mode;
        self.batch_gpu_mode = gpu_mode;
        self.begin_start_vert = self.pending_vertices.len();
        self.quad_len = 0;
        self.fan_v0 = None;
        self.fan_prev = None;
        self.in_begin = true;
    }

    pub(crate) fn vertex3f(&mut self, x: f32, y: f32, z: f32) {
        if !self.in_begin {
            return;
        }
        let v = ShimVertex {
            pos: [x, y, z],
            uv: self.cur_uv,
            color: self.cur_color,
            normal: self.cur_normal,
        };
        match self.primitive_mode {
            GL_QUADS => {
                self.quad_buf[self.quad_len] = v;
                self.quad_len += 1;
                if self.quad_len == 4 {
                    let q = self.quad_buf;
                    self.pending_vertices.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
                    self.quad_len = 0;
                }
            }
            GL_TRIANGLE_FAN | GL_POLYGON => {
                if let Some(v0) = self.fan_v0 {
                    if let Some(prev) = self.fan_prev {
                        self.pending_vertices.extend_from_slice(&[v0, prev, v]);
                    }
                    self.fan_prev = Some(v);
                } else {
                    self.fan_v0 = Some(v);
                }
            }
            _ => {
                self.pending_vertices.push(v);
            }
        }
    }

    pub(crate) unsafe fn end(&mut self) {
        if !self.in_begin {
            return;
        }
        self.in_begin = false;
        let added = self.pending_vertices.len() - self.begin_start_vert;
        match self.primitive_mode {
            GL_TRIANGLES => {
                let rem = added % 3;
                if rem != 0 {
                    self.pending_vertices.truncate(self.pending_vertices.len() - rem);
                }
            }
            GL_LINES => {
                let rem = added & 1;
                if rem != 0 {
                    self.pending_vertices.truncate(self.pending_vertices.len() - rem);
                }
            }
            GL_LINE_LOOP | GL_LINE_STRIP | GL_TRIANGLE_STRIP => {
                unsafe { self.flush() };
            }
            _ => {}
        }
    }
}
