//! Modern OpenGL 3.3 Core / GLES 3.0 / WebGL 2.0 translation shim for GL 1.1 calls.
//!
//! Architecture for high throughput on both desktop GL 3.3 Core and Firefox WebGL 2.0:
//! - **Single-Upload Deferred Command Queue:** Vertices across all draws between true GPU
//!   barriers (`glClear`, `glReadPixels`, texture uploads, FBO switches, buffer swaps) accumulate
//!   in one contiguous `staged_vertices` buffer while state diffs + draws record into a compact
//!   `commands` queue. At the barrier, **one** VBO orphan + **one** `glBufferSubData` uploads the
//!   entire pass (eliminating thousands of busy-VBO `glBufferSubData` stalls per frame).
//! - **Auto-batching & Lazy State Emission:** Consecutive `glBegin`/`glEnd` calls with matching
//!   state merge into a single `Cmd::Draw`. State changes that never precede a draw emit zero
//!   GPU commands.
//! - **Single-pass dual-texture lightmaps:** Texture unit 1 (`u_lightmap`) lets opaque world
//!   surfaces combine diffuse + lightmap in one draw call with zero blend/depth thrashing.

mod matrix;
mod state;

use std::collections::HashMap;
use std::ffi::{c_int, c_void, CStr};

use super::math::{self, Mat4, MatrixStack};
use super::raw::{self, ModernProcs};
use super::shaders::{self, ShimProgram};
use super::{
    extension_matches, GL_ALPHA_TEST, GL_ALWAYS, GL_BACK, GL_BLEND, GL_CLAMP_TO_EDGE,
    GL_CLIP_PLANE0, GL_COMBINE, GL_COMBINE_RGB, GL_CULL_FACE, GL_DEPTH_TEST,
    GL_EXTENSIONS, GL_FLOAT, GL_INTERPOLATE, GL_KEEP, GL_LESS, GL_LINES, GL_LINE_LOOP,
    GL_LINE_SMOOTH, GL_LINE_STRIP, GL_MODELVIEW, GL_MODELVIEW_MATRIX, GL_MODULATE, GL_NEAREST,
    GL_NUM_EXTENSIONS, GL_ONE, GL_POINTS, GL_POINT_SMOOTH, GL_POLYGON, GL_POLYGON_OFFSET_FILL,
    GL_PROJECTION, GL_PROJECTION_MATRIX, GL_QUADS, GL_RGBA, GL_RGBA8, GL_STENCIL_TEST,
    GL_TEXTURE_2D, GL_TEXTURE_ENV_MODE,
    GL_TEXTURE_MAG_FILTER, GL_TEXTURE_MIN_FILTER, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T,
    GL_TRIANGLES, GL_TRIANGLE_FAN, GL_TRIANGLE_STRIP, GL_UNSIGNED_BYTE, GL_VIEWPORT, GL_ZERO,
};

const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_STREAM_DRAW: u32 = 0x88E0;
const GL_TEXTURE0: u32 = 0x84C0;
const GL_TEXTURE1: u32 = 0x84C1;
const GL_ALIASED_LINE_WIDTH_RANGE: u32 = 0x846E;
const GL_CCW: u32 = 0x0901;
#[cfg(not(target_os = "emscripten"))]
const GL_PROGRAM_POINT_SIZE: u32 = 0x8642;

const INITIAL_VBO_VERTICES: usize = 65_536;
const MAX_STAGED_VERTICES: usize = 262_144;

// Sphere-map passes supply explicit UVs in the original entity axes,
// so the GPU needs no per-vertex normal.
#[repr(C)]
#[derive(Clone, Copy)]
struct ShimVertex {
    pos: [f32; 3],    // location 0, offset 0
    uv: [f32; 2],     // location 1, offset 12
    color: [f32; 4],  // location 2, offset 20
    lm_uv: [f32; 2],  // location 3, offset 36
}

const VERTEX_BYTES: usize = std::mem::size_of::<ShimVertex>();

#[derive(Clone, Copy, Default)]
struct TextureMeta {
    widths: [c_int; 16],
    heights: [c_int; 16],
    clamp_border_s: bool,
    clamp_border_t: bool,
}

#[derive(Clone, Copy)]
enum Cmd {
    Draw { mode: u32, first: c_int, count: c_int },
    Viewport([c_int; 4]),
    BindTex0(u32),
    BindTex1(u32),
    Cap(u32, bool),
    BlendFunc(u32, u32),
    DepthFunc(u32),
    DepthRange(f64, f64),
    DepthMask(u8),
    PolygonOffset(f32, f32),
    ColorMask(u8, u8, u8, u8),
    StencilFunc(u32, c_int, u32),
    StencilOp(u32, u32, u32),
    StencilMask(u32),
    CullFace(u32),
    FrontFace(u32),
    LineWidth(f32),
    SetModelView(u32),
    SetMvp(u32),
    SetClipEnabled(i32),
    SetClipPlane(u32),
    SetPointSize(f32),
    SetTexEnabled(i32),
    SetTexClamp(i32),
    SetLmEnabled(i32),
    SetTexEnvMode(i32),
    SetAlpha(i32, i32, f32),
    SetPointSmooth(i32),
    SetInvGamma(f32),
}

/// Snapshot of GPU pipeline + uniform state used to diff logical state against last emitted commands.
#[derive(Clone, Copy)]
struct PipelineState {
    viewport: [c_int; 4],
    gpu_tex0: u32,
    gpu_tex1: u32,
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

    // Shader uniform state
    uniforms_initialized: bool,
    modelview: Mat4,
    projection: Mat4,
    clip_enabled: i32,
    clip_plane_eye: [f32; 4],
    point_size: f32,
    tex_enabled: i32,
    tex_clamp: i32,
    lm_enabled: i32,
    tex_env_mode: i32,
    alpha_test: i32,
    alpha_func: i32,
    alpha_ref: f32,
    point_smooth: i32,
    inv_gamma: f32,
}

#[derive(Default)]
struct FrameStats {
    enabled: bool,
    frames: u64,
    uploads: u64,
    draws: u64,
    verts: u64,
    cmds: u64,
    last_report: Option<std::time::Instant>,
}

pub(crate) struct ModernGlState {
    procs: ModernProcs,
    shader: ShimProgram,
    vao: u32,
    vbo: u32,
    vbo_capacity_verts: usize,
    fallback_white_tex: u32,
    line_width_range: [f32; 2],

    // Logical state set by GL callers
    viewport: [c_int; 4],
    bound_tex_2d: u32,
    bound_lm_tex: u32,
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

    matrix_mode: u32,
    modelview: MatrixStack,
    projection: MatrixStack,

    texture_2d_enabled: bool,
    alpha_test_enabled: bool,
    alpha_func: u32,
    alpha_ref: f32,

    tex_env_mode: c_int,
    combine_rgb: c_int,

    clip_plane0_enabled: bool,
    clip_plane0_eye: [f32; 4],

    point_size: f32,
    point_smooth_enabled: bool,
    inv_gamma_override: f32,

    // Emitted / GPU-side tracked state
    emitted: PipelineState,

    // Deferred single-upload command queue
    staged_vertices: Vec<ShimVertex>,
    staged_mats: Vec<Mat4>,
    staged_vec4s: Vec<[f32; 4]>,
    commands: Vec<Cmd>,
    pending_draw_start: usize,
    pending_draw_mode: u32,

    // Immediate-mode vertex assembly
    in_begin: bool,
    primitive_mode: u32,
    begin_start_vert: usize,
    quad_buf: [ShimVertex; 4],
    quad_len: usize,
    fan_v0: Option<ShimVertex>,
    fan_prev: Option<ShimVertex>,

    cur_color: [f32; 4],
    cur_uv: [f32; 2],
    cur_lm_uv: [f32; 2],

    stats: FrameStats,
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
            for (location, count, offset) in [
                (0, 3, std::mem::offset_of!(ShimVertex, pos)),
                (1, 2, std::mem::offset_of!(ShimVertex, uv)),
                (2, 4, std::mem::offset_of!(ShimVertex, color)),
                (3, 2, std::mem::offset_of!(ShimVertex, lm_uv)),
            ] {
                (procs.enable_vertex_attrib_array)(location);
                (procs.vertex_attrib_pointer)(
                    location, count, GL_FLOAT, 0, stride, offset as *const c_void,
                );
            }

            (procs.use_program)(shader.program);

            #[cfg(not(target_os = "emscripten"))]
            {
                // Desktop GL 3.3 Core ignores gl_PointSize in vertex shaders unless enabled.
                raw::glEnable(GL_PROGRAM_POINT_SIZE);
            }
        }

        // 1x1 white fallback texture bound to both unit 0 and unit 1 so WebGL 2.0 never warns
        // about unbound/incomplete samplers.
        let mut fallback_white_tex = 0u32;
        let white_px: [u8; 4] = [255, 255, 255, 255];
        unsafe {
            (procs.active_texture)(GL_TEXTURE0);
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
            (procs.active_texture)(GL_TEXTURE1);
            raw::glBindTexture(GL_TEXTURE_2D, fallback_white_tex);
            (procs.active_texture)(GL_TEXTURE0);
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

        let emitted = PipelineState {
            viewport,
            gpu_tex0: fallback_white_tex,
            gpu_tex1: fallback_white_tex,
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
            uniforms_initialized: false,
            modelview: [f32::NAN; 16],
            projection: [f32::NAN; 16],
            clip_enabled: -1,
            clip_plane_eye: [f32::NAN; 4],
            point_size: f32::NAN,
            tex_enabled: -1,
            tex_clamp: -1,
            lm_enabled: -1,
            tex_env_mode: -1,
            alpha_test: -1,
            alpha_func: -1,
            alpha_ref: f32::NAN,
            point_smooth: -1,
            inv_gamma: f32::NAN,
        };

        let dummy_vert = ShimVertex {
            pos: [0.0; 3],
            uv: [0.0; 2],
            color: [1.0; 4],
            lm_uv: [0.0; 2],
        };

        let stats_enabled = std::env::var("SHINE_GL_STATS")
            .ok()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

        Ok(Self {
            procs,
            shader,
            vao,
            vbo,
            vbo_capacity_verts,
            fallback_white_tex,
            line_width_range,
            viewport,
            bound_tex_2d: 0,
            bound_lm_tex: 0,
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
            clip_plane0_enabled: false,
            clip_plane0_eye: [0.0, 0.0, 0.0, 1.0],
            point_size: 1.0,
            point_smooth_enabled: false,
            inv_gamma_override: 1.0,
            emitted,
            staged_vertices: Vec::with_capacity(32_768),
            staged_mats: Vec::with_capacity(256),
            staged_vec4s: Vec::with_capacity(32),
            commands: Vec::with_capacity(4096),
            pending_draw_start: 0,
            pending_draw_mode: GL_TRIANGLES,
            in_begin: false,
            primitive_mode: GL_TRIANGLES,
            begin_start_vert: 0,
            quad_buf: [dummy_vert; 4],
            quad_len: 0,
            fan_v0: None,
            fan_prev: None,
            cur_color: [1.0, 1.0, 1.0, 1.0],
            cur_uv: [0.0, 0.0],
            cur_lm_uv: [0.0, 0.0],
            stats: FrameStats {
                enabled: stats_enabled,
                last_report: stats_enabled.then(std::time::Instant::now),
                ..Default::default()
            },
        })
    }

    pub(crate) unsafe fn destroy(&mut self) {
        unsafe { self.execute_queue(false) };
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

    /// Emits GPU pipeline state diff commands from `self` -> `self.emitted`.
    fn emit_gpu_pipeline_diff(&mut self) {
        let e = &mut self.emitted;
        if e.viewport != self.viewport {
            e.viewport = self.viewport;
            self.commands.push(Cmd::Viewport(self.viewport));
        }
        let desired_tex0 = if self.bound_tex_2d != 0 {
            self.bound_tex_2d
        } else {
            self.fallback_white_tex
        };
        if e.gpu_tex0 != desired_tex0 {
            e.gpu_tex0 = desired_tex0;
            self.commands.push(Cmd::BindTex0(desired_tex0));
        }
        let desired_tex1 = if self.bound_lm_tex != 0 {
            self.bound_lm_tex
        } else {
            self.fallback_white_tex
        };
        if e.gpu_tex1 != desired_tex1 {
            e.gpu_tex1 = desired_tex1;
            self.commands.push(Cmd::BindTex1(desired_tex1));
        }
        if e.cap_depth_test != self.cap_depth_test {
            e.cap_depth_test = self.cap_depth_test;
            self.commands.push(Cmd::Cap(GL_DEPTH_TEST, self.cap_depth_test));
        }
        if e.cap_blend != self.cap_blend {
            e.cap_blend = self.cap_blend;
            self.commands.push(Cmd::Cap(GL_BLEND, self.cap_blend));
        }
        if e.cap_stencil_test != self.cap_stencil_test {
            e.cap_stencil_test = self.cap_stencil_test;
            self.commands.push(Cmd::Cap(GL_STENCIL_TEST, self.cap_stencil_test));
        }
        if e.cap_cull_face != self.cap_cull_face {
            e.cap_cull_face = self.cap_cull_face;
            self.commands.push(Cmd::Cap(GL_CULL_FACE, self.cap_cull_face));
        }
        if e.cap_polygon_offset_fill != self.cap_polygon_offset_fill {
            e.cap_polygon_offset_fill = self.cap_polygon_offset_fill;
            self.commands.push(Cmd::Cap(GL_POLYGON_OFFSET_FILL, self.cap_polygon_offset_fill));
        }
        if e.cap_line_smooth != self.cap_line_smooth {
            e.cap_line_smooth = self.cap_line_smooth;
            #[cfg(not(target_os = "emscripten"))]
            self.commands.push(Cmd::Cap(GL_LINE_SMOOTH, self.cap_line_smooth));
        }
        if e.blend_src != self.blend_src || e.blend_dst != self.blend_dst {
            e.blend_src = self.blend_src;
            e.blend_dst = self.blend_dst;
            self.commands.push(Cmd::BlendFunc(self.blend_src, self.blend_dst));
        }
        if e.depth_func != self.depth_func {
            e.depth_func = self.depth_func;
            self.commands.push(Cmd::DepthFunc(self.depth_func));
        }
        if e.depth_mask != self.depth_mask {
            e.depth_mask = self.depth_mask;
            self.commands.push(Cmd::DepthMask(u8::from(self.depth_mask)));
        }
        if e.polygon_offset != self.polygon_offset {
            e.polygon_offset = self.polygon_offset;
            self.commands.push(Cmd::PolygonOffset(self.polygon_offset[0], self.polygon_offset[1]));
        }
        if e.color_mask != self.color_mask {
            e.color_mask = self.color_mask;
            self.commands.push(Cmd::ColorMask(
                u8::from(self.color_mask[0]),
                u8::from(self.color_mask[1]),
                u8::from(self.color_mask[2]),
                u8::from(self.color_mask[3]),
            ));
        }
        if e.stencil_func != self.stencil_func {
            e.stencil_func = self.stencil_func;
            self.commands.push(Cmd::StencilFunc(
                self.stencil_func.0,
                self.stencil_func.1,
                self.stencil_func.2,
            ));
        }
        if e.stencil_op != self.stencil_op {
            e.stencil_op = self.stencil_op;
            self.commands.push(Cmd::StencilOp(
                self.stencil_op.0,
                self.stencil_op.1,
                self.stencil_op.2,
            ));
        }
        if e.stencil_mask != self.stencil_mask {
            e.stencil_mask = self.stencil_mask;
            self.commands.push(Cmd::StencilMask(self.stencil_mask));
        }
        if e.cull_face != self.cull_face {
            e.cull_face = self.cull_face;
            self.commands.push(Cmd::CullFace(self.cull_face));
        }
        if e.front_face != self.front_face {
            e.front_face = self.front_face;
            self.commands.push(Cmd::FrontFace(self.front_face));
        }
        if e.line_width != self.line_width {
            e.line_width = self.line_width;
            self.commands.push(Cmd::LineWidth(self.line_width));
        }
    }

    /// Commits staged vertices `[pending_draw_start..staged_vertices.len()]` into `self.commands`
    /// WITHOUT touching the GPU yet.
    fn commit_pending_draw(&mut self) {
        let end = self.staged_vertices.len();
        if end <= self.pending_draw_start {
            return;
        }
        let first = self.pending_draw_start as c_int;
        let count = (end - self.pending_draw_start) as c_int;
        let mode = self.pending_draw_mode;

        self.emit_gpu_pipeline_diff();

        let tex_enabled = i32::from(self.texture_2d_enabled && self.bound_tex_2d != 0);
        let tex_clamp = i32::from(
            tex_enabled != 0
                && self
                    .tex_meta
                    .get(&self.bound_tex_2d)
                    .is_some_and(|m| m.clamp_border_s && m.clamp_border_t),
        );
        let lm_enabled = i32::from(self.bound_lm_tex != 0);
        let tex_env_mode = i32::from(self.tex_env_mode == GL_COMBINE && self.combine_rgb == GL_INTERPOLATE);
        let alpha_test = i32::from(self.alpha_test_enabled);
        let alpha_func = self.alpha_func.saturating_sub(0x0200).min(7) as i32;
        let point_smooth = i32::from(mode == GL_POINTS && self.point_smooth_enabled);
        let clip_enabled = i32::from(self.clip_plane0_enabled);
        let mv = *self.modelview.top();
        let proj = *self.projection.top();

        let e = &mut self.emitted;
        let view_changed = !e.uniforms_initialized || e.modelview != mv;
        if view_changed {
            let idx = self.staged_mats.len() as u32;
            self.staged_mats.push(mv);
            e.modelview = mv;
            self.commands.push(Cmd::SetModelView(idx));
        }
        if view_changed || e.projection != proj {
            let idx = self.staged_mats.len() as u32;
            // Fixed-function GL combines these before transforming vertices.
            // Eye-space clipping still requires the separate modelview.
            self.staged_mats.push(math::mul(&proj, &mv));
            e.projection = proj;
            self.commands.push(Cmd::SetMvp(idx));
        }
        if e.clip_enabled != clip_enabled {
            e.clip_enabled = clip_enabled;
            self.commands.push(Cmd::SetClipEnabled(clip_enabled));
        }
        if clip_enabled != 0 && e.clip_plane_eye != self.clip_plane0_eye {
            let idx = self.staged_vec4s.len() as u32;
            self.staged_vec4s.push(self.clip_plane0_eye);
            e.clip_plane_eye = self.clip_plane0_eye;
            self.commands.push(Cmd::SetClipPlane(idx));
        }
        if e.point_size != self.point_size {
            e.point_size = self.point_size;
            self.commands.push(Cmd::SetPointSize(self.point_size));
        }
        if e.tex_enabled != tex_enabled {
            e.tex_enabled = tex_enabled;
            self.commands.push(Cmd::SetTexEnabled(tex_enabled));
        }
        if e.tex_clamp != tex_clamp {
            e.tex_clamp = tex_clamp;
            self.commands.push(Cmd::SetTexClamp(tex_clamp));
        }
        if e.lm_enabled != lm_enabled {
            e.lm_enabled = lm_enabled;
            self.commands.push(Cmd::SetLmEnabled(lm_enabled));
        }
        if e.tex_env_mode != tex_env_mode {
            e.tex_env_mode = tex_env_mode;
            self.commands.push(Cmd::SetTexEnvMode(tex_env_mode));
        }
        if e.alpha_test != alpha_test
            || (alpha_test != 0 && (e.alpha_func != alpha_func || e.alpha_ref != self.alpha_ref))
        {
            e.alpha_test = alpha_test;
            if alpha_test != 0 {
                e.alpha_func = alpha_func;
                e.alpha_ref = self.alpha_ref;
            }
            self.commands.push(Cmd::SetAlpha(alpha_test, alpha_func, self.alpha_ref));
        }
        if e.point_smooth != point_smooth {
            e.point_smooth = point_smooth;
            self.commands.push(Cmd::SetPointSmooth(point_smooth));
        }
        if e.inv_gamma != self.inv_gamma_override {
            e.inv_gamma = self.inv_gamma_override;
            self.commands.push(Cmd::SetInvGamma(self.inv_gamma_override));
        }
        e.uniforms_initialized = true;

        self.commands.push(Cmd::Draw { mode, first, count });
        self.pending_draw_start = end;
    }

    /// Uploads all staged vertices in ONE VBO upload and replays all queued GL commands.
    /// Synchronizes trailing GPU pipeline state so raw GL calls (`glClear`, `glTexSubImage2D`,
    /// `glReadPixels`, `bind_framebuffer`, `SDL_GL_SwapWindow`) see exact state.
    pub(crate) unsafe fn execute_queue(&mut self, is_frame_end: bool) {
        self.commit_pending_draw();
        self.emit_gpu_pipeline_diff();

        let vert_count = self.staged_vertices.len();
        let cmd_count = self.commands.len();

        if vert_count == 0 && cmd_count == 0 {
            if is_frame_end {
                self.record_frame_end();
            }
            return;
        }

        let p = &self.procs;
        let u = &self.shader.uniforms;

        unsafe {
            if vert_count > 0 {
                if vert_count > self.vbo_capacity_verts {
                    self.vbo_capacity_verts = vert_count.next_power_of_two().max(INITIAL_VBO_VERTICES);
                }
                // Single orphan + single upload for the entire deferred pass!
                (p.buffer_data)(
                    GL_ARRAY_BUFFER,
                    (self.vbo_capacity_verts * VERTEX_BYTES) as isize,
                    std::ptr::null(),
                    GL_STREAM_DRAW,
                );
                (p.buffer_sub_data)(
                    GL_ARRAY_BUFFER,
                    0,
                    (vert_count * VERTEX_BYTES) as isize,
                    self.staged_vertices.as_ptr().cast(),
                );
                self.stats.uploads += 1;
                self.stats.verts += vert_count as u64;
            }

            self.stats.cmds += cmd_count as u64;
            for &cmd in &self.commands {
                match cmd {
                    Cmd::Draw { mode, first, count } => {
                        raw::glDrawArrays(mode, first, count);
                        self.stats.draws += 1;
                    }
                    Cmd::Viewport(vp) => raw::glViewport(vp[0], vp[1], vp[2], vp[3]),
                    Cmd::BindTex0(id) => raw::glBindTexture(GL_TEXTURE_2D, id),
                    Cmd::BindTex1(id) => {
                        (p.active_texture)(GL_TEXTURE1);
                        raw::glBindTexture(GL_TEXTURE_2D, id);
                        (p.active_texture)(GL_TEXTURE0);
                    }
                    Cmd::Cap(cap, enable) => {
                        if enable {
                            raw::glEnable(cap);
                        } else {
                            raw::glDisable(cap);
                        }
                    }
                    Cmd::BlendFunc(s, d) => raw::glBlendFunc(s, d),
                    Cmd::DepthFunc(f) => raw::glDepthFunc(f),
                    Cmd::DepthRange(near, far) => raw::glDepthRange(near, far),
                    Cmd::DepthMask(flag) => raw::glDepthMask(flag),
                    Cmd::PolygonOffset(f, units) => raw::glPolygonOffset(f, units),
                    Cmd::ColorMask(r, g, b, a) => raw::glColorMask(r, g, b, a),
                    Cmd::StencilFunc(f, r, m) => raw::glStencilFunc(f, r, m),
                    Cmd::StencilOp(f, zf, zp) => raw::glStencilOp(f, zf, zp),
                    Cmd::StencilMask(m) => raw::glStencilMask(m),
                    Cmd::CullFace(m) => raw::glCullFace(m),
                    Cmd::FrontFace(m) => raw::glFrontFace(m),
                    Cmd::LineWidth(w) => raw::glLineWidth(w),
                    Cmd::SetModelView(idx) => {
                        let m = &self.staged_mats[idx as usize];
                        (p.uniform_matrix_4fv)(u.modelview, 1, 0, m.as_ptr());
                    }
                    Cmd::SetMvp(idx) => {
                        let m = &self.staged_mats[idx as usize];
                        (p.uniform_matrix_4fv)(u.mvp, 1, 0, m.as_ptr());
                    }
                    Cmd::SetClipEnabled(en) => (p.uniform_1i)(u.clip_enabled, en),
                    Cmd::SetClipPlane(idx) => {
                        let v = &self.staged_vec4s[idx as usize];
                        (p.uniform_4fv)(u.clip_plane_eye, 1, v.as_ptr());
                    }
                    Cmd::SetPointSize(sz) => (p.uniform_1f)(u.point_size, sz),
                    Cmd::SetTexEnabled(en) => (p.uniform_1i)(u.tex_enabled, en),
                    Cmd::SetTexClamp(c) => (p.uniform_1i)(u.tex_clamp, c),
                    Cmd::SetLmEnabled(en) => (p.uniform_1i)(u.lm_enabled, en),
                    Cmd::SetTexEnvMode(mode) => (p.uniform_1i)(u.tex_env_mode, mode),
                    Cmd::SetAlpha(en, func, ref_val) => {
                        (p.uniform_1i)(u.alpha_test, en);
                        if en != 0 {
                            (p.uniform_1i)(u.alpha_func, func);
                            (p.uniform_1f)(u.alpha_ref, ref_val);
                        }
                    }
                    Cmd::SetPointSmooth(en) => (p.uniform_1i)(u.point_smooth, en),
                    Cmd::SetInvGamma(g) => (p.uniform_1f)(u.inv_gamma, g),
                }
            }
        }

        self.staged_vertices.clear();
        self.staged_mats.clear();
        self.staged_vec4s.clear();
        self.commands.clear();
        self.pending_draw_start = 0;

        if is_frame_end {
            self.record_frame_end();
        }
    }

    fn record_frame_end(&mut self) {
        if !self.stats.enabled {
            return;
        }
        self.stats.frames += 1;
        if let Some(last) = self.stats.last_report {
            let dt = last.elapsed().as_secs_f64();
            if dt >= 1.0 {
                let f = self.stats.frames.max(1) as f64;
                crate::frontend::log_line(&format!(
                    "SHINE_GL_STATS: {:.1} fps | uploads/f={:.1} | draws/f={:.1} | verts/f={:.0} | cmds/f={:.0}",
                    f / dt,
                    self.stats.uploads as f64 / f,
                    self.stats.draws as f64 / f,
                    self.stats.verts as f64 / f,
                    self.stats.cmds as f64 / f,
                ));
                self.stats.frames = 0;
                self.stats.uploads = 0;
                self.stats.draws = 0;
                self.stats.verts = 0;
                self.stats.cmds = 0;
                self.stats.last_report = Some(std::time::Instant::now());
            }
        }
    }

}
