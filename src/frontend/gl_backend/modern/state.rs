use std::ffi::c_int;

use super::super::math;
use super::super::raw;
use super::super::{
    GL_ALPHA_TEST, GL_BLEND, GL_CLIP_PLANE0, GL_CULL_FACE, GL_DEPTH_TEST, GL_LINE_SMOOTH,
    GL_POINT_SMOOTH, GL_POLYGON_OFFSET_FILL, GL_STENCIL_TEST, GL_TEXTURE_2D,
    GL_TEXTURE_ENV_MODE, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T,
};
use super::{Cmd, ModernGlState, TextureMeta, GL_TEXTURE0, GL_TEXTURE1};

impl ModernGlState {
    pub(crate) fn set_viewport(&mut self, x: c_int, y: c_int, w: c_int, h: c_int) {
        let vp = [x, y, w, h];
        if self.viewport == vp {
            return;
        }
        self.commit_pending_draw();
        self.viewport = vp;
    }

    pub(crate) fn bind_texture(&mut self, target: u32, texture: u32) {
        if target == GL_TEXTURE_2D {
            if self.bound_tex_2d == texture {
                return;
            }
            self.commit_pending_draw();
            self.bound_tex_2d = texture;
        } else {
            unsafe {
                self.execute_queue(false);
                raw::glBindTexture(target, texture);
            }
        }
    }

    pub(crate) fn set_lightmap_texture(&mut self, texture: u32) {
        if self.bound_lm_tex == texture {
            return;
        }
        self.commit_pending_draw();
        self.bound_lm_tex = texture;
    }

    pub(crate) unsafe fn delete_textures(&mut self, n: c_int, textures: *const u32) {
        unsafe { self.execute_queue(false) };
        if n > 0 && !textures.is_null() {
            let slice = unsafe { std::slice::from_raw_parts(textures, n as usize) };
            for &id in slice {
                self.tex_meta.remove(&id);
                if self.bound_tex_2d == id {
                    self.bound_tex_2d = 0;
                }
                if self.bound_lm_tex == id {
                    self.bound_lm_tex = 0;
                }
                if self.emitted.gpu_tex0 == id {
                    self.emitted.gpu_tex0 = 0;
                }
                if self.emitted.gpu_tex1 == id {
                    self.emitted.gpu_tex1 = 0;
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

    pub(crate) fn note_bound_texture_param(&mut self, target: u32, pname: u32, param: c_int) {
        const GL_CLAMP_TO_BORDER: c_int = 0x812d;
        if target == GL_TEXTURE_2D && self.bound_tex_2d != 0 {
            if pname == GL_TEXTURE_WRAP_S {
                self.tex_meta.entry(self.bound_tex_2d).or_default().clamp_border_s =
                    param == GL_CLAMP_TO_BORDER;
            } else if pname == GL_TEXTURE_WRAP_T {
                self.tex_meta.entry(self.bound_tex_2d).or_default().clamp_border_t =
                    param == GL_CLAMP_TO_BORDER;
            }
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
                if self.cap_depth_test != enable {
                    self.commit_pending_draw();
                    self.cap_depth_test = enable;
                }
            }
            GL_BLEND => {
                if self.cap_blend != enable {
                    self.commit_pending_draw();
                    self.cap_blend = enable;
                }
            }
            GL_STENCIL_TEST => {
                if self.cap_stencil_test != enable {
                    self.commit_pending_draw();
                    self.cap_stencil_test = enable;
                }
            }
            GL_CULL_FACE => {
                if self.cap_cull_face != enable {
                    self.commit_pending_draw();
                    self.cap_cull_face = enable;
                }
            }
            GL_POLYGON_OFFSET_FILL => {
                if self.cap_polygon_offset_fill != enable {
                    self.commit_pending_draw();
                    self.cap_polygon_offset_fill = enable;
                }
            }
            GL_TEXTURE_2D => {
                if self.texture_2d_enabled != enable {
                    self.commit_pending_draw();
                    self.texture_2d_enabled = enable;
                }
            }
            GL_ALPHA_TEST => {
                if self.alpha_test_enabled != enable {
                    self.commit_pending_draw();
                    self.alpha_test_enabled = enable;
                }
            }
            GL_CLIP_PLANE0 => {
                if self.clip_plane0_enabled != enable {
                    self.commit_pending_draw();
                    self.clip_plane0_enabled = enable;
                }
            }
            GL_POINT_SMOOTH => {
                if self.point_smooth_enabled != enable {
                    self.commit_pending_draw();
                    self.point_smooth_enabled = enable;
                }
            }
            GL_LINE_SMOOTH => {
                if self.cap_line_smooth != enable {
                    self.commit_pending_draw();
                    self.cap_line_smooth = enable;
                }
            }
            _ => {}
        }
    }

    pub(crate) fn set_blend_func(&mut self, sfactor: u32, dfactor: u32) {
        if self.blend_src != sfactor || self.blend_dst != dfactor {
            self.commit_pending_draw();
            self.blend_src = sfactor;
            self.blend_dst = dfactor;
        }
    }

    pub(crate) fn set_depth_range(&mut self, near: f64, far: f64) {
        self.commit_pending_draw();
        self.commands.push(Cmd::DepthRange(near, far));
    }

    pub(crate) fn set_depth_func(&mut self, func: u32) {
        if self.depth_func != func {
            self.commit_pending_draw();
            self.depth_func = func;
        }
    }

    pub(crate) fn set_depth_mask(&mut self, flag: u8) {
        let enabled = flag != 0;
        if self.depth_mask != enabled {
            self.commit_pending_draw();
            self.depth_mask = enabled;
        }
    }

    pub(crate) fn set_polygon_offset(&mut self, factor: f32, units: f32) {
        let next = [factor, units];
        if self.polygon_offset != next {
            self.commit_pending_draw();
            self.polygon_offset = next;
        }
    }

    pub(crate) fn set_color_mask(&mut self, r: u8, g: u8, b: u8, a: u8) {
        let next = [r != 0, g != 0, b != 0, a != 0];
        if self.color_mask != next {
            self.commit_pending_draw();
            self.color_mask = next;
        }
    }

    pub(crate) fn set_stencil_func(&mut self, func: u32, r#ref: c_int, mask: u32) {
        let next = (func, r#ref, mask);
        if self.stencil_func != next {
            self.commit_pending_draw();
            self.stencil_func = next;
        }
    }

    pub(crate) fn set_stencil_op(&mut self, fail: u32, zfail: u32, zpass: u32) {
        let next = (fail, zfail, zpass);
        if self.stencil_op != next {
            self.commit_pending_draw();
            self.stencil_op = next;
        }
    }

    pub(crate) fn set_stencil_mask(&mut self, mask: u32) {
        if self.stencil_mask != mask {
            self.commit_pending_draw();
            self.stencil_mask = mask;
        }
    }

    pub(crate) fn set_cull_face(&mut self, mode: u32) {
        if self.cull_face != mode {
            self.commit_pending_draw();
            self.cull_face = mode;
        }
    }

    pub(crate) fn set_front_face(&mut self, mode: u32) {
        if self.front_face != mode {
            self.commit_pending_draw();
            self.front_face = mode;
        }
    }

    pub(crate) fn set_alpha_func(&mut self, func: u32, reference: f32) {
        if self.alpha_func != func || self.alpha_ref != reference {
            self.commit_pending_draw();
            self.alpha_func = func;
            self.alpha_ref = reference;
        }
    }

    pub(crate) fn set_tex_env_i(&mut self, pname: u32, param: c_int) {
        match pname {
            GL_TEXTURE_ENV_MODE => {
                if self.tex_env_mode != param {
                    self.commit_pending_draw();
                    self.tex_env_mode = param;
                }
            }
            GL_COMBINE_RGB => {
                if self.combine_rgb != param {
                    self.commit_pending_draw();
                    self.combine_rgb = param;
                }
            }
            _ => {}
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
                self.commit_pending_draw();
                self.clip_plane0_eye = next;
            }
        }
    }

    pub(crate) fn set_point_size(&mut self, size: f32) {
        let clamped = size.max(1.0);
        if self.point_size != clamped {
            self.commit_pending_draw();
            self.point_size = clamped;
        }
    }

    pub(crate) fn set_line_width(&mut self, width: f32) {
        let clamped = width.clamp(self.line_width_range[0], self.line_width_range[1]);
        if self.line_width != clamped {
            self.commit_pending_draw();
            self.line_width = clamped;
        }
    }

    pub(crate) fn set_gamma_override(&mut self, inv_gamma: f32) {
        if self.inv_gamma_override != inv_gamma {
            self.commit_pending_draw();
            self.inv_gamma_override = inv_gamma;
        }
    }

}
