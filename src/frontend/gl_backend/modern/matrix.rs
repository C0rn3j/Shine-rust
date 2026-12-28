use std::ffi::c_int;

use super::super::math::{self, Mat4, MatrixStack};
use super::super::raw;
use super::super::{
    GL_LINES, GL_LINE_LOOP, GL_LINE_STRIP, GL_MODELVIEW_MATRIX, GL_POINTS, GL_POLYGON,
    GL_PROJECTION, GL_PROJECTION_MATRIX, GL_QUADS, GL_TRIANGLES, GL_TRIANGLE_FAN,
    GL_TRIANGLE_STRIP, GL_VIEWPORT,
};
use super::{ModernGlState, ShimVertex, MAX_STAGED_VERTICES};

impl ModernGlState {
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
        self.commit_pending_draw();
        self.active_stack_mut().load_identity();
    }

    pub(crate) fn push_matrix(&mut self) {
        self.active_stack_mut().push();
    }

    pub(crate) fn pop_matrix(&mut self) {
        if self.staged_vertices.len() > self.pending_draw_start {
            let prev = *self.active_stack().top();
            self.active_stack_mut().pop();
            let restored = *self.active_stack().top();
            if restored != prev {
                self.active_stack_mut().push();
                self.active_stack_mut().load_identity();
                self.active_stack_mut().mult(&prev);
                self.commit_pending_draw();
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
        self.commit_pending_draw();
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn frustum(&mut self, l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) {
        let m = math::frustum(l, r, b, t, n, f);
        if m == math::IDENTITY {
            return;
        }
        self.commit_pending_draw();
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn translate(&mut self, x: f32, y: f32, z: f32) {
        if x == 0.0 && y == 0.0 && z == 0.0 {
            return;
        }
        self.commit_pending_draw();
        let m = math::translate(x, y, z);
        self.active_stack_mut().mult(&m);
    }

    pub(crate) fn rotate(&mut self, angle: f32, x: f32, y: f32, z: f32) {
        if angle == 0.0 {
            return;
        }
        self.commit_pending_draw();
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
        self.commit_pending_draw();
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

    pub(crate) fn texcoord2f_lm(&mut self, s: f32, t: f32) {
        self.cur_lm_uv = [s, t];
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
        if self.staged_vertices.len() >= MAX_STAGED_VERTICES {
            unsafe { self.execute_queue(false) };
        }
        let non_mergeable = matches!(mode, GL_LINE_LOOP | GL_LINE_STRIP | GL_TRIANGLE_STRIP);
        if self.staged_vertices.len() > self.pending_draw_start
            && (non_mergeable || self.pending_draw_mode != gpu_mode)
        {
            self.commit_pending_draw();
        }
        self.primitive_mode = mode;
        self.pending_draw_mode = gpu_mode;
        self.begin_start_vert = self.staged_vertices.len();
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
            lm_uv: self.cur_lm_uv,
        };
        match self.primitive_mode {
            GL_QUADS => {
                self.quad_buf[self.quad_len] = v;
                self.quad_len += 1;
                if self.quad_len == 4 {
                    let q = self.quad_buf;
                    self.staged_vertices.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
                    self.quad_len = 0;
                }
            }
            GL_TRIANGLE_FAN | GL_POLYGON => {
                if let Some(v0) = self.fan_v0 {
                    if let Some(prev) = self.fan_prev {
                        self.staged_vertices.extend_from_slice(&[v0, prev, v]);
                    }
                    self.fan_prev = Some(v);
                } else {
                    self.fan_v0 = Some(v);
                }
            }
            _ => {
                self.staged_vertices.push(v);
            }
        }
    }

    pub(crate) fn end(&mut self) {
        if !self.in_begin {
            return;
        }
        self.in_begin = false;
        let added = self.staged_vertices.len() - self.begin_start_vert;
        match self.primitive_mode {
            GL_TRIANGLES => {
                let rem = added % 3;
                if rem != 0 {
                    self.staged_vertices.truncate(self.staged_vertices.len() - rem);
                }
            }
            GL_LINES => {
                let rem = added & 1;
                if rem != 0 {
                    self.staged_vertices.truncate(self.staged_vertices.len() - rem);
                }
            }
            GL_LINE_LOOP | GL_LINE_STRIP | GL_TRIANGLE_STRIP => {
                self.commit_pending_draw();
            }
            _ => {}
        }
    }
}
