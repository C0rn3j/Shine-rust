//! Unified GLSL 330 Core / GLSL ES 300 shader compilation for the modern GL shim.

use std::ffi::{c_char, c_int, CStr};

use super::raw::ModernProcs;

const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;

#[cfg(target_os = "emscripten")]
const SHADER_HEADER: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\n";
#[cfg(not(target_os = "emscripten"))]
const SHADER_HEADER: &str = "#version 330 core\n";

const VERTEX_BODY: &str = r#"
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec3 a_normal;
layout(location = 4) in vec2 a_lm_uv;

uniform mat4 u_modelview;
uniform mat4 u_projection;
uniform mat3 u_normal_mat;
uniform int u_texgen_s;
uniform int u_texgen_t;
uniform int u_clip_enabled;
uniform vec4 u_clip_plane_eye;
uniform float u_point_size;

out vec2 v_uv;
out vec2 v_lm_uv;
out vec4 v_color;
out float v_clip_dist;

void main() {
    vec4 eye_pos = u_modelview * vec4(a_pos, 1.0);
    gl_Position = u_projection * eye_pos;
    gl_PointSize = u_point_size;

    vec2 uv = a_uv;
    if (u_texgen_s != 0 || u_texgen_t != 0) {
        vec3 u = normalize(eye_pos.xyz);
        vec3 n = normalize(u_normal_mat * a_normal);
        vec3 r = reflect(u, n);
        float m = 2.0 * sqrt(r.x * r.x + r.y * r.y + (r.z + 1.0) * (r.z + 1.0));
        vec2 sphere_uv = r.xy / max(m, 1e-6) + vec2(0.5);
        if (u_texgen_s != 0) uv.x = sphere_uv.x;
        if (u_texgen_t != 0) uv.y = sphere_uv.y;
    }

    v_uv = uv;
    v_lm_uv = a_lm_uv;
    v_color = a_color;
    v_clip_dist = (u_clip_enabled != 0) ? dot(eye_pos, u_clip_plane_eye) : 1.0;
}
"#;

const FRAGMENT_BODY: &str = r#"
uniform sampler2D u_tex;
uniform sampler2D u_lightmap;
uniform int u_tex_enabled;
uniform int u_lm_enabled;
uniform int u_tex_env_mode;     // 0 = MODULATE, 1 = DOT3_RGB, 2 = INTERPOLATE
uniform vec4 u_tex_env_color;
uniform int u_alpha_test;
uniform int u_alpha_func;       // 0..7 corresponding to GL_NEVER..GL_ALWAYS
uniform float u_alpha_ref;
uniform int u_clip_enabled;
uniform int u_point_smooth;
uniform float u_inv_gamma;      // 1.0 normally; 1.0/gamma during GammaPostProcess quad

in vec2 v_uv;
in vec2 v_lm_uv;
in vec4 v_color;
in float v_clip_dist;

out vec4 frag_color;

bool alpha_passes(float a, int func, float ref_val) {
    if (func == 0) return false;             // GL_NEVER
    if (func == 1) return a < ref_val;       // GL_LESS
    if (func == 2) return a == ref_val;      // GL_EQUAL
    if (func == 3) return a <= ref_val;      // GL_LEQUAL
    if (func == 4) return a > ref_val;       // GL_GREATER
    if (func == 5) return a != ref_val;      // GL_NOTEQUAL
    if (func == 6) return a >= ref_val;      // GL_GEQUAL
    return true;                             // GL_ALWAYS (7)
}

void main() {
    if (u_clip_enabled != 0 && v_clip_dist < 0.0) {
        discard;
    }
    if (u_point_smooth != 0) {
        vec2 d = gl_PointCoord - vec2(0.5);
        if (dot(d, d) > 0.25) {
            discard;
        }
    }

    vec4 color = v_color;
    if (u_tex_enabled != 0) {
        vec4 texel = texture(u_tex, v_uv);
        if (u_tex_env_mode == 1) {
            // GL_DOT3_RGB (tangent-space bump-mapping pass)
            vec3 a0 = texel.rgb - vec3(0.5);
            vec3 a1 = v_color.rgb - vec3(0.5);
            float d = clamp(4.0 * dot(a0, a1), 0.0, 1.0);
            color = vec4(vec3(d), texel.a * v_color.a);
        } else if (u_tex_env_mode == 2) {
            // GL_INTERPOLATE (detail microtexture pass: texel * alpha + const * (1 - alpha))
            vec3 rgb = mix(u_tex_env_color.rgb, texel.rgb, v_color.a);
            color = vec4(rgb, texel.a * v_color.a);
        } else {
            // GL_MODULATE
            color = texel * v_color;
        }
    }

    if (u_alpha_test != 0 && !alpha_passes(color.a, u_alpha_func, u_alpha_ref)) {
        discard;
    }

    if (u_lm_enabled != 0) {
        color.rgb *= texture(u_lightmap, v_lm_uv).rgb;
    }

    if (abs(u_inv_gamma - 1.0) > 1e-4) {
        color.rgb = pow(max(color.rgb, vec3(0.0)), vec3(u_inv_gamma));
        color.a = 1.0;
    }

    frag_color = color;
}
"#;

pub(crate) struct ShimUniforms {
    pub modelview: c_int,
    pub projection: c_int,
    pub normal_mat: c_int,
    pub texgen_s: c_int,
    pub texgen_t: c_int,
    pub clip_enabled: c_int,
    pub clip_plane_eye: c_int,
    pub point_size: c_int,
    pub tex: c_int,
    pub lightmap: c_int,
    pub tex_enabled: c_int,
    pub lm_enabled: c_int,
    pub tex_env_mode: c_int,
    pub tex_env_color: c_int,
    pub alpha_test: c_int,
    pub alpha_func: c_int,
    pub alpha_ref: c_int,
    pub point_smooth: c_int,
    pub inv_gamma: c_int,
}

pub(crate) struct ShimProgram {
    pub program: u32,
    pub uniforms: ShimUniforms,
}

unsafe fn compile_stage(procs: &ModernProcs, stage: u32, label: &str, body: &str) -> Result<u32, String> {
    let mut src = String::with_capacity(SHADER_HEADER.len() + body.len() + 1);
    src.push_str(SHADER_HEADER);
    src.push_str(body);
    src.push('\0');

    let shader = unsafe { (procs.create_shader)(stage) };
    if shader == 0 {
        return Err(format!("glCreateShader failed for {label}"));
    }
    let ptr = src.as_ptr().cast::<c_char>();
    unsafe {
        (procs.shader_source)(shader, 1, &ptr, std::ptr::null());
        (procs.compile_shader)(shader);
    }
    let mut ok: c_int = 0;
    unsafe { (procs.get_shaderiv)(shader, GL_COMPILE_STATUS, &mut ok) };
    if ok == 0 {
        let mut buf = [0u8; 2048];
        let mut len: c_int = 0;
        unsafe {
            (procs.get_shader_info_log)(shader, buf.len() as c_int, &mut len, buf.as_mut_ptr().cast());
            (procs.delete_shader)(shader);
        }
        let log = String::from_utf8_lossy(&buf[..(len.max(0) as usize).min(buf.len())]);
        return Err(format!("{label} shader compile error: {log}"));
    }
    Ok(shader)
}

pub(crate) unsafe fn build_shim_program(procs: &ModernProcs) -> Result<ShimProgram, String> {
    let vs = unsafe { compile_stage(procs, GL_VERTEX_SHADER, "vertex", VERTEX_BODY) }?;
    let fs = match unsafe { compile_stage(procs, GL_FRAGMENT_SHADER, "fragment", FRAGMENT_BODY) } {
        Ok(id) => id,
        Err(err) => {
            unsafe { (procs.delete_shader)(vs) };
            return Err(err);
        }
    };

    let program = unsafe { (procs.create_program)() };
    if program == 0 {
        unsafe {
            (procs.delete_shader)(vs);
            (procs.delete_shader)(fs);
        }
        return Err("glCreateProgram returned 0".to_string());
    }

    unsafe {
        (procs.attach_shader)(program, vs);
        (procs.attach_shader)(program, fs);
        (procs.link_program)(program);
        (procs.delete_shader)(vs);
        (procs.delete_shader)(fs);
    }

    let mut ok: c_int = 0;
    unsafe { (procs.get_programiv)(program, GL_LINK_STATUS, &mut ok) };
    if ok == 0 {
        let mut buf = [0u8; 2048];
        let mut len: c_int = 0;
        unsafe {
            (procs.get_program_info_log)(program, buf.len() as c_int, &mut len, buf.as_mut_ptr().cast());
            (procs.delete_program)(program);
        }
        let log = String::from_utf8_lossy(&buf[..(len.max(0) as usize).min(buf.len())]);
        return Err(format!("shim program link error: {log}"));
    }

    let loc = |name: &CStr| unsafe { (procs.get_uniform_location)(program, name.as_ptr()) };
    let uniforms = ShimUniforms {
        modelview: loc(c"u_modelview"),
        projection: loc(c"u_projection"),
        normal_mat: loc(c"u_normal_mat"),
        texgen_s: loc(c"u_texgen_s"),
        texgen_t: loc(c"u_texgen_t"),
        clip_enabled: loc(c"u_clip_enabled"),
        clip_plane_eye: loc(c"u_clip_plane_eye"),
        point_size: loc(c"u_point_size"),
        tex: loc(c"u_tex"),
        lightmap: loc(c"u_lightmap"),
        tex_enabled: loc(c"u_tex_enabled"),
        lm_enabled: loc(c"u_lm_enabled"),
        tex_env_mode: loc(c"u_tex_env_mode"),
        tex_env_color: loc(c"u_tex_env_color"),
        alpha_test: loc(c"u_alpha_test"),
        alpha_func: loc(c"u_alpha_func"),
        alpha_ref: loc(c"u_alpha_ref"),
        point_smooth: loc(c"u_point_smooth"),
        inv_gamma: loc(c"u_inv_gamma"),
    };

    unsafe {
        (procs.use_program)(program);
        if uniforms.tex >= 0 {
            (procs.uniform_1i)(uniforms.tex, 0);
        }
        if uniforms.lightmap >= 0 {
            (procs.uniform_1i)(uniforms.lightmap, 1);
        }
    }

    Ok(ShimProgram { program, uniforms })
}
