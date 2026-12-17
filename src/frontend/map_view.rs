//! SLV map loader and OpenGL 1.1 world renderer for `ShineNative`.

use std::collections::HashMap;
use std::ffi::c_void;
use std::os::raw::c_int;
use std::path::{Path, PathBuf};

use crate::renderer::formats::effector::{parse_ui_effector_body, EffectorScriptIndex};
use crate::renderer::formats::lightmap::{self, SIDE as LIGHTMAP_SIDE};
use crate::renderer::formats::resource::{
    additive_wall_sequence, apply_texcoord_mods, cutout_wall_script, direct_wall_texture_name,
    environment_wall_script, first_frame_environment_wall_sequence, first_frame_wall_sequence,
    flare_wall_script_base, invisible_clip_wall_script, layered_wreck_wall_script,
    lightflow_wall_preview, lava_wall_preview, lava_preview_uv,
    lighting_n10_layers, lighting_n11_script, normalize_archive_texture_name,
    parse_orient_table, parse_poly_blend_spec, parse_sun_flares, parse_tree_spec,
    single_layer_additive_tcmod, surface_detail_texture,
    translucent_glass_wall_script, vert_decay_alpha, wall_effect_spec, wall_script_texture,
    wall_sequence_frame, wall_texture_sequence, fallback_wall_script_texture, FallbackWallBlend,
    OrientBasis, PolyBlendSpec, ShaderColorMode, ShaderWave, TexCoordMod, TexGenMode, TreeSpec,
    VertDecay, WallEffectBlend, WaveDeformSpec,
};
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::{LitGeometry, Vertex};

const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
const GL_DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
const GL_POINTS: u32 = 0x0000;
const GL_LINES: u32 = 0x0001;
const GL_TRIANGLES: u32 = 0x0004;
const GL_QUADS: u32 = 0x0007;
const GL_POINT_SMOOTH: u32 = 0x0B10;
const GL_LINE_SMOOTH: u32 = 0x0B20;
const GL_TEXTURE_2D: u32 = 0x0DE1;
#[cfg(not(target_os = "emscripten"))]
const GL_TEXTURE_GEN_S: u32 = 0x0C60;
#[cfg(not(target_os = "emscripten"))]
const GL_TEXTURE_GEN_T: u32 = 0x0C61;
#[cfg(not(target_os = "emscripten"))]
const GL_S: u32 = 0x2000;
#[cfg(not(target_os = "emscripten"))]
const GL_T: u32 = 0x2001;
#[cfg(not(target_os = "emscripten"))]
const GL_TEXTURE_GEN_MODE: u32 = 0x2500;
#[cfg(not(target_os = "emscripten"))]
const GL_SPHERE_MAP: i32 = 0x2402;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_LEQUAL: u32 = 0x0203;
const GL_EQUAL: u32 = 0x0202;
const GL_GEQUAL: u32 = 0x0206;
const GL_ALPHA_TEST: u32 = 0x0BC0;
const GL_BLEND: u32 = 0x0BE2;
const GL_ZERO: u32 = 0;
const GL_ONE: u32 = 1;
const GL_TEXTURE_ENV: u32 = 0x2300;
const GL_TEXTURE_ENV_MODE: u32 = 0x2200;
const GL_TEXTURE_ENV_COLOR: u32 = 0x2201;
const GL_MODULATE: i32 = 0x2100;
const GL_COMBINE: i32 = 0x8570;
const GL_COMBINE_RGB: u32 = 0x8571;
const GL_INTERPOLATE: i32 = 0x8575;
const GL_SOURCE0_RGB: u32 = 0x8580;
const GL_SOURCE1_RGB: u32 = 0x8581;
const GL_SOURCE2_RGB: u32 = 0x8582;
const GL_OPERAND0_RGB: u32 = 0x8590;
const GL_OPERAND1_RGB: u32 = 0x8591;
const GL_OPERAND2_RGB: u32 = 0x8592;
const GL_TEXTURE: i32 = 0x1702;
const GL_CONSTANT: i32 = 0x8576;
const GL_PRIMARY_COLOR: i32 = 0x8577;
const GL_SRC_COLOR: u32 = 0x0300;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_DST_COLOR: u32 = 0x0306;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_TEXTURE_WRAP_S: u32 = 0x2802;
const GL_TEXTURE_WRAP_T: u32 = 0x2803;
const GL_CLAMP_TO_EDGE: i32 = 0x812F;
const GL_REPEAT: i32 = 0x2901;
const GL_LINEAR: i32 = 0x2601;
const GL_MODELVIEW: u32 = 0x1700;
const GL_MODELVIEW_MATRIX: u32 = 0x0BA6;
const GL_PROJECTION: u32 = 0x1701;
const GL_PROJECTION_MATRIX: u32 = 0x0BA7;
const GL_VIEWPORT: u32 = 0x0BA2;
const GL_DEPTH_COMPONENT: u32 = 0x1902;
const GL_FLOAT: u32 = 0x1406;
const GL_STENCIL_BUFFER_BIT: u32 = 0x0400;
const GL_STENCIL_TEST: u32 = 0x0B90;
const GL_KEEP: u32 = 0x1E00;
const GL_INCR: u32 = 0x1E02;
const GL_DECR: u32 = 0x1E03;
const GL_NOTEQUAL: u32 = 0x0205;
const GL_ALWAYS: u32 = 0x0207;
const GL_CULL_FACE: u32 = 0x0B44;
const GL_FRONT: u32 = 0x0404;
const GL_BACK: u32 = 0x0405;

#[cfg_attr(target_os = "linux", link(name = "GL"))]
#[cfg_attr(target_os = "windows", link(name = "opengl32"))]
unsafe extern "system" {
    fn glClearColor(red: f32, green: f32, blue: f32, alpha: f32);
    fn glClear(mask: u32);
    fn glGenTextures(n: c_int, textures: *mut u32);
    fn glDeleteTextures(n: c_int, textures: *const u32);
    fn glBindTexture(target: u32, texture: u32);
    fn glTexParameteri(target: u32, pname: u32, param: c_int);
    fn glTexParameterf(target: u32, pname: u32, param: f32);
    fn glGetString(name: u32) -> *const u8;
    #[cfg(not(target_os = "emscripten"))]
    fn glGetTexLevelParameteriv(target: u32, level: c_int, pname: u32, params: *mut c_int);
    #[cfg(not(target_os = "emscripten"))]
    fn glTexEnvi(target: u32, pname: u32, param: c_int);
    #[cfg(not(target_os = "emscripten"))]
    fn glTexEnvfv(target: u32, pname: u32, params: *const f32);
    #[cfg(not(target_os = "emscripten"))]
    fn glTexGeni(coord: u32, pname: u32, param: c_int);
    fn glTexImage2D(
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
    fn glTexSubImage2D(target: u32, level: c_int, xoffset: c_int, yoffset: c_int,
        width: c_int, height: c_int, format: u32, r#type: u32, pixels: *const c_void);
    fn glEnable(cap: u32);
    fn glDisable(cap: u32);
    fn glDepthFunc(func: u32);
    fn glDepthMask(flag: u8);
    fn glColorMask(red: u8, green: u8, blue: u8, alpha: u8);
    fn glClearStencil(s: c_int);
    fn glStencilFunc(func: u32, r#ref: c_int, mask: u32);
    fn glStencilOp(fail: u32, zfail: u32, zpass: u32);
    fn glStencilMask(mask: u32);
    fn glCullFace(mode: u32);
    fn glFrontFace(mode: u32);
    fn glClipPlane(plane: u32, equation: *const f64);
    fn glAlphaFunc(func: u32, reference: f32);
    fn glBlendFunc(sfactor: u32, dfactor: u32);
    fn glMatrixMode(mode: u32);
    fn glGetFloatv(pname: u32, params: *mut f32);
    fn glGetIntegerv(pname: u32, params: *mut c_int);
    fn glReadPixels(
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        format: u32,
        r#type: u32,
        pixels: *mut c_void,
    );
    fn glLoadIdentity();
    fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    fn glFrustum(left: f64, right: f64, bottom: f64, top: f64, near_val: f64, far_val: f64);
    fn glTranslatef(x: f32, y: f32, z: f32);
    fn glRotatef(angle: f32, x: f32, y: f32, z: f32);
    fn glMultMatrixf(matrix: *const f32);
    fn glPushMatrix();
    fn glPopMatrix();
    fn glBegin(mode: u32);
    fn glEnd();
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex3f(x: f32, y: f32, z: f32);
    fn glNormal3f(x: f32, y: f32, z: f32);
    fn glColor4f(red: f32, green: f32, blue: f32, alpha: f32);
    fn glLineWidth(width: f32);
    fn glPointSize(size: f32);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum SurfaceBlend {
    Opaque,
    Cutout,
    VertDecay(VertDecay),
    Alpha(f32),
    Additive,
    AdditiveAlpha,
    Sky,
}

#[derive(Clone, Debug, PartialEq)]
struct SkyLightningSpec {
    effector_name: String,
    distance: [f32; 2],
    delay: [f32; 2],
    snd_delay: [f32; 2],
    snd_volume: [f32; 2],
}

#[derive(Debug)]
struct SkyLightningRuntime {
    texture: u32,
    depth: f32,
    size: f32,
    spec: SkyLightningSpec,
    next_flash_time: f32,
    flash_end_time: f32,
    dir: [f32; 3],
    distance: f32,
    rng: u32,
    pending_thunder: Vec<(f32, f32)>,
}

impl SkyLightningRuntime {
    fn new(texture: u32, depth: f32, size: f32, spec: SkyLightningSpec) -> Self {
        Self {
            texture,
            depth,
            size,
            spec,
            next_flash_time: 0.0,
            flash_end_time: 0.0,
            dir: [0.0, 1.0, 0.35],
            distance: 8192.0,
            rng: 0x1357_9bdf,
            pending_thunder: Vec::new(),
        }
    }

    fn next_f32(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.rng >> 8) & 0xffff) as f32 / 65535.0
    }

    fn update(&mut self, time: f32) -> Option<([f32; 3], f32)> {
        if !time.is_finite() || time < 0.0 {
            return None;
        }
        if self.next_flash_time == 0.0 {
            let d0 = self.spec.delay[0];
            let d1 = self.spec.delay[1].max(d0);
            self.next_flash_time = time + d0 + self.next_f32() * (d1 - d0);
        } else if time >= self.next_flash_time && time >= self.flash_end_time {
            let x = self.next_f32() * 2.0 - 1.0;
            let y = self.next_f32() * 2.0 - 1.0;
            let z = 0.2 + self.next_f32() * 0.6;
            let len = (x * x + y * y + z * z).sqrt().max(1e-4);
            self.dir = [x / len, y / len, z / len];
            let dist0 = self.spec.distance[0];
            let dist1 = self.spec.distance[1].max(dist0);
            self.distance = dist0 + self.next_f32() * (dist1 - dist0);
            self.flash_end_time = time + self.next_f32() * 0.5;
            let distance_t = if dist1 > dist0 {
                ((self.distance - dist0) / (dist1 - dist0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let snd_delay = self.spec.snd_delay[0]
                + (self.spec.snd_delay[1] - self.spec.snd_delay[0]) * distance_t;
            let snd_vol = (self.spec.snd_volume[0]
                + (self.spec.snd_volume[1] - self.spec.snd_volume[0]) * (1.0 - distance_t))
                .clamp(0.0, 1.0);
            if self.pending_thunder.len() < 6 && snd_vol > 0.0 {
                self.pending_thunder.push((time + snd_delay.max(0.0), snd_vol));
            }
            let d0 = self.spec.delay[0];
            let d1 = self.spec.delay[1].max(d0);
            self.next_flash_time = self.flash_end_time + d0 + self.next_f32() * (d1 - d0);
        }
        (time < self.flash_end_time).then_some((self.dir, self.distance))
    }
}

#[derive(Debug)]
struct SkyPreview {
    faces: [u32; 6],
    cloud: u32,
    speed: f32,
    depth: f32,
    size: f32,
    gradient: SkyGradient,
    lightning: Option<std::cell::RefCell<SkyLightningRuntime>>,
}

fn parse_two_floats_after(tokens: &[String], name: &str) -> Option<[f32; 2]> {
    let at = tokens.iter().position(|v| v == name)?;
    if tokens.get(at + 1)?.as_str() != "(" {
        return None;
    }
    let a = tokens.get(at + 2)?.parse::<f32>().ok()?;
    let b_tok = tokens.get(at + 3)?;
    let (b, close) = if b_tok == ")" {
        (a, ")")
    } else {
        (b_tok.parse::<f32>().ok()?, tokens.get(at + 4)?.as_str())
    };
    (close == ")" && a.is_finite() && b.is_finite()).then_some([a, b])
}

fn sky_lightning_script(tokens: &[String]) -> Option<SkyLightningSpec> {
    let start = tokens.windows(2).position(|w| w == ["lightning", "("])?;
    let mut depth = 0usize;
    let mut end = None;
    for (idx, tok) in tokens.iter().enumerate().skip(start + 1) {
        match tok.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    end = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let block = &tokens[start + 2..end?];
    let map = block.windows(3).find(|w| w[0] == "map" && w[1] == "=")?;
    let effector_name = map[2].clone();
    if effector_name.is_empty() {
        return None;
    }
    Some(SkyLightningSpec {
        effector_name,
        distance: parse_two_floats_after(block, "distance").unwrap_or([8192.0, 16384.0]),
        delay: parse_two_floats_after(block, "delay").unwrap_or([2.0, 10.0]),
        snd_delay: parse_two_floats_after(block, "snddelay").unwrap_or([0.2, 4.0]),
        snd_volume: parse_two_floats_after(block, "sndvolume").unwrap_or([0.5, 1.0]),
    })
}

fn sky_lightning_bolt_layer(tokens: &[String]) -> Option<(Vec<u8>, f32, f32)> {
    let map = tokens.windows(3).find(|w| w[0] == "map" && w[1] == "=")?;
    let tex = normalize_archive_texture_name(map[2].as_bytes())?;
    let number = |name: &str| tokens.windows(3).find(|w| w[0] == name && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    Some((tex, number("cloudsdepth").unwrap_or(2048.0), number("cloudssize").unwrap_or(1.0)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SkyGradient {
    point: [f32; 2],
    zones: [f32; 2],
    colors: [[f32; 3]; 4],
}

fn sky_vector(tokens: &[String], name: &str) -> Option<[f32; 3]> {
    let at = tokens.iter().position(|v| v == name)?;
    let v = tokens.get(at + 1..at + 6)?;
    if v[0] != "(" || v[4] != ")" { return None; }
    let values = [v[1].parse::<f32>().ok()?, v[2].parse::<f32>().ok()?, v[3].parse::<f32>().ok()?];
    values.iter().all(|v| v.is_finite()).then_some(values)
}

// Script-driven preview, not the original sky tessellation or lighting model.
fn sky_script(tokens: &[String]) -> Option<(Vec<u8>, Vec<u8>, SkyGradient, f32, f32, f32)> {
    let sky = tokens.windows(3).find(|w| w[0] == "skybox" && w[1] == "=")?;
    let sky = normalize_archive_texture_name(sky[2].as_bytes())?;
    let Some(layer) = tokens.windows(3).position(|w| w == ["layer", "0", "("]) else {
        return Some((sky, Vec::new(), SkyGradient { point: [0.0; 2], zones: [4000.0, 8000.0], colors: [[1.0; 3]; 4] }, 0.0, 2048.0, 4.0));
    };
    let rest = &tokens[layer + 3..];
    let map = rest.windows(3).find(|w| w[0] == "map" && w[1] == "=")?;
    let cloud = normalize_archive_texture_name(map[2].as_bytes())?;
    let color = sky_vector(rest, "skypointcolor")?;
    if color.iter().any(|v| !(0.0..=1.0).contains(v)) { return None; }
    let point = sky_vector(tokens, "skytesspoint").unwrap_or([0.0; 3]);
    let zone = |name: &str| tokens.windows(3).find(|w| w[0] == name && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    let z0 = zone("skysmoothzone0").unwrap_or(4000.0);
    let z1 = zone("skysmoothzone1").unwrap_or(8000.0).max(z0 + 1.0);
    let gradient = SkyGradient {
        point: [point[0], point[1]],
        zones: [z0, z1],
        colors: [color, sky_vector(rest, "skysmoothcornercolor0").unwrap_or(color),
            sky_vector(rest, "skysmoothcornercolor1").unwrap_or(color),
            sky_vector(rest, "skycornercolor").unwrap_or(color)],
    };
    let speed = rest.windows(3).find(|w| w[0] == "cloudsspeed" && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
    let number = |name: &str| rest.windows(3).find(|w| w[0] == name && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    Some((sky, cloud, gradient, speed, number("cloudsdepth")?, number("cloudssize")?))
}

// Approximate the script's tessellated color zones with radial interpolation.
fn sky_gradient_color(gradient: SkyGradient, x: f32, y: f32) -> [f32; 3] {
    let distance = (x - gradient.point[0]).hypot(y - gradient.point[1]);
    let [a, b] = gradient.zones;
    let (i, t) = if distance <= a { (0, distance / a) }
        else if distance <= b { (1, (distance - a) / (b - a)) }
        else { (2, ((distance - b) / (16384.0 - b).max(1.0)).clamp(0.0, 1.0)) };
    std::array::from_fn(|c| gradient.colors[i][c] * (1.0 - t) + gradient.colors[i + 1][c] * t)
}

// DrawSkyAndCloudLayers uses +/-16384 local XY and the scripted depth;
// TransformSkyLocalPointToWorld scales these coordinates by 1/16.
fn cloud_preview_quad(depth: f32, size: f32, speed: f32, time: f32) -> [([f32; 3], [f32; 2]); 4] {
    let d = 1024.0;
    let z = depth / 16.0;
    let shift = if time.is_finite() { (time * 0.05 * speed).fract() } else { 0.0 };
    [
        ([-d, -d, z], [shift, -shift]),
        ([-d, d, z], [shift, size * 2.0 - shift]),
        ([d, d, z], [size * 2.0 + shift, size * 2.0 - shift]),
        ([d, -d, z], [size * 2.0 + shift, -shift]),
    ]
}

fn additive_blend_factors(blend: SurfaceBlend) -> Option<(u32, u32)> {
    match blend {
        SurfaceBlend::Additive => Some((GL_ONE, GL_ONE)),
        SurfaceBlend::AdditiveAlpha => Some((GL_SRC_ALPHA, GL_ONE)),
        _ => None,
    }
}

#[derive(Clone, Debug)]
struct WallExtraLayer {
    texture_id: u32,
    animation: Option<(Vec<u32>, f32)>,
    blend: crate::renderer::formats::resource::WallEffectBlend,
    tint: [f32; 4],
    tc_mods: Vec<TexCoordMod>,
    tex_gen: TexGenMode,
    rgb_mode: ShaderColorMode,
    alpha_mode: ShaderColorMode,
}

struct PatchSource {
    width: usize,
    height: usize,
    control: Vec<Vertex>,
    grid_width: usize,
    grid_height: usize,
    row_lod_errors: Vec<f32>,
    col_lod_errors: Vec<f32>,
    radius: f32,
}

struct LoadedSurface {
    texture_id: u32,
    decal_texture_id: u32,
    animation: Option<std::sync::Arc<WallAnimation>>,
    lightmap_id: u32,
    detail_texture_id: u32,
    blend: SurfaceBlend,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    mover: Option<usize>,
    rotator: Option<usize>,
    breakable: Option<usize>,
    flare: Option<SurfaceFlare>,
    decay_material: usize,
    decay_max_z: f32,
    center: [f32; 3],
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    overlay: Option<SurfaceOverlay>,
    additive_env_layers: Vec<SurfaceOverlay>,
    extra_wall_layers: Vec<WallExtraLayer>,
    wave_deform: Option<WaveDeformSpec>,
    base_tc_mod: Option<([f32; 2], f32)>,
    tc_mods: Vec<TexCoordMod>,
    tex_gen: TexGenMode,
    rgb_wave: Option<ShaderWave>,
    alpha_wave: Option<ShaderWave>,
    rgb_mode: ShaderColorMode,
    alpha_mode: ShaderColorMode,
    tint: [f32; 4],
    lava_animation: bool,
    tesla_layers: Option<TeslaSurfaceLayers>,
    fog: Option<BspFogVolume>,
    patch_source: Option<PatchSource>,
    cull_mode: u8,
    is_mirror: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FogWaveKind {
    Sin,
    Square,
    Triangle,
    SawTooth,
    InverseSawTooth,
}

#[derive(Clone, Copy, Debug)]
struct FogWave {
    kind: FogWaveKind,
    level: f32,
    amp: f32,
    phase: f32,
    freq: f32,
}

impl FogWave {
    fn eval(self, time_sec: f32) -> f32 {
        let t = (time_sec * self.freq + self.phase).rem_euclid(1.0);
        let s = match self.kind {
            FogWaveKind::Sin => (t * std::f32::consts::TAU).sin(),
            FogWaveKind::Square => if t < 0.5 { 1.0 } else { -1.0 },
            FogWaveKind::Triangle => {
                if t < 0.25 { t * 4.0 }
                else if t < 0.75 { 2.0 - t * 4.0 }
                else { t * 4.0 - 4.0 }
            }
            FogWaveKind::SawTooth => t,
            FogWaveKind::InverseSawTooth => 1.0 - t,
        };
        (self.level + self.amp * s).max(1.0)
    }
}

#[derive(Clone, Copy, Debug)]
struct BspFogVolume {
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 3],
    density: f32,
    axis: i32,
    fog_gen: Option<FogWave>,
}

impl BspFogVolume {
    fn plane(&self) -> ([f32; 3], f32) {
        if self.axis < 0 {
            ([0.0, 0.0, 1.0], self.min[2])
        } else if self.axis > 0 {
            ([0.0, 0.0, -1.0], -self.max[2])
        } else {
            ([0.0, 0.0, 0.0], 0.0)
        }
    }

    // Matches RendOGL ComputeBatchVertexFogFactors (0x20044410, r_FogNoTess == 0)
    // when high_quality is true, and the fast sqrt/LookupFogFactor approximation
    // when high_quality is false.
    fn alpha(self, eye: [f32; 3], point: [f32; 3], high_quality: bool, time_sec: f32) -> f32 {
        let (normal, plane_dist) = self.plane();
        if self.axis == 0 {
            return 0.0;
        }
        let d_eye = eye[0] * normal[0] + eye[1] * normal[1] + eye[2] * normal[2] - plane_dist;
        let d_vert = point[0] * normal[0] + point[1] * normal[1] + point[2] * normal[2] - plane_dist;
        if d_vert <= 0.0 {
            return 0.0;
        }
        let length = ((point[0] - eye[0]).powi(2)
            + (point[1] - eye[1]).powi(2)
            + (point[2] - eye[2]).powi(2))
        .sqrt();
        let density = self
            .fog_gen
            .map_or(self.density, |w| w.eval(time_sec))
            .max(1.0);
        if high_quality {
            let density_factor = 2.0 / (density * density);
            let raw = if d_eye >= 0.0 {
                (d_eye + d_vert) * density_factor * length * 0.5
            } else {
                d_vert * density_factor * 0.5 * (d_vert / (d_vert - d_eye)) * length
            };
            raw.clamp(0.0, 1.0)
        } else {
            let fraction = if d_eye >= 0.0 {
                1.0
            } else {
                (d_vert / (d_vert - d_eye)).clamp(0.0, 1.0)
            };
            ((fraction * length / density).clamp(0.0, 1.0)).sqrt()
        }
    }
}

fn parse_fog_effector_parms(tokens: &[String]) -> Option<([f32; 3], f32, i32, Option<FogWave>)> {
    let mut color = [1.0f32; 3];
    let mut density = 300.0f32;
    let mut axis = 0i32;
    let mut fog_gen: Option<FogWave> = None;
    let mut has_fog = false;
    let mut i = 0usize;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if t.eq_ignore_ascii_case("fogonly") {
            has_fog = true;
        } else if t.eq_ignore_ascii_case("fogparms") && tokens.get(i + 1).map(String::as_str) == Some("(") {
            has_fog = true;
            let mut j = i + 2;
            let mut depth = 1usize;
            while j < tokens.len() && depth > 0 {
                let pt = tokens[j].as_str();
                if pt == "(" {
                    depth += 1;
                } else if pt == ")" {
                    depth -= 1;
                } else if depth == 1 {
                    if pt.eq_ignore_ascii_case("color") && tokens.get(j + 1).map(String::as_str) == Some("(") {
                        if let (Some(r), Some(g), Some(b)) = (
                            tokens.get(j + 2).and_then(|s| s.parse::<f32>().ok()),
                            tokens.get(j + 3).and_then(|s| s.parse::<f32>().ok()),
                            tokens.get(j + 4).and_then(|s| s.parse::<f32>().ok()),
                        ) {
                            if r.is_finite() && g.is_finite() && b.is_finite() {
                                color = [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)];
                            }
                            j += 6;
                            continue;
                        }
                    } else if pt.eq_ignore_ascii_case("density") {
                        let idx = if tokens.get(j + 1).map(String::as_str) == Some("=") { j + 2 } else { j + 1 };
                        if let Some(d) = tokens.get(idx).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()) {
                            density = d.max(1.0);
                            j = idx;
                        }
                    } else if pt.eq_ignore_ascii_case("axis") {
                        let idx = if tokens.get(j + 1).map(String::as_str) == Some("=") { j + 2 } else { j + 1 };
                        if let Some(a) = tokens.get(idx).and_then(|s| s.parse::<i32>().ok()) {
                            axis = a;
                            j = idx;
                        }
                    }
                }
                j += 1;
            }
            i = j;
            continue;
        } else if t.eq_ignore_ascii_case("foggen") && tokens.get(i + 1).map(String::as_str) == Some("(") {
            let mut kind = FogWaveKind::Sin;
            let mut level = 0.0f32;
            let mut amp = 0.0f32;
            let mut phase = 0.0f32;
            let mut freq = 0.0f32;
            let mut j = i + 2;
            let mut depth = 1usize;
            while j < tokens.len() && depth > 0 {
                let pt = tokens[j].as_str();
                if pt == "(" {
                    depth += 1;
                } else if pt == ")" {
                    depth -= 1;
                } else if depth == 1 {
                    let idx = if tokens.get(j + 1).map(String::as_str) == Some("=") { j + 2 } else { j + 1 };
                    if pt.eq_ignore_ascii_case("type") {
                        if let Some(val) = tokens.get(idx) {
                            kind = if val.eq_ignore_ascii_case("square") {
                                FogWaveKind::Square
                            } else if val.eq_ignore_ascii_case("triangle") {
                                FogWaveKind::Triangle
                            } else if val.eq_ignore_ascii_case("sawtooth") {
                                FogWaveKind::SawTooth
                            } else if val.eq_ignore_ascii_case("invsawtooth") || val.eq_ignore_ascii_case("inversesawtooth") {
                                FogWaveKind::InverseSawTooth
                            } else {
                                FogWaveKind::Sin
                            };
                            j = idx;
                        }
                    } else if pt.eq_ignore_ascii_case("level") {
                        if let Some(v) = tokens.get(idx).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()) {
                            level = v;
                            j = idx;
                        }
                    } else if pt.eq_ignore_ascii_case("amp") {
                        if let Some(v) = tokens.get(idx).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()) {
                            amp = v;
                            j = idx;
                        }
                    } else if pt.eq_ignore_ascii_case("phase") {
                        if let Some(v) = tokens.get(idx).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()) {
                            phase = v;
                            j = idx;
                        }
                    } else if pt.eq_ignore_ascii_case("freq") {
                        if let Some(v) = tokens.get(idx).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()) {
                            freq = v;
                            j = idx;
                        }
                    }
                }
                j += 1;
            }
            fog_gen = Some(FogWave { kind, level, amp, phase, freq });
            i = j;
            continue;
        }
        i += 1;
    }
    has_fog.then_some((color, density, axis, fog_gen))
}

fn parse_bsp_fog_volumes(
    bytes: &[u8],
    collision: &CollisionData,
    scripts: Option<&EffectorScriptIndex>,
) -> Vec<Option<BspFogVolume>> {
    let Ok(archive) = crate::renderer::formats::resource::ResourceArchive::parse(bytes) else { return vec![] };
    let Ok(Some(raw)) = archive.read(b"SFog", 32 * 1024 * 1024) else { return vec![] };
    if raw.len() % 72 != 0 { return vec![]; }
    raw.chunks_exact(72).map(|record| {
        let name = std::str::from_utf8(&record[..record[..64].iter().position(|&b| b == 0)?]).ok()?;
        let tokens = scripts?.get(name)?;
        let (color, density, axis, fog_gen) = parse_fog_effector_parms(tokens)?;
        let index = i32::from_le_bytes(record[64..68].try_into().ok()?);
        let brush = collision.brushes.get(usize::try_from(index).ok()?)?;
        let start = usize::try_from(brush[0]).ok()?;
        let sides = collision.brush_sides.get(start..start.checked_add(6)?)?;
        let mut min = [0.0; 3];
        let mut max = [0.0; 3];
        for axis_idx in 0..3 {
            let lo = collision.planes.get(sides[axis_idx * 2].plane)?;
            let hi = collision.planes.get(sides[axis_idx * 2 + 1].plane)?;
            let mut negative = [0.0; 3]; negative[axis_idx] = -1.0;
            let mut positive = [0.0; 3]; positive[axis_idx] = 1.0;
            if lo.normal != negative || hi.normal != positive { return None; }
            min[axis_idx] = -lo.distance;
            max[axis_idx] = hi.distance;
            if !min[axis_idx].is_finite() || !max[axis_idx].is_finite() || min[axis_idx] >= max[axis_idx] { return None; }
        }
        Some(BspFogVolume { min, max, color, density, axis, fog_gen })
    }).collect()
}

#[derive(Clone, Copy)]
struct TeslaSurfaceLayers {
    base_opaque: Option<u32>,
    use_lightmap_env: bool,
    electric: [u32; 2],
    grid: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TeslaScriptSpec {
    base_opaque: Option<&'static str>,
    use_lightmap_env: bool,
    electric: [&'static str; 2],
    grid: Option<&'static str>,
}

// Exact shipped tesla0..tesla7 shapes; unknown modifiers must not enter this preview.
fn tesla_script_spec(tokens: &[String]) -> Option<TeslaScriptSpec> {
    let variants: &[(Option<&str>, bool, &str, &str)] = &[
        (None, true, "none", ""),
        (None, false, "none", "NoLightmap"),
        (Some("t04/wall05c0"), false, "front", "NoLightmap"),
        (Some("T09/LITE03V8"), false, "front", "NoLightmap"),
        (Some("T03/ceil02m1"), false, "front", "NoLightmap"),
    ];
    for &(base_opaque, use_lightmap_env, cull, shinemap_body) in variants {
        let base_layer = if use_lightmap_env {
            "Layer '0' { map = $lightmap blend 'DST_COLOR ZERO' tcGen = Environment }".to_string()
        } else if let Some(base) = base_opaque {
            format!("Layer '0' {{ map = {base} }}")
        } else {
            String::new()
        };
        let (l0, l1) = if use_lightmap_env { ("1", "2") } else { ("0", "1") };
        for (elec_a, elec_b) in [
            ("sfx/electric3", "sfx/electric1"),
            ("sfx/electric6", "sfx/electric4"),
        ] {
            for grid in [None, Some("sfx/grid1")] {
                let grid_layer = grid
                    .map(|g| format!("Layer '2' {{ map = {g} blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' }}"))
                    .unwrap_or_default();
                let expected = format!(
                    "ShineMap {{ {shinemap_body} }} Params {{ Cull = {cull} Sort = Additive }}
                    {base_layer}
                    Layer '{l0}' {{ map = {elec_a} blend 'ONE ONE'
                      rgbGen 'wave' {{ Type = SawTooth Level = 0 Amp = 1 Phase = 0 Freq = 5 }}
                      tcMod {{ Scale {{UScale = 1 VScale = 0.5}}
                        Turbulence {{ Const = 0 Scale = 0.1 Start = 0 Freq = 1 }}
                        Scroll {{UScroll = 1 VScroll = 1}} }} }}
                    Layer '{l1}' {{ map = {elec_b} blend 'ONE ONE'
                      rgbGen 'wave' {{ Type = Sin Level = 0 Amp = 0.5 Phase = 0 Freq = 1 }}
                      tcMod {{ Scale {{UScale = 0.5 VScale = 0.5}}
                        Turbulence {{ Const = 0 Scale = 0.1 Start = 0 Freq = 1 }}
                        Rotate {{Angle = 180}} Scroll {{UScroll = -1 VScroll = -1}} }} }}
                    {grid_layer}"
                );
                if crate::renderer::formats::effector::tokenize_effector_script(expected.as_bytes())
                    .is_ok_and(|expected| expected == tokens)
                {
                    return Some(TeslaScriptSpec {
                        base_opaque,
                        use_lightmap_env,
                        electric: [elec_a, elec_b],
                        grid,
                    });
                }
            }
        }
    }
    None
}

// Scroll, turbulence, and rotating second layer matching RendOGL.dll
// (ApplyPositionWaveToTexcoords, RotateVertexTexcoords, ScrollVertexTexcoords).
fn tesla_uv(uv: [f32; 2], position: [f32; 3], layer: usize, time: f32) -> [f32; 2] {
    let phase = time * std::f32::consts::TAU;
    let u = uv[0] + (((position[0] + position[2]) / 1024.0) * std::f32::consts::TAU + phase).sin() * 0.1;
    let v = uv[1] + ((position[1] / 1024.0) * std::f32::consts::TAU + phase).sin() * 0.1;
    if layer == 0 { [u + time, v * 0.5 + time] }
    else {
        let a = -time * std::f32::consts::PI;
        let (s, c) = a.sin_cos();
        let [u, v] = [u * 0.5 - 0.5, v * 0.5 - 0.5];
        [u * c - v * s + 0.5 - time, u * s + v * c + 0.5 - time]
    }
}

fn tesla_brightness(layer: usize, time: f32) -> f32 {
    if !time.is_finite() { return 0.0; }
    if layer == 0 { (time * 5.0).rem_euclid(1.0) }
    else { (time * std::f32::consts::TAU).sin().mul_add(0.5, 0.0).clamp(0.0, 1.0) }
}

#[derive(Clone, Copy)]
struct SurfaceOverlay {
    texture_id: u32,
    alpha: f32,
    scale: [f32; 2],
    additive: bool,
    turbulence: bool,
    rotate_deg_per_sec: f32,
    scroll: [f32; 2],
}

struct WallAnimation {
    frames: Vec<u32>,
    frame_seconds: f32,
}

impl LoadedSurface {
    fn texture_at(&self, time: f32) -> u32 {
        animated_wall_texture(self.texture_id, self.animation.as_deref(), time)
    }
}

fn animated_wall_texture(base: u32, animation: Option<&WallAnimation>, time: f32) -> u32 {
    let Some(animation) = animation else { return base };
    let frame = wall_sequence_frame(time, animation.frame_seconds, animation.frames.len())
        .and_then(|i| animation.frames.get(i)).copied().unwrap_or(0);
    if frame != 0 { return frame; }
    if base != 0 { return base; }
    animation.frames.iter().copied().find(|&id| id != 0).unwrap_or(0)
}

// Eye-space Z becomes more negative with distance. This is only a
// surface-level approximation: intersecting polygons cannot be ordered here.
fn sort_back_to_front<T>(items: &mut [(f32, T)]) {
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
}

fn surface_eye_depth(center: [f32; 3], rotator: Option<&RotatingBrush>,
    lift: Option<&Lift>, time: f32, view: &[f32; 16]) -> f32
{
    let mut center = rotator.map_or(center, |rot| rot.transform_point(center, time));
    if let Some(lift) = lift {
        for i in 0..3 {
            center[i] += lift.direction[i] * lift.offset;
        }
    }
    view[2] * center[0] + view[6] * center[1] + view[10] * center[2] + view[14]
}

/// Brief bright corona drawn when a shootable flare lamp is destroyed.
#[derive(Clone, Debug)]
struct BreakFlash {
    texture_id: u32,
    center: [f32; 3],
    color: [f32; 3],
    scale: f32,
    start_time: f32,
}

const BREAK_FLASH_SECONDS: f32 = 0.12;

#[derive(Clone, Debug, Default)]
struct ImpactAnimSet {
    explode: Vec<(PolyBlendSpec, Vec<u32>)>,
    plasma: Vec<(PolyBlendSpec, Vec<u32>)>,
    smoke: Vec<(PolyBlendSpec, Vec<u32>)>,
    blood: Vec<(PolyBlendSpec, Vec<u32>)>,
    oil: Vec<(PolyBlendSpec, Vec<u32>)>,
    beam_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    beam_mgun: Option<(PolyBlendSpec, Vec<u32>)>,
    beam_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    proj_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    proj_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    hb_fly_trail: Option<(PolyBlendSpec, Vec<u32>)>,
    hb_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    rocket_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    grenade_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    rocket_sprays: Vec<(ParticleSprayConfig, u32)>,
    grenade_sprays: Vec<(ParticleSprayConfig, u32)>,
    sonic_cloud: Option<(PolyBlendSpec, Vec<u32>)>,
    sonic_preshot: Option<(PolyBlendSpec, Vec<u32>)>,
    mark_bullet: u32,
    mark_burn: u32,
    mark_blood: u32,
    mark_oil: u32,
    mark_hb: u32,
    mark_shadow: u32,
    mark_wake: u32,
    water_bubble: Option<(PolyBlendSpec, Vec<u32>)>,
    shock_wave: Option<(PolyBlendSpec, Vec<u32>)>,
    tele_out: Option<(PolyBlendSpec, Vec<u32>)>,
    player_spawn: Option<(PolyBlendSpec, Vec<u32>)>,
    screen_blood: Option<(PolyBlendSpec, Vec<u32>)>,
    blood_trail: Vec<(PolyBlendSpec, Vec<u32>)>,
    pulser_ribbon: Option<(PolyBlendSpec, Vec<u32>)>,
    friend_sprite: Option<(PolyBlendSpec, Vec<u32>)>,
}

#[derive(Clone, Debug)]
struct SurfaceMarkPoly {
    mover: Option<usize>,
    rotator: Option<usize>,
    verts: Vec<([f32; 3], [f32; 2])>,
}

#[derive(Clone, Debug)]
struct SurfaceMark {
    origin: [f32; 3],
    polygons: Vec<SurfaceMarkPoly>,
    tex_id: u32,
    color: [f32; 4],
    spawn_time: f32,
    lifetime: f32,
    fade_alpha_only: bool,
}

#[derive(Clone, Debug)]
struct SunFlareRenderEntry {
    texture: u32,
    location: f32,
    scale: f32,
    color: [f32; 4],
}

#[derive(Clone, Debug)]
struct MovingWorldEffect {
    inst: PolyBlendInstance,
    vel: Option<[f32; 3]>,
}

#[derive(Clone, Debug)]
struct CurvedSpriteEffect {
    p0: [f32; 3],
    p3: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
    start_time: f32,
    duration: f32,
    radius: f32,
    radius_rate: f32,
    color: [f32; 4],
    frames: Vec<u32>,
    blend_src: u32,
    blend_dst: u32,
    flags: u32,
    u_scale: f32,
}

/// Direction table from `ShineEng.dll` `0x1016e15c..0x1016e3b4` (`ClientSpawnDirectionalMovingEffectObjects`).
const SHOCKWAVE_DIRS: [[f32; 3]; 50] = [
    [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0],
    [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0],
    [1.0, 1.0, 1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, -1.0],
    [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, -1.0], [1.0, -1.0, -1.0],
    [0.0, 1.0, 1.0], [0.0, 1.0, -1.0], [0.0, -1.0, 1.0], [0.0, -1.0, -1.0],
    [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0], [1.0, 0.0, -1.0], [-1.0, 0.0, -1.0],
    [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0], [1.0, -1.0, 0.0], [-1.0, -1.0, 0.0],
    [-0.5, -0.5, -1.0], [-0.5, 0.5, -1.0], [0.5, -0.5, -1.0], [0.5, 0.5, -1.0],
    [-0.5, -0.5, 1.0], [-0.5, 0.5, 1.0], [0.5, -0.5, 1.0], [0.5, 0.5, 1.0],
    [-1.0, -0.5, -0.5], [-1.0, 0.5, -0.5], [-1.0, -0.5, 0.5], [-1.0, 0.5, 0.5],
    [1.0, -0.5, -0.5], [1.0, 0.5, -0.5], [1.0, -0.5, 0.5], [1.0, 0.5, 0.5],
    [-0.5, -1.0, -0.5], [0.5, -1.0, -0.5], [-0.5, -1.0, 0.5], [0.5, -1.0, 0.5],
    [-0.5, 1.0, -0.5], [0.5, 1.0, -0.5], [-0.5, 1.0, 0.5], [0.5, 1.0, 0.5],
];

#[derive(Clone, Debug)]
struct PolyBlendInstance {
    origin: [f32; 3],
    end_origin: Option<[f32; 3]>,
    spec: PolyBlendSpec,
    frames: Vec<u32>,
    start_time: f32,
    is_sky: bool,
    sky_sun_dir: bool,
    attached_lift: Option<usize>,
    attached_rotator: Option<usize>,
    targetname: Option<String>,
    enabled: bool,
}

unsafe fn draw_poly_blend_instance(
    inst: &PolyBlendInstance,
    cam_pos: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    sun_dir: [f32; 3],
    time_sec: f32,
) {
    let base_pos = if inst.is_sky {
        if inst.sky_sun_dir {
            [
                cam_pos[0] + sun_dir[0] * 2000.0,
                cam_pos[1] + sun_dir[1] * 2000.0,
                cam_pos[2] + sun_dir[2] * 2000.0,
            ]
        } else {
            [
                cam_pos[0] + inst.origin[0],
                cam_pos[1] + inst.origin[1],
                cam_pos[2] + inst.origin[2] + 2000.0,
            ]
        }
    } else {
        inst.origin
    };

    let mut color = inst.spec.tint;
    if let Some((_, _, dur)) = inst.spec.rgb_decay
        && dur > 0.0
    {
        let c = ((time_sec - inst.start_time) / dur).max(0.0) * 0.988_235;
        color[0] = c;
        color[1] = c;
        color[2] = c;
    }
    if let Some((start_a, end_a, dur)) = inst.spec.alpha_decay
        && dur > 0.0
    {
        let t = ((time_sec - inst.start_time) / dur).clamp(0.0, 1.0);
        color[3] = start_a + (end_a - start_a) * t;
    }

    unsafe {
        glBlendFunc(inst.spec.blend_src, inst.spec.blend_dst);
        if inst.spec.no_depth_test && !inst.is_sky {
            glDisable(GL_DEPTH_TEST);
        }
        glColor4f(
            color[0].clamp(0.0, 1.0),
            color[1].clamp(0.0, 1.0),
            color[2].clamp(0.0, 1.0),
            color[3].clamp(0.0, 1.0),
        );
        glEnable(GL_TEXTURE_2D);

        for (orient_idx, orient) in inst.spec.orients.iter().enumerate() {
            let tex_id = if inst.spec.is_anim
                && inst.frames.len() > 1
                && inst.spec.frame_seconds > 0.0
            {
                let raw = ((time_sec - inst.start_time) / inst.spec.frame_seconds).floor()
                    as isize
                    + (orient_idx as isize * 2);
                if inst.spec.loop_anim {
                    inst.frames[raw.rem_euclid(inst.frames.len() as isize) as usize]
                } else if raw >= 0 && (raw as usize) < inst.frames.len() {
                    inst.frames[raw as usize]
                } else {
                    continue;
                }
            } else {
                inst.frames[0]
            };
            if tex_id == 0 {
                continue;
            }
            let center = [
                base_pos[0] + orient.offset[0],
                base_pos[1] + orient.offset[1],
                base_pos[2] + orient.offset[2],
            ];
            let dx = center[0] - cam_pos[0];
            let dy = center[1] - cam_pos[1];
            let dz = center[2] - cam_pos[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let (w, h) = if inst.spec.width < 0.0 {
                (dist * (-inst.spec.width) * 0.1, dist * (-inst.spec.height) * 0.1)
            } else if inst.spec.width > 0.0 {
                (inst.spec.width, inst.spec.height)
            } else {
                (10.0, 10.0)
            };
            glBindTexture(GL_TEXTURE_2D, tex_id);
            glBegin(GL_QUADS);
            if inst.spec.is_beam && let Some(end) = inst.end_origin {
                let d = [end[0] - center[0], end[1] - center[1], end[2] - center[2]];
                let d_len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let dir = if d_len > 1e-6 { [d[0] / d_len, d[1] / d_len, d[2] / d_len] } else { [0.0; 3] };
                let perp = [
                    dir[1] * up[2] - dir[2] * up[1],
                    dir[2] * up[0] - dir[0] * up[2],
                    dir[0] * up[1] - dir[1] * up[0],
                ];
                glTexCoord2f(0.0, 0.0);
                glVertex3f(center[0] + perp[0] * w, center[1] + perp[1] * w, center[2] + perp[2] * w);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(center[0] - perp[0] * w, center[1] - perp[1] * w, center[2] - perp[2] * w);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(end[0] - perp[0] * h, end[1] - perp[1] * h, end[2] - perp[2] * h);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(end[0] + perp[0] * h, end[1] + perp[1] * h, end[2] + perp[2] * h);
            } else {
                let ax_r = if orient.billboard { right } else { orient.right };
                let ax_u = if orient.billboard { up } else { orient.up };
                let rx = [ax_r[0] * w, ax_r[1] * w, ax_r[2] * w];
                let uy = [ax_u[0] * h, ax_u[1] * h, ax_u[2] * h];
                glTexCoord2f(0.0, 0.0);
                glVertex3f(center[0] + rx[0] + uy[0], center[1] + rx[1] + uy[1], center[2] + rx[2] + uy[2]);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(center[0] - rx[0] + uy[0], center[1] - rx[1] + uy[1], center[2] - rx[2] + uy[2]);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(center[0] - rx[0] - uy[0], center[1] - rx[1] - uy[1], center[2] - rx[2] - uy[2]);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(center[0] + rx[0] - uy[0], center[1] + rx[1] - uy[1], center[2] + rx[2] - uy[2]);
            }
            glEnd();
        }

        if inst.spec.no_depth_test && !inst.is_sky {
            glEnable(GL_DEPTH_TEST);
        }
    }
}

#[derive(Clone, Debug)]
struct TreeMesh {
    origin: [f32; 3],
    bark_tex: u32,
    leaf_tex: u32,
    bark_tris: Vec<([f32; 3], [f32; 2])>,
    leaf_tris: Vec<([f32; 3], [f32; 2])>,
    attached_lift: Option<usize>,
    attached_rotator: Option<usize>,
}

fn build_procedural_tree(
    origin: [f32; 3],
    spec: &TreeSpec,
    bark_tex: u32,
    leaf_tex: u32,
    mut seed: u32,
) -> TreeMesh {
    let mut next_f = || -> f32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / ((1u32 << 24) as f32)
    };
    let sample = |range: [f32; 2], r: f32| range[0] + (range[1] - range[0]) * r;

    let tree_scale = sample(spec.scale, next_f()).max(4.0);
    let branch_size = sample(spec.branch_size, next_f()).clamp(0.02, 0.45);
    let spread = sample(spec.spread, next_f()).clamp(0.05, 1.5);
    let twist_step = sample(spec.twist, next_f());
    let balance = sample(spec.balance, next_f());
    let fullness = sample(spec.fullness, next_f()).clamp(0.05, 0.95);
    let min_depth = sample(spec.depth, next_f()).clamp(0.02, 0.6);
    let character = sample(spec.character, next_f()).max(0.25);
    let leaf_size = (sample(spec.leaf_size, next_f()) * (character * 0.25).max(0.5)).max(0.5);
    let max_depth = (sample(spec.tree_depth, next_f()).round() as usize).clamp(2, 8);

    const SIDES: usize = 6;
    let mut bark_tris = Vec::new();
    let mut leaf_tris = Vec::new();

    type Mat4 = [f32; 16];
    fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
        let mut out = [0.0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += a[k * 4 + row] * b[col * 4 + k];
                }
                out[col * 4 + row] = sum;
            }
        }
        out
    }
    fn xform_pt(m: &Mat4, p: [f32; 3], origin: [f32; 3], s: f32) -> [f32; 3] {
        [
            origin[0] + (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) * s,
            origin[1] + (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) * s,
            origin[2] + (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) * s,
        ]
    }
    fn rot_axis_scale(ax: [f32; 2], angle_deg: f32, sc: f32) -> Mat4 {
        let len = (ax[0] * ax[0] + ax[1] * ax[1]).sqrt();
        let (ux, uy) = if len > 1e-6 { (ax[0] / len, ax[1] / len) } else { (1.0, 0.0) };
        let half = angle_deg.to_radians() * 0.5;
        let (sh, ch) = half.sin_cos();
        let qx = ux * sh;
        let qy = uy * sh;
        let qw = ch;
        let xx = qx * qx;
        let yy = qy * qy;
        let xy = qx * qy;
        let xw = qx * qw;
        let yw = qy * qw;
        let r = [
            1.0 - 2.0 * yy, 2.0 * xy, -2.0 * yw, 0.0,
            2.0 * xy, 1.0 - 2.0 * xx, 2.0 * xw, 0.0,
            2.0 * yw, -2.0 * xw, 1.0 - 2.0 * (xx + yy), 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        let s = [
            sc, 0.0, 0.0, 0.0,
            0.0, sc, 0.0, 0.0,
            0.0, 0.0, sc, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        mat_mul(&r, &s)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_ring_quads(
        r0: &[[f32; 3]],
        r1: &[[f32; 3]],
        v0: f32,
        v1: f32,
        bark_tris: &mut Vec<([f32; 3], [f32; 2])>,
    ) {
        for s in 0..SIDES {
            let ns = (s + 1) % SIDES;
            let u0 = s as f32 / SIDES as f32;
            let u1 = (s + 1) as f32 / SIDES as f32;
            bark_tris.push((r0[s], [u0, v0]));
            bark_tris.push((r0[ns], [u1, v0]));
            bark_tris.push((r1[ns], [u1, v1]));
            bark_tris.push((r0[s], [u0, v0]));
            bark_tris.push((r1[ns], [u1, v1]));
            bark_tris.push((r1[s], [u0, v1]));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_tip_leaves(
        m: &Mat4,
        origin: [f32; 3],
        tree_scale: f32,
        leaf_size: f32,
        leaf_tris: &mut Vec<([f32; 3], [f32; 2])>,
    ) {
        let p0 = xform_pt(m, [-leaf_size, 0.0, 0.0], origin, tree_scale);
        let p1 = xform_pt(m, [leaf_size, 0.0, 0.0], origin, tree_scale);
        let p2 = xform_pt(m, [leaf_size, 0.0, 2.0 * leaf_size], origin, tree_scale);
        let p3 = xform_pt(m, [-leaf_size, 0.0, 2.0 * leaf_size], origin, tree_scale);
        leaf_tris.push((p0, [0.0, 1.0]));
        leaf_tris.push((p1, [1.0, 1.0]));
        leaf_tris.push((p2, [1.0, 0.0]));
        leaf_tris.push((p0, [0.0, 1.0]));
        leaf_tris.push((p2, [1.0, 0.0]));
        leaf_tris.push((p3, [0.0, 0.0]));

        let q0 = xform_pt(m, [0.0, -leaf_size, 0.0], origin, tree_scale);
        let q1 = xform_pt(m, [0.0, leaf_size, 0.0], origin, tree_scale);
        let q2 = xform_pt(m, [0.0, leaf_size, 2.0 * leaf_size], origin, tree_scale);
        let q3 = xform_pt(m, [0.0, -leaf_size, 2.0 * leaf_size], origin, tree_scale);
        leaf_tris.push((q0, [0.0, 1.0]));
        leaf_tris.push((q1, [1.0, 1.0]));
        leaf_tris.push((q2, [1.0, 0.0]));
        leaf_tris.push((q0, [0.0, 1.0]));
        leaf_tris.push((q2, [1.0, 0.0]));
        leaf_tris.push((q3, [0.0, 0.0]));
    }

    #[allow(clippy::too_many_arguments)]
    fn build_branch(
        m: &Mat4,
        origin: [f32; 3],
        tree_scale: f32,
        branch_size: f32,
        spread: f32,
        twist_step: f32,
        balance: f32,
        fullness: f32,
        min_depth: f32,
        leaf_size: f32,
        max_depth: usize,
        tex_v: f32,
        twist_acc: f32,
        cur_scale: f32,
        level: usize,
        bark_tris: &mut Vec<([f32; 3], [f32; 2])>,
        leaf_tris: &mut Vec<([f32; 3], [f32; 2])>,
        rng: &mut dyn FnMut() -> f32,
    ) -> Vec<[f32; 3]> {
        let next_twist = twist_acc + twist_step;
        let s0 = ((1.0 - fullness).sqrt() + (rng() * 0.3 - 0.1) * balance).clamp(0.0, 1.0);
        let s1 = (fullness.sqrt() + (rng() * 0.3 - 0.1) * balance).clamp(0.0, 1.0);
        let top_scale = s0.max(s1);

        let mut base_ring = Vec::with_capacity(SIDES);
        let mut top_ring = Vec::with_capacity(SIDES);
        for s in 0..SIDES {
            let a = (s as f32) * std::f32::consts::TAU / (SIDES as f32);
            let (sa, ca) = a.sin_cos();
            base_ring.push(xform_pt(m, [ca * branch_size, sa * branch_size, branch_size], origin, tree_scale));
            top_ring.push(xform_pt(
                m,
                [ca * top_scale * branch_size, sa * top_scale * branch_size, 1.0 - branch_size],
                origin,
                tree_scale,
            ));
        }
        let v_mid = tex_v + (1.0 - 2.0 * branch_size);
        let v_next = v_mid + 2.0 * branch_size;
        emit_ring_quads(&base_ring, &top_ring, tex_v, v_mid, bark_tris);

        let translate_z: Mat4 = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 1.0, 1.0,
        ];
        let m_tip = mat_mul(m, &translate_z);
        let (ts, tc) = next_twist.to_radians().sin_cos();
        let next_level = level + 1;

        for (child_s, ang_deg) in [
            (s0, spread * fullness * 90.0),
            (s1, spread * (1.0 - fullness) * -90.0),
        ] {
            let child_m = mat_mul(&m_tip, &rot_axis_scale([tc, ts], ang_deg, child_s));
            if next_level >= max_depth || child_s * cur_scale < min_depth {
                emit_tip_leaves(&child_m, origin, tree_scale, leaf_size, leaf_tris);
            } else {
                let child_base = build_branch(
                    &child_m,
                    origin,
                    tree_scale,
                    branch_size,
                    spread,
                    twist_step,
                    balance,
                    fullness,
                    min_depth,
                    leaf_size,
                    max_depth,
                    v_next,
                    next_twist,
                    child_s * cur_scale,
                    next_level,
                    bark_tris,
                    leaf_tris,
                    rng,
                );
                emit_ring_quads(&top_ring, &child_base, v_mid, v_next, bark_tris);
            }
        }
        base_ring
    }

    let ident: Mat4 = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];
    let root_base = build_branch(
        &ident,
        origin,
        tree_scale,
        branch_size,
        spread,
        twist_step,
        balance,
        fullness,
        min_depth,
        leaf_size,
        max_depth,
        0.0,
        0.0,
        1.0,
        0,
        &mut bark_tris,
        &mut leaf_tris,
        &mut next_f,
    );
    let mut flare_ring = Vec::with_capacity(SIDES);
    for s in 0..SIDES {
        let a = (s as f32) * std::f32::consts::TAU / (SIDES as f32);
        let (sa, ca) = a.sin_cos();
        flare_ring.push([
            origin[0] + ca * branch_size * 1.5 * tree_scale,
            origin[1] + sa * branch_size * 1.5 * tree_scale,
            origin[2],
        ]);
    }
    emit_ring_quads(&flare_ring, &root_base, -branch_size - 0.5, 0.0, &mut bark_tris);

    TreeMesh { origin, bark_tex, leaf_tex, bark_tris, leaf_tris, attached_lift: None, attached_rotator: None }
}

#[derive(Clone, Debug)]
struct SurfaceFlare {
    texture_id: u32,
    center: [f32; 3],
    normal: [f32; 3],
    offset: f32,
    emit_point: bool,
    scale: f32,
    color: [f32; 3],
    light_style: Option<i32>,
    breakable_light_style: Option<i32>,
    no_break: bool,
    fade_start_time: f32,
    fade_end_time: f32,
    fade_alpha: std::cell::Cell<f32>,
    attached_lift: Option<usize>,
    attached_rotator: Option<usize>,
    targetname: Option<String>,
    enabled: bool,
}

#[derive(Clone, Debug)]
struct TeleporterParticle {
    origin: [f32; 3],
    position: [f32; 3],
    velocity: [f32; 3],
    color: [f32; 4],
    color_delta: [f32; 4],
    size: f32,
    size_delta: f32,
    life_remaining: i32,
}

#[derive(Clone, Debug)]
struct TeleporterSpray {
    emitter_origin: [f32; 3],
    particles: Vec<TeleporterParticle>,
    rng: u32,
    accum_dt: f32,
}

impl TeleporterSpray {
    fn new(emitter_origin: [f32; 3], seed: u32) -> Self {
        Self {
            emitter_origin,
            particles: Vec::with_capacity(22),
            rng: seed.max(1),
            accum_dt: 0.0,
        }
    }

    fn next_signed(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x & 0x7fff) as f32 / 16383.5) - 1.0
    }

    fn spawn_one(&mut self) {
        if self.particles.len() >= 22 {
            return;
        }
        let origin = [
            self.next_signed() * 14.0,
            self.next_signed() * 14.0,
            self.next_signed() * 16.0,
        ];
        let life = (200.0 + self.next_signed() * 200.0).round().max(1.0) as i32;
        let inv_life = 1.0 / life as f32;
        let start_color = [0.6, 0.6, 1.0, 1.0];
        let end_color = [0.6, 0.6, 1.0, 0.7];
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let size = (5.0 + self.next_signed() * 1.5).max(0.5);
        let end_size = (5.0 + self.next_signed() * 1.5).max(0.5);
        self.particles.push(TeleporterParticle {
            origin,
            position: origin,
            velocity: [0.0; 3],
            color: start_color,
            color_delta,
            size,
            size_delta: (end_size - size) * inv_life,
            life_remaining: life,
        });
    }

    /// Exact RendOGL `AdvanceParticleMotion` + `ApplyParticleMovementStages` (`Whirl`)
    /// for `teleporter.ses`: `Force (0 0 0.001)`, `Sin(Amp=1500, Freq=0.1)` around `(0 0 1)`.
    fn step(&mut self, dt: f32, time_sec: f32) {
        const TICK_SEC: f32 = 1.0 / 60.0;
        self.accum_dt = (self.accum_dt + dt).min(0.25);
        while self.accum_dt >= TICK_SEC {
            self.accum_dt -= TICK_SEC;
            let angle_rad = (1500.0 * (time_sec * 0.1 * std::f32::consts::TAU).sin()).to_radians();
            let (sin_a, cos_a) = angle_rad.sin_cos();
            let mut idx = 0;
            while idx < self.particles.len() {
                let p = &mut self.particles[idx];
                if p.life_remaining <= 0 {
                    self.particles.swap_remove(idx);
                    continue;
                }
                for axis in 0..3 {
                    p.origin[axis] += p.velocity[axis];
                }
                p.position = [
                    p.origin[0] * cos_a - p.origin[1] * sin_a,
                    p.origin[0] * sin_a + p.origin[1] * cos_a,
                    p.origin[2],
                ];
                p.velocity[2] += 0.001;
                for c in 0..4 {
                    p.color[c] += p.color_delta[c];
                }
                p.size += p.size_delta;
                p.life_remaining -= 1;
                idx += 1;
            }
            let emits = (12.0 + self.next_signed() * 10.0).round().max(0.0) as usize;
            for _ in 0..emits {
                if self.particles.len() >= 22 {
                    break;
                }
                self.spawn_one();
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParticleSprayMode {
    Points,
    Lines,
    PolySegs,
    Polygons,
    Beam,
}

#[derive(Clone, Debug)]
struct ParticleSprayConfig {
    mode: ParticleSprayMode,
    smooth: bool,
    start_pos: [f32; 3],
    var_start_pos: [f32; 3],
    total_particles: usize,
    emits: i32,
    var_emits: i32,
    yaw: f32,
    var_yaw: f32,
    pitch: f32,
    var_pitch: f32,
    speed: f32,
    var_speed: f32,
    life: i32,
    var_life: i32,
    start_color: [f32; 4],
    var_start_color: [f32; 4],
    end_color: [f32; 4],
    var_end_color: [f32; 4],
    force: [f32; 3],
    size: f32,
    start_size: f32,
    var_start_size: f32,
    end_size: f32,
    var_end_size: f32,
    segm_offs: f32,
    segms_max: usize,
    emitter_life: Option<f32>,
    texture_name: Option<Vec<u8>>,
    blend_src: u32,
    blend_dst: u32,
}

#[derive(Clone, Debug)]
struct SprayParticle {
    origin: [f32; 3],
    position: [f32; 3],
    prev_position: [f32; 3],
    velocity: [f32; 3],
    color: [f32; 4],
    prev_color: [f32; 4],
    color_delta: [f32; 4],
    size: f32,
    size_delta: f32,
    life_remaining: i32,
}

#[derive(Clone, Debug)]
struct ParticleSprayInstance {
    emitter_origin: [f32; 3],
    entity_yaw_deg: f32,
    config: ParticleSprayConfig,
    texture_id: u32,
    particles: Vec<SprayParticle>,
    rng: u32,
    accum_dt: f32,
    /// Seconds of emission left for one-shot bursts (`None` = emit forever).
    emit_remaining: Option<f32>,
    /// Total lifetime particle emission cap (`Some(total_particles)` when `Life < 0`).
    max_total_emits: Option<usize>,
    emitted_total: usize,
    /// Orientation frame (forward, right, up) for sprays aimed along a surface normal.
    basis: Option<[[f32; 3]; 3]>,
    /// Start time of an attached dynamic light (`dwEffects & 0x100` in `ClientUpdateAndQueueSnapshotObject`).
    dlight_start_time: Option<f32>,
    base_origin: [f32; 3],
    attached_lift: Option<usize>,
    attached_rotator: Option<usize>,
    targetname: Option<String>,
    enabled: bool,
}

impl ParticleSprayInstance {
    fn new(emitter_origin: [f32; 3], entity_yaw_deg: f32, config: ParticleSprayConfig, seed: u32) -> Self {
        let cap = config.total_particles.min(2048);
        let max_total_emits = config
            .emitter_life
            .is_some_and(|l| l < 0.0)
            .then_some(config.total_particles);
        Self {
            emitter_origin,
            entity_yaw_deg,
            config,
            texture_id: 0,
            particles: Vec::with_capacity(cap),
            rng: seed.max(1),
            accum_dt: 0.0,
            emit_remaining: None,
            max_total_emits,
            emitted_total: 0,
            basis: None,
            dlight_start_time: None,
            base_origin: emitter_origin,
            attached_lift: None,
            attached_rotator: None,
            targetname: None,
            enabled: true,
        }
    }

    fn finished(&self) -> bool {
        let done_emitting = self.emit_remaining.is_some_and(|r| r <= 0.0)
            || self.max_total_emits.is_some_and(|m| self.emitted_total >= m);
        done_emitting && self.particles.is_empty()
    }

    fn next_signed(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x & 0x7fff) as f32 / 16383.5) - 1.0
    }

    fn spawn_one(&mut self) {
        if self.particles.len() >= self.config.total_particles {
            return;
        }
        let origin = std::array::from_fn(|i| {
            self.config.start_pos[i] + self.next_signed() * self.config.var_start_pos[i]
        });
        let pitch_deg = -(self.config.pitch + self.next_signed() * self.config.var_pitch);
        let base_yaw = if self.basis.is_some() { 0.0 } else { self.entity_yaw_deg };
        let yaw_deg = base_yaw + self.config.yaw + self.next_signed() * self.config.var_yaw;
        let (sp, cp) = pitch_deg.to_radians().sin_cos();
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        let speed = self.config.speed + self.next_signed() * self.config.var_speed;
        let local = [cp * cy * speed, cp * sy * speed, -sp * speed];
        let velocity = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| f[i] * local[0] + r[i] * local[1] + u[i] * local[2]),
            None => local,
        };
        let life = (self.config.life as f32 + self.next_signed() * self.config.var_life as f32)
            .round()
            .max(1.0) as i32;
        let inv_life = 1.0 / life as f32;
        let start_color = std::array::from_fn(|i| {
            (self.config.start_color[i] + self.next_signed() * self.config.var_start_color[i])
                .clamp(0.0, 1.0)
        });
        let end_color: [f32; 4] = std::array::from_fn(|i| {
            (self.config.end_color[i] + self.next_signed() * self.config.var_end_color[i])
                .clamp(0.0, 1.0)
        });
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let start_size = (self.config.start_size + self.next_signed() * self.config.var_start_size).max(0.0);
        let end_size = (self.config.end_size + self.next_signed() * self.config.var_end_size).max(0.0);
        let size_delta = (end_size - start_size) * inv_life;
        self.particles.push(SprayParticle {
            origin,
            position: origin,
            prev_position: origin,
            velocity,
            color: start_color,
            prev_color: start_color,
            color_delta,
            size: start_size,
            size_delta,
            life_remaining: life,
        });
    }

    /// Fixed 60 Hz step matching `RendOGL` `SpawnParticleFromPool` + `AdvanceParticleMotion`.
    fn step(&mut self, dt: f32) {
        const TICK_SEC: f32 = 1.0 / 60.0;
        self.accum_dt = (self.accum_dt + dt).min(0.25);
        while self.accum_dt >= TICK_SEC {
            self.accum_dt -= TICK_SEC;
            let mut idx = 0;
            while idx < self.particles.len() {
                let p = &mut self.particles[idx];
                if p.life_remaining <= 0 {
                    self.particles.swap_remove(idx);
                    continue;
                }
                p.prev_position = p.position;
                for axis in 0..3 {
                    p.origin[axis] += p.velocity[axis];
                    p.velocity[axis] += self.config.force[axis];
                }
                p.position = p.origin;
                p.prev_color = p.color;
                for c in 0..4 {
                    p.color[c] += p.color_delta[c];
                }
                p.size = (p.size + p.size_delta).max(0.0);
                p.life_remaining -= 1;
                idx += 1;
            }
            let emitting = match &mut self.emit_remaining {
                Some(rem) => {
                    *rem -= TICK_SEC;
                    *rem > 0.0
                }
                None => true,
            };
            let mut emits = if !emitting { 0 } else {
                (self.config.emits as f32
                    + self.next_signed() * self.config.var_emits as f32)
                    .round()
                    .max(0.0) as usize
            };
            if let Some(max_total) = self.max_total_emits {
                emits = emits.min(max_total.saturating_sub(self.emitted_total));
                self.emitted_total += emits;
            }
            for _ in 0..emits {
                if self.particles.len() >= self.config.total_particles {
                    break;
                }
                self.spawn_one();
            }
        }
    }
}

fn parse_particle_spray_config(tokens: &[String]) -> Option<ParticleSprayConfig> {
    let effector = parse_ui_effector_body(tokens).ok()?;
    let spray = effector
        .client_effects
        .iter()
        .find(|ce| ce.name.eq_ignore_ascii_case("ParticleSpray"))?;
    let (blend_src, blend_dst) = if effector.blend_enabled {
        (effector.blend_src, effector.blend_dst)
    } else {
        (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)
    };
    let mut cfg = ParticleSprayConfig {
        mode: ParticleSprayMode::Points,
        smooth: false,
        start_pos: [0.0; 3],
        var_start_pos: [0.0; 3],
        total_particles: 30,
        emits: 1,
        var_emits: 0,
        yaw: 0.0,
        var_yaw: 0.0,
        pitch: 0.0,
        var_pitch: 0.0,
        speed: 0.0,
        var_speed: 0.0,
        life: 60,
        var_life: 0,
        start_color: [1.0; 4],
        var_start_color: [0.0; 4],
        end_color: [1.0, 1.0, 1.0, 0.0],
        var_end_color: [0.0; 4],
        force: [0.0; 3],
        size: 1.0,
        start_size: 1.0,
        var_start_size: 0.0,
        end_size: 1.0,
        var_end_size: 0.0,
        segm_offs: 0.25,
        segms_max: 1,
        emitter_life: None,
        texture_name: effector.texture_name.clone(),
        blend_src,
        blend_dst,
    };

    fn read_scalar(tokens: &[String], i: &mut usize) -> Option<f32> {
        if tokens.get(*i + 1).map(String::as_str) == Some("=") {
            *i += 2;
        } else {
            *i += 1;
        }
        tokens.get(*i)?.parse::<f32>().ok().filter(|v| v.is_finite())
    }
    fn read_vec3(tokens: &[String], i: &mut usize) -> Option<[f32; 3]> {
        if tokens.get(*i + 1).map(String::as_str) != Some("(") {
            return None;
        }
        let x = tokens.get(*i + 2)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let y = tokens.get(*i + 3)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let z = tokens.get(*i + 4)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        *i += 5;
        Some([x, y, z])
    }
    fn read_vec4(tokens: &[String], i: &mut usize) -> Option<[f32; 4]> {
        if tokens.get(*i + 1).map(String::as_str) != Some("(") {
            return None;
        }
        let r = tokens.get(*i + 2)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let g = tokens.get(*i + 3)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let b = tokens.get(*i + 4)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let a = tokens.get(*i + 5)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        *i += 6;
        Some([r, g, b, a])
    }

    let mut has_supported_mode = false;
    let st = &spray.tokens;
    let mut i = 0;
    while i < st.len() {
        let tok = st[i].as_str();
        if tok.eq_ignore_ascii_case("startpos") {
            if let Some(v) = read_vec3(st, &mut i) { cfg.start_pos = v; }
        } else if tok.eq_ignore_ascii_case("varstartpos") {
            if let Some(v) = read_vec3(st, &mut i) { cfg.var_start_pos = v; }
        } else if tok.eq_ignore_ascii_case("totalparticles") {
            if let Some(v) = read_scalar(st, &mut i) {
                cfg.total_particles = (v.round().max(1.0) as usize).min(2048);
            }
        } else if tok.eq_ignore_ascii_case("emits") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.emits = v.round().max(0.0) as i32; }
        } else if tok.eq_ignore_ascii_case("varemits") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.var_emits = v.round().max(0.0) as i32; }
        } else if tok.eq_ignore_ascii_case("life") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.emitter_life = Some(v); }
        } else if tok.eq_ignore_ascii_case("particle") && st.get(i + 1).map(String::as_str) == Some("(") {
            let mut j = i + 2;
            let mut depth = 1usize;
            while j < st.len() && depth > 0 {
                let pt = st[j].as_str();
                if pt == "(" { depth += 1; }
                else if pt == ")" { depth -= 1; }
                else if depth == 1 {
                    if pt.eq_ignore_ascii_case("points") {
                        cfg.mode = ParticleSprayMode::Points;
                        has_supported_mode = true;
                    } else if pt.eq_ignore_ascii_case("lines") {
                        cfg.mode = ParticleSprayMode::Lines;
                        has_supported_mode = true;
                    } else if pt.eq_ignore_ascii_case("polysegs") {
                        cfg.mode = ParticleSprayMode::PolySegs;
                        has_supported_mode = true;
                    } else if pt.eq_ignore_ascii_case("polygons") {
                        cfg.mode = ParticleSprayMode::Polygons;
                        has_supported_mode = true;
                    } else if pt.eq_ignore_ascii_case("beam") {
                        cfg.mode = ParticleSprayMode::Beam;
                        has_supported_mode = true;
                    } else if pt.eq_ignore_ascii_case("smooth") {
                        cfg.smooth = true;
                    } else if pt.eq_ignore_ascii_case("yaw") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.yaw = v; }
                    } else if pt.eq_ignore_ascii_case("varyaw") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.var_yaw = v; }
                    } else if pt.eq_ignore_ascii_case("pitch") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.pitch = v; }
                    } else if pt.eq_ignore_ascii_case("varpitch") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.var_pitch = v; }
                    } else if pt.eq_ignore_ascii_case("speed") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.speed = v; }
                    } else if pt.eq_ignore_ascii_case("varspeed") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.var_speed = v; }
                    } else if pt.eq_ignore_ascii_case("life") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.life = v.round().max(1.0) as i32; }
                    } else if pt.eq_ignore_ascii_case("varlife") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.var_life = v.round().max(0.0) as i32; }
                    } else if pt.eq_ignore_ascii_case("startcolor") {
                        if let Some(v) = read_vec4(st, &mut j) { cfg.start_color = v; }
                    } else if pt.eq_ignore_ascii_case("varstartcolor") {
                        if let Some(v) = read_vec4(st, &mut j) { cfg.var_start_color = v; }
                    } else if pt.eq_ignore_ascii_case("endcolor") {
                        if let Some(v) = read_vec4(st, &mut j) { cfg.end_color = v; }
                    } else if pt.eq_ignore_ascii_case("varendcolor") {
                        if let Some(v) = read_vec4(st, &mut j) { cfg.var_end_color = v; }
                    } else if pt.eq_ignore_ascii_case("force") {
                        if let Some(v) = read_vec3(st, &mut j) { cfg.force = v; }
                    } else if pt.eq_ignore_ascii_case("size") {
                        if let Some(v) = read_scalar(st, &mut j) {
                            cfg.size = v.max(0.5);
                            cfg.start_size = v.max(0.0);
                            cfg.end_size = v.max(0.0);
                        }
                    } else if pt.eq_ignore_ascii_case("startsize") {
                        if let Some(v) = read_scalar(st, &mut j) {
                            cfg.size = v.max(0.5);
                            cfg.start_size = v.max(0.0);
                        }
                    } else if pt.eq_ignore_ascii_case("varstartsize") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.var_start_size = v.max(0.0); }
                    } else if pt.eq_ignore_ascii_case("endsize") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.end_size = v.max(0.0); }
                    } else if pt.eq_ignore_ascii_case("varendsize") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.var_end_size = v.max(0.0); }
                    } else if pt.eq_ignore_ascii_case("segmoffs") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.segm_offs = v.max(0.0); }
                    } else if pt.eq_ignore_ascii_case("segmsmax") {
                        if let Some(v) = read_scalar(st, &mut j) { cfg.segms_max = v.round().max(1.0) as usize; }
                    }
                }
                j += 1;
            }
            i = j;
            continue;
        }
        i += 1;
    }

    has_supported_mode.then_some(cfg)
}
#[derive(Clone, Debug)]
struct LightStyleState {
    style_index: i32,
    targetname: Option<String>,
    on: bool,
}

#[derive(Clone, Debug)]
struct TargetSpeaker {
    origin: [f32; 3],
    noises: Vec<String>,
    volume: f32,
    attenuation: f32,
    tradius: f32,
    randomwait: f32,
    spawnflags: u32,
    next_play_time: f32,
    last_index: Option<usize>,
    rng: u32,
    pvs_gated: bool,
}

#[derive(Clone, Debug)]
struct BreakableBrush {
    model: usize,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    health: f32,
    max_health: f32,
    respawn_time: f32,
    respawn_timer: f32,
    debris_count: usize,
    target: Option<String>,
    sound_start: Option<String>,
    broken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DebrisKind {
    Debris,
    Cartridge,
    Gib(usize),
}

#[derive(Clone, Debug)]
struct DebrisFragment {
    kind: DebrisKind,
    pos: [f32; 3],
    vel: [f32; 3],
    angles: [f32; 3],
    avel: [f32; 3],
    ttl: f32,
    trail_accum: f32,
    bounced_once: bool,
}

#[derive(Clone, Debug)]
struct SmokeTrailPuff {
    pos: [f32; 3],
    radius: f32,
    angle_rad: f32,
    start_time: f32,
    end_time: f32,
    alpha: f32,
    is_bubble: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldEffectKind {
    TeleOut,
    PlayerSpawn,
    ShockWave,
    PulserRibbon,
    BloodTrail,
}

pub const PLAYER_RADIUS: f32 = 16.0;
// Default standing bounds in ShineEng 0x101221a0: [-16,-16,0]..[16,16,64].
pub const PLAYER_HEIGHT: f32 = 64.0;
pub const PLAYER_EYE_HEIGHT: f32 = 48.0;
// ShineEng 0x10116dc1 sets the death deadline to server time + 2 seconds;
// ServerProcessClientMoveCommand tests current time strictly after it.
const BOT_RESPAWN_DELAY: f32 = 2.0;
// ServerProcessClientMoveCommand passes this mask to player movement.
const CONTENTS_SOLID_MASK: u32 = 0x0201_0103;
const CONTENTS_LAVA: u32 = 0x8;
const CONTENTS_SLIME: u32 = 0x10;
const CONTENTS_WATER: u32 = 0x20;
const CONTENTS_LIQUID_MASK: u32 = CONTENTS_LAVA | CONTENTS_SLIME | CONTENTS_WATER;
const CONTENTS_LADDER: u32 = 0x2000_0000;
const SURF_NODRAW: u32 = 0x80;

// ServerObjectGetCollisionModel builds a six-plane hull for non-BSP
// objects. Keep the native player's existing one-unit vertical inset for the
// moving box; the target uses its full standing bounds.
fn trace_actor_box(start: [f32; 3], end: [f32; 3], feet: [f32; 3])
    -> Option<crate::renderer::formats::slv::BrushTrace>
{
    trace_box_against_actor(start, end, feet,
        [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0],
        [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0])
}

fn trace_box_against_actor(start: [f32; 3], end: [f32; 3], feet: [f32; 3],
    moving_min: [f32; 3], moving_max: [f32; 3])
    -> Option<crate::renderer::formats::slv::BrushTrace>
{
    use crate::renderer::formats::slv::{Plane, trace_convex_brush};
    let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
    let max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT];
    let planes: [Plane; 6] = std::array::from_fn(|i| {
        let axis = i / 2;
        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut normal = [0.0; 3];
        normal[axis] = sign;
        Plane { normal, distance: if sign > 0.0 { max[axis] } else { -min[axis] },
            source_type: axis as i32, sign_bits: 0 }
    });
    trace_convex_brush(&planes, start, end, moving_min, moving_max)
}

fn nearest_projectile_actor(start: [f32; 3], end: [f32; 3], wall_fraction: f32,
    actors: impl Iterator<Item = (usize, [f32; 3])>) -> Option<(usize, f32)>
{
    actors.filter_map(|(index, feet)| {
        let hit = trace_box_against_actor(start, end, feet, [-4.0; 3], [4.0; 3])?;
        let fraction = if hit.start_solid { 0.0 } else { hit.fraction };
        (fraction < wall_fraction).then_some((index, fraction))
    }).min_by(|a, b| a.1.total_cmp(&b.1))
}

#[derive(Clone, Debug)]
pub struct JumpPadTrigger {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub velocity: [f32; 3],
    pub continuous_push: bool,
}

#[derive(Clone, Debug)]
pub struct TeleportTrigger {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub dest_origin: [f32; 3],
    pub dest_yaw: f32,
    pub max_speed: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct HurtTrigger {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub damage: i32,
    pub interval: f32,
    pub active: bool,
    pub targetname: Option<String>,
    pub toggleable: bool,
}

#[derive(Clone, Debug)]
struct GravityTrigger {
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    gravity: f32,
    active: bool,
    targetname: Option<String>,
}

/// Preview of moving func_door brushes.
/// Timing and obstruction handling are approximations, not an engine port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MoverSoundSet {
    sound_start: Option<String>,
    sound_run: Option<String>,
    sound_stop: Option<String>,
    sound_idle: Option<String>,
}

fn parse_mover_sounds(ent: &ParsedEntity<'_>, use_door_defaults: bool) -> MoverSoundSet {
    let pick = |keys: &[&str]| -> Option<String> {
        keys.iter()
            .find_map(|k| ent.get(k).and_then(|v| normalize_speaker_sound(v)))
    };
    let sound_start = pick(&["startsound", "sound_start"])
        .or_else(|| use_door_defaults.then(|| "elevator/fast_platf_start.wav".to_string()));
    let sound_run = pick(&["runsound", "sound", "sound_run"])
        .or_else(|| use_door_defaults.then(|| "elevator/fast_platf_go.wav".to_string()));
    let sound_stop = pick(&["stopsound", "sound_stop", "sound_end"])
        .or_else(|| use_door_defaults.then(|| "elevator/fast_platf_end.wav".to_string()));
    let sound_idle = pick(&["staysound", "staisound", "sound_idle"]);
    MoverSoundSet { sound_start, sound_run, sound_stop, sound_idle }
}

#[derive(Clone, Debug, Default)]
struct AreaPortalGraph {
    num_areas: usize,
    connections: Vec<i32>,
    area_flood: Vec<usize>,
}

impl AreaPortalGraph {
    fn from_leaves(leaves: &[crate::renderer::formats::slv::Leaf]) -> Self {
        let num_areas = leaves.iter().map(|l| l.area).filter(|&a| a >= 0).max().map_or(0, |m| m as usize + 1);
        let mut graph = Self {
            num_areas,
            connections: vec![0; num_areas * num_areas],
            area_flood: vec![0; num_areas],
        };
        graph.rebuild_flood();
        graph
    }

    fn rebuild_flood(&mut self) {
        self.area_flood.fill(0);
        let mut flood_id = 0usize;
        let mut stack = Vec::new();
        for start in 0..self.num_areas {
            if self.area_flood[start] != 0 {
                continue;
            }
            flood_id += 1;
            self.area_flood[start] = flood_id;
            stack.push(start);
            while let Some(a) = stack.pop() {
                for b in 0..self.num_areas {
                    if self.area_flood[b] == 0 && self.connections[a * self.num_areas + b] > 0 {
                        self.area_flood[b] = flood_id;
                        stack.push(b);
                    }
                }
            }
        }
    }

    fn set_portal(&mut self, a: usize, b: usize, open: bool) {
        if a >= self.num_areas || b >= self.num_areas || a == b {
            return;
        }
        let delta = if open { 1 } else { -1 };
        let idx1 = a * self.num_areas + b;
        let idx2 = b * self.num_areas + a;
        self.connections[idx1] = (self.connections[idx1] + delta).max(0);
        self.connections[idx2] = (self.connections[idx2] + delta).max(0);
        self.rebuild_flood();
    }

    fn areas_connected(&self, a: i32, b: i32) -> bool {
        if self.num_areas <= 1 {
            return true;
        }
        if a < 0 || b < 0 {
            return false;
        }
        let (a, b) = (a as usize, b as usize);
        if a >= self.num_areas || b >= self.num_areas {
            return true;
        }
        self.area_flood[a] == self.area_flood[b]
    }
}

fn collect_box_areas(
    collision: &CollisionData,
    node_idx: i32,
    box_min: [f32; 3],
    box_max: [f32; 3],
) -> Option<(usize, usize)> {
    let mut stack = vec![node_idx];
    let mut areas = [None, None];
    while let Some(idx) = stack.pop() {
        if idx < 0 {
            let leaf_idx = (!idx) as usize;
            if let Some(leaf) = collision.leaves.get(leaf_idx) && leaf.area >= 0 {
                let area = leaf.area as usize;
                if areas[0].is_none() {
                    areas[0] = Some(area);
                } else if areas[0] != Some(area) && areas[1].is_none() {
                    areas[1] = Some(area);
                    return Some((areas[0].unwrap(), area));
                }
            }
            continue;
        }
        let Some(node) = collision.nodes.get(idx as usize) else { continue; };
        let Some(plane) = collision.planes.get(node.plane) else { continue; };
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        for axis in 0..3 {
            if plane.normal[axis] >= 0.0 {
                lo += plane.normal[axis] * box_min[axis];
                hi += plane.normal[axis] * box_max[axis];
            } else {
                lo += plane.normal[axis] * box_max[axis];
                hi += plane.normal[axis] * box_min[axis];
            }
        }
        if hi >= plane.distance {
            stack.push(node.children[0]);
        }
        if lo <= plane.distance {
            stack.push(node.children[1]);
        }
    }
    None
}

#[derive(Clone, Copy, Debug)]
struct TrainWaypoint {
    pos: [f32; 3],
    wait: f32,
    teleport: bool,
}

#[derive(Clone, Debug)]
struct Lift {
    targetname: Option<String>,
    target: Option<String>,
    spawnflags: u32,
    first_node: i32,
    initial_bounds_min: [f32; 3],
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    trigger_min: [f32; 3],
    trigger_max: [f32; 3],
    distance: f32,
    direction: [f32; 3],
    automatic: bool,
    speed: f32,
    offset: f32,
    phase: LiftPhase,
    sounds: MoverSoundSet,
    waypoints: Vec<TrainWaypoint>,
    waypoint_idx: usize,
    waypoint_wait: f32,
    portal_areas: Option<(usize, usize)>,
    portal_open: bool,
}

impl Lift {
    fn translation(&self) -> [f32; 3] {
        [
            (self.bounds_min[0] - self.initial_bounds_min[0]) + self.direction[0] * self.offset,
            (self.bounds_min[1] - self.initial_bounds_min[1]) + self.direction[1] * self.offset,
            (self.bounds_min[2] - self.initial_bounds_min[2]) + self.direction[2] * self.offset,
        ]
    }
}

// Preview: timing, pushing and damage are approximate.
#[derive(Clone, Debug)]
struct RotatingBrush {
    targetname: Option<String>,
    origin: [f32; 3],
    axis: [f32; 3],
    speed: f32,
    starts_on: bool,
    active: bool,
    base_angle: f32,
    changed_at: f32,
    damage: i32,
    first_node: i32,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    sounds: MoverSoundSet,
    door_target_angle: Option<f32>,
    door_wait: f32,
    door_phase: LiftPhase,
    door_angle: f32,
    door_automatic: bool,
    trigger_min: [f32; 3],
    trigger_max: [f32; 3],
    portal_areas: Option<(usize, usize)>,
    portal_open: bool,
}

impl RotatingBrush {
    fn angle(&self, time: f32) -> f32 {
        if self.door_target_angle.is_some() {
            return self.door_angle;
        }
        let elapsed = if self.active && time.is_finite() { (time - self.changed_at).max(0.0) } else { 0.0 };
        ((self.base_angle as f64 + elapsed as f64 * self.speed as f64) % 360.0) as f32
    }

    fn toggle(&mut self, time: f32) {
        if self.door_target_angle.is_some() {
            self.door_phase = match self.door_phase {
                LiftPhase::Bottom | LiftPhase::Down => LiftPhase::Up,
                LiftPhase::Waiting(_) | LiftPhase::Up => LiftPhase::Down,
            };
            self.active = !matches!(self.door_phase, LiftPhase::Bottom);
            return;
        }
        self.base_angle = self.angle(time);
        self.changed_at = time;
        self.active = !self.active;
    }

    fn transform_point(&self, p: [f32; 3], time: f32) -> [f32; 3] {
        let p = self.rotate_vector(p, time, false);
        std::array::from_fn(|i| self.origin[i] + p[i])
    }

    fn rotate_vector(&self, p: [f32; 3], time: f32, inverse: bool) -> [f32; 3] {
        let angle = self.angle(time) * if inverse { -1.0 } else { 1.0 };
        let (s, c) = angle.to_radians().sin_cos();
        let [x, y, z] = self.axis;
        let dot = x*p[0] + y*p[1] + z*p[2];
        let cross = [y*p[2]-z*p[1], z*p[0]-x*p[2], x*p[1]-y*p[0]];
        std::array::from_fn(|i| p[i]*c + cross[i]*s + self.axis[i]*dot*(1.0-c))
    }

    fn local_point(&self, p: [f32; 3], time: f32) -> [f32; 3] {
        self.rotate_vector(std::array::from_fn(|i| p[i] - self.origin[i]), time, true)
    }
}

#[derive(Clone, Debug)]
struct RotatorTrigger {
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    targets: Vec<usize>,
    inside: bool,
}

fn rotator_box_contents(collision: &CollisionData, rot: &RotatingBrush,
    min: [f32; 3], max: [f32; 3], time: f32) -> u32
{
    // Conservative enclosure of the inverse-rotated player box.
    let mut local_min = [f32::INFINITY; 3];
    let mut local_max = [f32::NEG_INFINITY; 3];
    for mask in 0..8 {
        let corner = std::array::from_fn(|i| if mask & (1 << i) == 0 { min[i] } else { max[i] });
        let local = rot.local_point(corner, time);
        for i in 0..3 {
            local_min[i] = local_min[i].min(local[i]);
            local_max[i] = local_max[i].max(local[i]);
        }
    }
    if (0..3).all(|i| local_max[i] > rot.bounds_min[i] && local_min[i] < rot.bounds_max[i]) {
        collision.box_contents(local_min, local_max, rot.first_node).unwrap_or(0)
    } else { 0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LiftPhase { Bottom, Up, Waiting(f32), Down }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoorSounds {
    pub started: bool,
    pub moving: bool,
    pub stopped: bool,
    pub one_shots: Vec<(String, [f32; 3])>,
    pub active_loops: Vec<(String, [f32; 3])>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerupKind {
    Fatality,
    Protector,
    Boomer,
    Pack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    Health { amount: i32, overheal: bool },
    Armor { amount: i32, max_armor: i32 },
    Weapon { weapon_idx: usize, ammo_amount: i32 },
    Ammo { weapon_idx: usize, amount: i32 },
    Powerup(PowerupKind),
    Medipack,
}

fn pickup_visual_yaw(kind: PickupKind, yaw: f32, time_sec: f32) -> f32 {
    if matches!(kind, PickupKind::Armor { .. } | PickupKind::Weapon { .. }) {
        (yaw + time_sec * 90.0) % 360.0
    } else {
        yaw
    }
}

#[derive(Clone, Debug)]
pub struct PickupItem {
    pub origin: [f32; 3],
    pub yaw: f32,
    pub kind: PickupKind,
    pub model_index: usize,
    pub respawn_timer: f32,
    pub despawn_timer: Option<f32>,
    drop_to_floor: bool,
}

// Approximate the original 0x100646a0 downward box trace with conservative
// world-brush overlap. Moving objects and curved patches are not traced yet.
fn drop_pickup_to_world(collision: &CollisionData, first_node: i32, origin: [f32; 3],
                        mins: [f32; 3], maxs: [f32; 3]) -> [f32; 3] {
    let intersects = |distance: f32| {
        let min = [origin[0] + mins[0], origin[1] + mins[1], origin[2] + mins[2] - distance];
        let max = [origin[0] + maxs[0], origin[1] + maxs[1], origin[2] + maxs[2]];
        collision.box_contents(min, max, first_node).ok().map(|c| c & 0x103 != 0)
    };
    if intersects(0.0) != Some(false) || intersects(2000.0) != Some(true) { return origin; }
    let (mut clear, mut blocked) = (0.0, 2000.0);
    for _ in 0..18 {
        let middle = (clear + blocked) * 0.5;
        match intersects(middle) {
            Some(false) => clear = middle,
            Some(true) => blocked = middle,
            None => return origin,
        }
    }
    [origin[0], origin[1], origin[2] - clear]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DominationPoint {
    pub origin: [f32; 3],
    pub owner_team: u8,
    pub score_timer: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponDef {
    pub name: &'static str,
    pub hand_smd: &'static str,
    pub fire_interval: f32,
    pub damage: i32,
    pub is_projectile: bool,
    pub projectile_speed: f32,
    pub projectile_gravity: f32,
    pub ammo_per_shot: i32,
    pub color: [f32; 3],
}

// Cadences are estimates derived from the selected engine's descriptor frames
// and the shipped 0.033s action time, not measured shot-to-shot runtime data.
// MachineGun and HyperBlaster use steady-state loop events; Elektra invokes
// its beam event on every action frame. Rifle uses the default w_rifle_delay.
pub const WEAPONS: [WeaponDef; 9] = [
    WeaponDef { name: "Pistol", hand_smd: "hands/pistol.smd", fire_interval: 0.330, damage: 8, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 0, color: [1.0, 0.85, 0.35] },
    WeaponDef { name: "MachineGun", hand_smd: "hands/machinegun.smd", fire_interval: 0.1485, damage: 12, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [1.0, 0.75, 0.25] },
    WeaponDef { name: "Shotgun", hand_smd: "hands/shotgun.smd", fire_interval: 0.495, damage: 64, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [1.0, 0.55, 0.20] },
    WeaponDef { name: "Grenade Launcher", hand_smd: "hands/glauncher.smd", fire_interval: 0.891, damage: 90, is_projectile: true, projectile_speed: 720.0, projectile_gravity: 800.0, ammo_per_shot: 1, color: [0.35, 0.95, 0.35] },
    WeaponDef { name: "Rifle", hand_smd: "hands/rifle.smd", fire_interval: 2.2968, damage: 100, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.35, 0.85, 1.0] },
    WeaponDef { name: "Rocket Launcher", hand_smd: "hands/rlauncher.smd", fire_interval: 0.660, damage: 110, is_projectile: true, projectile_speed: 1050.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [1.0, 0.35, 0.15] },
    // Default Arcade profile damage and DLL-default w_blaster_speed. Native
    // does not yet load rules/config overrides or Tactical weapon damage.
    WeaponDef { name: "HyperBlaster", hand_smd: "hands/hyperblaster.smd", fire_interval: 0.099, damage: 17, is_projectile: true, projectile_speed: 1400.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.25, 0.65, 1.0] },
    WeaponDef { name: "Elektra", hand_smd: "hands/elektra.smd", fire_interval: 0.033, damage: 7, is_projectile: false, projectile_speed: 0.0, projectile_gravity: 0.0, ammo_per_shot: 1, color: [0.65, 0.85, 1.0] },
    WeaponDef { name: "Sonic", hand_smd: "hands/supersonic.smd", fire_interval: 2.640, damage: 140, is_projectile: true, projectile_speed: 500.0, projectile_gravity: 0.0, ammo_per_shot: 100, color: [0.95, 0.35, 1.0] },
];

#[derive(Clone, Debug)]
pub struct WeaponRulesOverrides {
    pub damages: [i32; 9],
    pub kicks: [i32; 9],
    pub shotgun_pellets: usize,
    pub shotgun_hspread: i32,
    pub shotgun_vspread: i32,
    pub grenade_radius: f32,
    pub missile_radius: f32,
    pub rifle_delay: f32,
    pub sonic_shot_size: i32,
    pub sonic_life_time: f32,
    pub sonic_prepare_buhhh_time: f32,
    pub sonic_cloud_radius: f32,
    pub sonic_cloud_max_damage: f32,
    pub sonic_max_wind_speed: f32,
    pub sonic_max_quake_amplitude: f32,
    pub sonic_quake_wavelength: f32,
    pub sonic_quake_h_wave_amplitude: f32,
    pub tactical_mode: bool,
    pub tct_critical_piersing: f32,
    pub tct_piersing_damage: f32,
    pub tct_piersing_factor: f32,
    pub tct_drop_of_blood: f32,
    pub tct_max_organ_damage: f32,
    pub tct_max_organ_piersing: f32,
    pub tct_medipack_power: f32,
    pub tct_medipack_piersing_factor: f32,
    pub tct_medipack_damage_factor: f32,
    pub tct_min_leg_damage: f32,
    pub tct_max_leg_damage: f32,
    pub tct_min_jump_speed: f32,
    pub tct_healthitem_in_tactical: bool,
    pub tct_knockback_factor: f32,
    pub tct_self_radius_damage_factor: f32,
    pub tct_buhhh_kick_factor: f32,
}

impl Default for WeaponRulesOverrides {
    fn default() -> Self {
        Self {
            damages: WEAPONS.map(|w| w.damage),
            kicks: [8, 8, 8, 20, 12, 30, 4, 0, 100],
            shotgun_pellets: 8,
            shotgun_hspread: 1200,
            shotgun_vspread: 1200,
            grenade_radius: 180.0,
            missile_radius: 150.0,
            rifle_delay: 2.12,
            sonic_shot_size: 100,
            sonic_life_time: 3.0,
            sonic_prepare_buhhh_time: 0.7,
            sonic_cloud_radius: 150.0,
            sonic_cloud_max_damage: 120.0,
            sonic_max_wind_speed: 1000.0,
            sonic_max_quake_amplitude: 500.0,
            sonic_quake_wavelength: 256.0,
            sonic_quake_h_wave_amplitude: 0.8,
            tactical_mode: false,
            tct_critical_piersing: 20.0,
            tct_piersing_damage: 1.0,
            tct_piersing_factor: 0.02,
            tct_drop_of_blood: 0.1,
            tct_max_organ_damage: 100.0,
            tct_max_organ_piersing: 100.0,
            tct_medipack_power: 100.0,
            tct_medipack_piersing_factor: 0.1,
            tct_medipack_damage_factor: 0.2,
            tct_min_leg_damage: 30.0,
            tct_max_leg_damage: 100.0,
            tct_min_jump_speed: 120.0,
            tct_healthitem_in_tactical: false,
            tct_knockback_factor: 1.0,
            tct_self_radius_damage_factor: 1.0,
            tct_buhhh_kick_factor: 1.0,
        }
    }
}

/// Tactical jump speed throttling matching `GetEntityHealthFactorNormalized` (`0x1005c410`).
pub fn tactical_jump_speed(normal_jump: f32, leg_damage: i16, rules: &WeaponRulesOverrides) -> f32 {
    if !rules.tactical_mode {
        return normal_jump;
    }
    let dmg = f32::from(leg_damage);
    if dmg <= rules.tct_min_leg_damage {
        return normal_jump;
    }
    if dmg > rules.tct_max_leg_damage {
        return rules.tct_min_jump_speed;
    }
    let span = (rules.tct_max_leg_damage - rules.tct_min_leg_damage).max(1e-3);
    ((rules.tct_max_leg_damage - dmg) * (normal_jump - rules.tct_min_jump_speed)) / span + rules.tct_min_jump_speed
}

/// Hit-location index (`0` = torso, `2` = legs, `3` = head) and Tactical damage multiplier
/// matching `ApplyEntityDamageAndKnockback` (`0x101131e0`).
pub fn tactical_hit_location_and_multiplier(hit_z: f32, feet_z: f32, view_height: f32) -> (usize, f32) {
    let dz = hit_z - feet_z;
    if dz < 30.0 {
        (2, 0.5)
    } else if dz <= view_height - 4.0 {
        (0, 1.0)
    } else {
        (3, 1.4)
    }
}

/// Per-second Tactical bleed damage rate matching `ProcessPlayerEntityDamageAndPhysics` (`0x101183b0`).
pub fn tactical_bleed_dps(bleed: &[i8; 4], rules: &WeaponRulesOverrides) -> f32 {
    if !rules.tactical_mode {
        return 0.0;
    }
    let mut dps = 0.0f32;
    for &b in bleed {
        let val = f32::from(b);
        if val > rules.tct_critical_piersing {
            dps += (val - rules.tct_critical_piersing) * rules.tct_piersing_factor + rules.tct_piersing_damage;
        }
    }
    dps
}

/// Packs `nOrgan_state` bitfield matching `CEntity::GetEntityInventoryItemFlags` (`0x1005c320`).
/// Bits `0..2` torso, `3..5` arms, `6..8` legs, `9..11` head; bit `14` (`0x4000`) auto-heal active.
pub fn tactical_organ_state_bits(
    organ_damage: [i16; 4],
    organ_bleed: [i8; 4],
    critical_piercing: f32,
    auto_heal_active: bool,
) -> u32 {
    let mut flags = if auto_heal_active { 0x4000u32 } else { 0 };
    for i in 0..4 {
        let dmg = organ_damage[i];
        let mut region = if dmg >= 50 { 2 } else if dmg >= 15 { 1 } else { 0 };
        if f32::from(organ_bleed[i]) > critical_piercing {
            region |= 4;
        }
        flags |= region << (i * 3);
    }
    flags
}

/// Directional damage view kick matching `ClientComputeDirectionalViewResponse` (`0x100118f0`).
/// Returns `(damage_pitch, damage_roll)` degrees before `0.5s` decay.
pub fn compute_directional_damage_kick(
    health: i32,
    damage: i32,
    attacker_pos: Option<[f32; 3]>,
    player_pos: [f32; 3],
    yaw_deg: f32,
    pitch_deg: f32,
) -> (f32, f32) {
    let scale = if health < 40 { 1.0 } else { 40.0 / health.max(1) as f32 };
    let dmg = (damage.max(0) as f32 * scale).clamp(5.0, 10.0);
    let Some(apos) = attacker_pos else {
        return (-dmg, 0.0);
    };
    let dx = apos[0] - player_pos[0];
    let dy = apos[1] - player_pos[1];
    let dz = apos[2] - player_pos[2];
    let len = (dx * dx + dy * dy + dz * dz).sqrt();
    if len <= 1e-4 {
        return (-dmg, 0.0);
    }
    let dir = [dx / len, dy / len, dz / len];
    let yr = yaw_deg.to_radians();
    let pr = pitch_deg.to_radians();
    let fwd = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
    let right = [yr.cos(), yr.sin(), 0.0];
    let f_dot = fwd[0] * dir[0] + fwd[1] * dir[1] + fwd[2] * dir[2];
    let r_dot = right[0] * dir[0] + right[1] * dir[1] + right[2] * dir[2];
    (-(f_dot * dmg), r_dot * dmg)
}

/// Armor damage absorption matching `ApplyArmorDamageAbsorption` (`0x10113cf0`).
/// Returns the damage absorbed; deducts armor points from `*armor`.
pub fn apply_armor_absorption(damage: i32, armor: &mut i32, tactical: bool, hit_location: usize) -> i32 {
    if damage <= 0 || *armor <= 0 {
        return 0;
    }
    let dmg_f = damage as f32;
    let armor_f = *armor as f32;
    let (absorbed, armor_used) = if !tactical {
        let abs = (dmg_f * 0.7).min(armor_f) as i32;
        let used = (dmg_f * 0.7 - 2.0).max(0.0);
        (abs, used)
    } else if hit_location == 0 {
        let factor = 0.75 + armor_f * 0.01 * 0.05;
        let abs = (dmg_f * factor).min(armor_f) as i32;
        let used = (dmg_f * 0.25 - 1.0).max(0.0);
        (abs, used)
    } else if matches!(hit_location, 1..=3) || hit_location == usize::MAX {
        let abs = (dmg_f * 0.15).min(armor_f) as i32;
        let used = (dmg_f * 0.1 - 0.5).max(0.0);
        (abs, used)
    } else {
        return damage;
    };
    *armor = (armor_f - armor_used).max(0.0) as i32;
    absorbed
}

/// Tactical medipack healing matching `ApplyMedipackTacticalHealing` (`0x101187d0`).
/// Stops critical bleeding (`> tct_critical_piersing`) first, then general bleeding,
/// and splits remaining power 50/50 between HP (up to `max_health`, capped at 100) and organ damage.
pub fn apply_medipack_tactical_healing(
    health: &mut i32,
    max_health: i32,
    organ_damage: &mut [i16; 4],
    organ_bleed: &mut [i8; 4],
    rules: &WeaponRulesOverrides,
) {
    if *health <= 0 {
        return;
    }
    let mut power = rules.tct_medipack_power;
    let pierce_factor = rules.tct_medipack_piersing_factor.max(0.1);
    let damage_factor = rules.tct_medipack_damage_factor;
    let crit_pierce = rules.tct_critical_piersing;

    let total_bleed: f32 = organ_bleed.iter().map(|&b| f32::from(b).max(0.0)).sum();
    let total_organ_dmg: f32 = organ_damage.iter().map(|&d| f32::from(d).max(0.0)).sum();
    let organ_cost = total_organ_dmg * damage_factor;

    if total_bleed * pierce_factor > power {
        for b in organ_bleed.iter_mut() {
            let val = f32::from(*b);
            if val > crit_pierce && power > 0.0 {
                let excess = val - crit_pierce;
                let max_clear = power / pierce_factor;
                let cleared = excess.min(max_clear);
                power = (power - cleared * pierce_factor).max(0.0);
                *b = (val - cleared).round().max(0.0) as i8;
            }
        }
    }
    if power > 0.0 {
        for b in organ_bleed.iter_mut() {
            let val = f32::from(*b);
            if val > 0.0 && power > 0.0 {
                let max_clear = power / pierce_factor;
                let cleared = val.min(max_clear);
                power = (power - cleared * pierce_factor).max(0.0);
                *b = (val - cleared).round().max(0.0) as i8;
            }
        }
    }

    if power <= 0.0 {
        return;
    }
    let half = power * 0.5;
    let mut hp_budget = half;
    let mut organ_budget = half;
    if organ_cost < half {
        hp_budget += half - organ_cost;
    }
    if *health > 100 {
        organ_budget += hp_budget;
        hp_budget = 0.0;
    }
    let missing_hp = (max_health - *health).max(0) as f32;
    if missing_hp < hp_budget {
        organ_budget += hp_budget - missing_hp;
        hp_budget = missing_hp;
    }
    *health = (*health + hp_budget.round() as i32).min(max_health);

    if organ_budget > 0.0 && damage_factor > 0.0 {
        let per_organ_cap = organ_budget / (4.0 * damage_factor);
        for d in organ_damage.iter_mut() {
            let val = f32::from(*d);
            if val > 0.0 && organ_budget > 0.0 {
                let heal = val.min(per_organ_cap).min(organ_budget / damage_factor);
                organ_budget = (organ_budget - heal * damage_factor).max(0.0);
                *d = (val - heal).round().max(0.0) as i16;
            }
        }
        if organ_budget > 0.0 {
            for d in organ_damage.iter_mut() {
                let val = f32::from(*d);
                if val > 0.0 && organ_budget > 0.0 {
                    let heal = val.min(organ_budget / damage_factor);
                    organ_budget = (organ_budget - heal * damage_factor).max(0.0);
                    *d = (val - heal).round().max(0.0) as i16;
                }
            }
        }
    }
}

pub fn parse_weapon_rules_from_script(bytes: &[u8], mod_game: &str) -> WeaponRulesOverrides {
    let mut out = WeaponRulesOverrides::default();
    out.tactical_mode = mod_game.eq_ignore_ascii_case("Tactical");
    let text = String::from_utf8_lossy(bytes);
    let mut in_mod = false;
    let mut depth = 0i32;
    let target = format!(".ModGame '{mod_game}'");
    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if !in_mod {
            if line.eq_ignore_ascii_case(&target) {
                in_mod = true;
                depth = 0;
            }
            continue;
        }
        if line.starts_with('(') {
            depth += 1;
            continue;
        }
        if line.starts_with(')') {
            depth -= 1;
            if depth <= 0 {
                break;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if let Ok(iv) = val.parse::<i32>() {
                match key {
                    "w_pistol_damage" => out.damages[0] = iv,
                    "w_pistol_kick" => out.kicks[0] = iv,
                    "w_machinegun_damage" => out.damages[1] = iv,
                    "w_machinegun_kick" => out.kicks[1] = iv,
                    "w_shotgun_damage" => out.damages[2] = iv,
                    "w_shotgun_kick" => out.kicks[2] = iv,
                    "w_shotgun_nlead" if iv > 0 => out.shotgun_pellets = iv as usize,
                    "w_shotgun_hspread" if iv >= 0 => out.shotgun_hspread = iv,
                    "w_shotgun_vspread" if iv >= 0 => out.shotgun_vspread = iv,
                    "w_grenade_damage" => out.damages[3] = iv,
                    "w_rifle_damage" => out.damages[4] = iv,
                    "w_rifle_kick" => out.kicks[4] = iv,
                    "w_missile_damage" => out.damages[5] = iv,
                    "w_hyperblaster_damage" => out.damages[6] = iv,
                    "w_hyperblaster_kick" => out.kicks[6] = iv,
                    "w_sonicmaxdamage" => out.damages[8] = iv,
                    "w_sonic_shot_size" if iv > 0 => out.sonic_shot_size = iv,
                    "tct_healthitem_in_tactical" => out.tct_healthitem_in_tactical = iv != 0,
                    _ => {}
                }
            }
            if let Ok(fv) = val.parse::<f32>() {
                match key {
                    "w_grenade_damage_radius" if fv > 0.0 => out.grenade_radius = fv,
                    "w_missile_damage_radius" if fv > 0.0 => out.missile_radius = fv,
                    "w_rifle_delay" if fv > 0.0 => out.rifle_delay = fv,
                    "w_sonic_life_time" if fv > 0.0 => out.sonic_life_time = fv,
                    "w_sonicpreparebuhhhtime" if fv >= 0.0 => out.sonic_prepare_buhhh_time = fv,
                    "w_sonicdamagecloudradius" if fv > 0.0 => out.sonic_cloud_radius = fv,
                    "w_soniccloudmaxdamage" if fv >= 0.0 => out.sonic_cloud_max_damage = fv,
                    "w_sonicmaxwindspeed" if fv >= 0.0 => out.sonic_max_wind_speed = fv,
                    "w_sonicmaxquakeamplitude" if fv >= 0.0 => out.sonic_max_quake_amplitude = fv,
                    "w_sonicquakewavelength" if fv > 0.0 => out.sonic_quake_wavelength = fv,
                    "w_sonicquake_h_waveamplitude" if fv >= 0.0 => out.sonic_quake_h_wave_amplitude = fv,
                    "tct_critical_piersing" if fv >= 0.0 => out.tct_critical_piersing = fv,
                    "tct_piersing_damage" if fv >= 0.0 => out.tct_piersing_damage = fv,
                    "tct_piersing_factor" if fv >= 0.0 => out.tct_piersing_factor = fv,
                    "tct_drop_of_blood" if fv > 0.0 => out.tct_drop_of_blood = fv,
                    "tct_max_organ_damage" if fv > 0.0 => out.tct_max_organ_damage = fv,
                    "tct_max_organ_piersing" if fv > 0.0 => out.tct_max_organ_piersing = fv,
                    "tct_medipack_power" if fv > 0.0 => out.tct_medipack_power = fv,
                    "tct_medipack_piersing_factor" if fv > 0.0 => out.tct_medipack_piersing_factor = fv,
                    "tct_medipack_damage_factor" if fv >= 0.0 => out.tct_medipack_damage_factor = fv,
                    "tct_knockback_factor" if fv >= 0.0 => out.tct_knockback_factor = fv,
                    "tct_self_radius_damage_factor" if fv >= 0.0 => out.tct_self_radius_damage_factor = fv,
                    "tct_buhhh_kick_factor" if fv >= 0.0 => out.tct_buhhh_kick_factor = fv,
                    "tct_min_leg_damage" if fv >= 0.0 => out.tct_min_leg_damage = fv,
                    "tct_max_leg_damage" if fv > 0.0 => out.tct_max_leg_damage = fv,
                    "tct_min_jump_speed" if fv >= 0.0 => out.tct_min_jump_speed = fv,
                    _ => {}
                }
            }
        }
    }
    out
}

#[test]
fn hyperblaster_uses_arcade_damage_and_default_projectile_speed() {
    let weapon = WEAPONS[6];
    assert_eq!(weapon.damage, 17);
    assert_eq!(weapon.projectile_speed, 1400.0);
    assert_eq!(weapon.ammo_per_shot, 1);
    assert_eq!(weapon.projectile_gravity, 0.0);
    assert!(weapon.is_projectile);
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub weapon_idx: usize,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub gravity: f32,
    pub bounce: bool,
    pub color: [f32; 3],
    pub ttl: f32,
    pub in_water: bool,
    pub spawn_time: f32,
    pub next_trail_time: f32,
    pub owner_bot: Option<usize>,
}

/// Default-view HyperBlaster spawn: six units right and eight below the eye.
/// The original projectile initializer rounds each origin component.
pub fn hyperblaster_spawn_position(eye: [f32; 3], yaw_radians: f32) -> [f32; 3] {
    let right = [yaw_radians.cos(), yaw_radians.sin(), 0.0];
    std::array::from_fn(|i| (eye[i] + right[i] * 6.0 - if i == 2 { 8.0 } else { 0.0 }).round())
}

#[test]
fn blaster_spawn_uses_view_right_and_rounds_world_coordinates() {
    assert_eq!(hyperblaster_spawn_position([10.4, -10.5, 48.5], 0.0), [16.0, -11.0, 41.0]);
    let pos = hyperblaster_spawn_position([10.0, 20.0, 48.0], std::f32::consts::FRAC_PI_2);
    assert_eq!(pos, [10.0, 26.0, 40.0]);
    let pos = hyperblaster_spawn_position([0.0, 0.0, 48.0], std::f32::consts::PI);
    assert_eq!(pos, [-6.0, 0.0, 40.0]);
}

impl Projectile {
    pub fn initial_lifetime(weapon_idx: usize) -> f32 {
        match weapon_idx {
            3 => 2.0,
            // InitializeBlasterProjectile schedules detonation at server time + 60.
            6 => 60.0,
            _ => 4.0,
        }
    }

    /// Advance the blaster only as far as its expiry, even for a long update.
    pub fn blaster_step_time(&mut self, dt: f32) -> (f32, bool) {
        let step = dt.max(0.0).min(self.ttl.max(0.0));
        self.ttl = (self.ttl - step).max(0.0);
        (step, self.ttl <= 0.0)
    }
}

#[test]
fn blaster_lifetime_limits_last_step_and_preserves_other_weapon_defaults() {
    assert_eq!(Projectile::initial_lifetime(6), 60.0);
    assert_eq!(Projectile::initial_lifetime(3), 2.0);
    assert_eq!(Projectile::initial_lifetime(5), 4.0);
    let mut projectile = Projectile { weapon_idx: 6, pos: [0.0; 3], vel: [0.0; 3],
        gravity: 0.0, bounce: false, color: [0.0; 3], ttl: 60.0, in_water: false, spawn_time: 0.0, next_trail_time: 0.0, owner_bot: None };
    assert_eq!(projectile.blaster_step_time(59.5), (59.5, false));
    assert_eq!(projectile.blaster_step_time(1.0), (0.5, true));
    assert_eq!(projectile.blaster_step_time(1.0), (0.0, true));
}

#[derive(Clone, Debug)]
pub struct ImpactEffect {
    pub pos: [f32; 3],
    pub beam_start: Option<[f32; 3]>,
    pub color: [f32; 3],
    pub ttl: f32,
    pub size: f32,
    pub blood: bool,
    pub oil: bool,
    pub weapon_idx: Option<usize>,
}

/// Approximate, deterministic hit particles; these are not original blood decals.
fn blood_preview_particles(origin: [f32; 3], ttl: f32) -> Vec<[f32; 3]> {
    if !ttl.is_finite() || ttl <= 0.0 || origin.iter().any(|v| !v.is_finite()) {
        return Vec::new();
    }
    let age = (0.5 - ttl).clamp(0.0, 0.5);
    const VELOCITIES: [[f32; 3]; 5] = [
        [-18.0, -8.0, 32.0], [15.0, -12.0, 44.0], [8.0, 16.0, 37.0],
        [-12.0, 14.0, 25.0], [1.0, 2.0, 50.0],
    ];
    VELOCITIES.iter().map(|v| [
        origin[0] + v[0] * age,
        origin[1] + v[1] * age,
        origin[2] + v[2] * age - 80.0 * age * age,
    ]).collect()
}

struct LoadedPickupModel {
    mesh: crate::renderer::formats::smd::SmdModelData,
    texture_id: u32,
}

struct LoadedFlagModel {
    mesh: crate::renderer::formats::smd::SmdModelData,
    color: [f32; 4],
    chrome_texture_id: u32,
    chrome_alpha: f32,
}

struct LoadedBotModel {
    model: LoadedPickupModel,
    actions: Vec<crate::renderer::formats::sma::Action>,
    weapon_bone: Option<usize>,
}

fn player_weapon_bone(data: &Path, model: &[u8], bones: &[Vec<u8>]) -> Option<usize> {
    use crate::renderer::formats::sms_animation::{alias_basename, parse_named_bone_aliases, resolve_bone_alias};
    let descriptor = format!("{}.txt", std::str::from_utf8(model).ok()?);
    let text = std::fs::read_to_string(find_relative_file_ci(data, &["models", "players", &descriptor])?).ok()?;
    let alias = format!("{}.sms", alias_basename(&text)?);
    let text = std::fs::read_to_string(find_relative_file_ci(data, &["models", "players", &alias])?).ok()?;
    resolve_bone_alias(&parse_named_bone_aliases(&text).ok()?, bones, b"Weapon")
}

// Prefer the model's compiled actions; some shipped players only have the
// FileAnim text script named by their descriptor.
fn player_animation_actions(data: &Path, model: &[u8]) -> Vec<crate::renderer::formats::sma::Action> {
    use crate::renderer::formats::{sma::parse_actions, sms_animation::{animation_basename, parse_player_actions}};
    let Ok(name) = std::str::from_utf8(model) else { return Vec::new() };
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Vec::new();
    }
    let compiled = format!("{name}.sma");
    if let Some(actions) = find_relative_file_ci(data, &["models", "players", &compiled])
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| parse_actions(&bytes).ok())
        .filter(|actions| !actions.is_empty())
    {
        return actions;
    }
    let descriptor = format!("{name}.txt");
    let Some(text) = find_relative_file_ci(data, &["models", "players", &descriptor])
        .and_then(|path| std::fs::read_to_string(path).ok()) else { return Vec::new() };
    let Some(basename) = animation_basename(&text) else { return Vec::new() };
    let script = format!("{basename}.sms");
    find_relative_file_ci(data, &["models", "players", &script])
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| parse_player_actions(&text).ok())
        .unwrap_or_default()
}

#[cfg(test)]
#[test]
fn bot_locomotion_samples_shipped_player_actions() {
    let root = std::path::Path::new("../NMG/HTT/Data/models/players");
    for name in ["ron", "baster", "cat", "lr300", "robo", "soldier"] {
        let smd = root.join(format!("{name}.smd"));
        let sma = root.join(format!("{name}.sma"));
        if !smd.exists() || !sma.exists() { continue; }
        let mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(smd).unwrap()).unwrap();
        let actions = crate::renderer::formats::sma::parse_actions(&std::fs::read(sma).unwrap()).unwrap();
        let skeleton = mesh.skeleton.as_ref().unwrap();
        for (speed, expected) in [(0.0, b"staying_legs".as_slice()),
            (100.0, b"walking_legs"), (250.0, b"running_legs")] {
            let (action, frame, next, fraction) = bot_animation_sample(&actions, [speed, 0.0, 0.0], 0.35).unwrap();
            assert!(action.name.eq_ignore_ascii_case(expected));
            let pose = skeleton.animated_world_rigid_vertices(&mesh.vertices, action, frame, next, fraction).unwrap();
            assert_eq!(pose.len(), mesh.vertices.len());
            assert!(pose.iter().flatten().all(|v| v.is_finite()));
            let slots = bot_animation_slots(&actions, [speed, 0.0, 0.0], 0.35, None, 0, 0.0).unwrap();
            assert_eq!(slots.len(), 2, "{name}");
            let layered = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &slots, true).unwrap();
            assert_eq!(layered.len(), pose.len());
            assert_ne!(layered, pose, "{name}");
            let firing = bot_animation_slots(&actions, [speed, 0.0, 0.0], 0.35, Some(0.06), 0, 0.0).unwrap();
            assert_eq!(firing.len(), 2);
            assert!(actions[firing[1].action_index].name.eq_ignore_ascii_case(b"firing_pistol"));
            let fired = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &firing, true).unwrap();
            assert_ne!(fired, layered, "{name}");
        }
        let start = bot_death_slot(&actions, 0.0, 2).expect("shipped death action");
        let end = bot_death_slot(&actions, 1000.0, 2).unwrap();
        assert_eq!((end.frame, end.next_frame, end.fraction), (61, 61, 0.0));
        let initial = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &[start], true).unwrap();
        let corpse = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &[end], true).unwrap();
        assert_ne!(initial, corpse, "{name}");
        assert!(corpse.iter().flatten().all(|v| v.is_finite()));
        assert!(bot_death_slot(&actions, f32::NAN, 2).is_none());
        assert!(bot_death_slot(&actions, -1.0, 2).is_none());
        assert!(bot_animation_sample(&actions, [0.0; 3], f32::NAN).is_none());
    }
}

#[cfg(test)]
#[test]
fn bot_pistol_attachment_follows_shipped_weapon_alias() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let player_dir = data.join("models/players");
    let mesh = crate::renderer::formats::smd::SmdModelData::parse(
        &std::fs::read(player_dir.join("ron.smd")).unwrap()).unwrap();
    let skeleton = mesh.skeleton.as_ref().unwrap();
    let bone = player_weapon_bone(data, b"ron", &skeleton.bone_names).unwrap();
    assert!(skeleton.bone_names[bone].eq_ignore_ascii_case(b"R_wrist"));
    let actions = crate::renderer::formats::sma::parse_actions(
        &std::fs::read(player_dir.join("ron.sma")).unwrap()).unwrap();
    let first = bot_animation_slots(&actions, [0.0; 3], 0.0, None, 0, 0.0).unwrap();
    let firing = bot_animation_slots(&actions, [0.0; 3], 0.0, Some(0.06), 0, 0.0).unwrap();
    let idle = skeleton.layered_pose_matrices(&actions, &first, true).unwrap()[bone];
    let firing = skeleton.layered_pose_matrices(&actions, &firing, true).unwrap()[bone];
    assert_ne!(idle, firing);
    assert!(firing.iter().all(|v| v.is_finite()));
    assert!(player_weapon_bone(data, b"missing", &skeleton.bone_names).is_none());
    let mut pistol = crate::renderer::formats::smd::SmdModelData::parse(
        &std::fs::read(data.join("models/hands/pistol.smd")).unwrap()).unwrap();
    assert!(pistol.prepare_rigid_player_preview());
    assert!(pistol.skeleton.as_ref().unwrap().shipped_hand_flash_range(b"hands/pistol.smd").is_some());
}

#[cfg(test)]
#[test]
fn shipped_players_load_actions_and_animate_without_compiled_sma() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    for name in ["fatman", "kc_301f", "paul", "rd_600m", "rock_ray", "lr300"] {
        let filename = format!("{name}.smd");
        let path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(mesh.prepare_rigid_player_preview(), "{name}");
        let actions = player_animation_actions(data, name.as_bytes());
        assert!(!actions.is_empty(), "{name}");
        let skeleton = mesh.skeleton.as_ref().unwrap();
        let source = mesh.rigid_source_vertices.as_deref().unwrap();
        let idle = bot_animation_slots(&actions, [0.0; 3], 0.35, None, 0, 0.0).unwrap();
        let running = bot_animation_slots(&actions, [250.0, 0.0, 0.0], 0.35, None, 0, 0.0).unwrap();
        let pose = |slots: &[crate::renderer::formats::sma::PoseSlot]| {
            skeleton.layered_rigid_vertices(source, &actions, slots, true).unwrap()
        };
        let idle = pose(&idle);
        let running = pose(&running);
        assert_ne!(idle, running, "{name}");
        assert!(running.iter().flatten().all(|v| v.is_finite()), "{name}");
        let death = bot_death_slot(&actions, 0.5, 2).unwrap();
        assert!(pose(&[death]).iter().flatten().all(|v| v.is_finite()), "{name}");
        assert!(player_weapon_bone(data, name.as_bytes(), &skeleton.bone_names).is_some(), "{name}");
    }
    assert!(player_animation_actions(data, b"../fatman").is_empty());
}

// Native preview: choose a leg action from horizontal velocity, looping over
// the keys actually present. This is not the original action state machine.
fn bot_animation_sample(actions: &[crate::renderer::formats::sma::Action],
    velocity: [f32; 3], time: f32) -> Option<(&crate::renderer::formats::sma::Action, u16, u16, f32)>
{
    if !time.is_finite() || velocity.iter().any(|v| !v.is_finite()) { return None; }
    let speed = velocity[0].hypot(velocity[1]);
    let name: &[u8] = if speed < 10.0 { b"staying_legs" }
        else if speed < 160.0 { b"walking_legs" } else { b"running_legs" };
    let action = actions.iter().find(|action| action.name.eq_ignore_ascii_case(name))?;
    let frame_time = action.frame_time.filter(|v| v.is_finite() && *v > 0.0)?;
    let last = action.tracks.iter().flat_map(|track| track.keys.iter())
        .map(|key| key.frame).max()?;
    if last == 0 { return Some((action, 0, 0, 0.0)); }
    let frame = (f64::from(time.max(0.0)) / f64::from(frame_time)).rem_euclid(f64::from(last));
    let current = frame.floor() as u16;
    Some((action, current, current + 1, frame.fract() as f32))
}

fn bot_animation_slots(actions: &[crate::renderer::formats::sma::Action],
    velocity: [f32; 3], time: f32, fire_age: Option<f32>, active_weapon: usize, pain_remaining: f32) -> Option<Vec<crate::renderer::formats::sma::PoseSlot>>
{
    use crate::renderer::formats::sma::PoseSlot;
    let (base, frame, next_frame, fraction) = bot_animation_sample(actions, velocity, time)?;
    let base_index = actions.iter().position(|a| std::ptr::eq(a, base))?;
    let mut slots = vec![PoseSlot { action_index: base_index, frame, next_frame, fraction,
        flags: 8, blend_mode: 0, first: 0, last: 0, mode6_progress: None }];
    let moving = velocity[0].hypot(velocity[1]) >= 10.0;
    let firing = fire_age.is_some_and(|age| age.is_finite() && age >= 0.0);
    let fire_name: &[u8] = match active_weapon {
        1 => b"firing_machinegun",
        2 => b"firing_shotgun2",
        3 => b"firing_glauncher",
        4 => b"firing_rifle",
        5 => b"firing_rlauncher",
        6 => b"firing_blaster",
        7 | 8 => b"firing_sonic",
        _ => b"firing_pistol",
    };
    let name: &[u8] = if firing { fire_name }
        else if moving { b"running_pistol2" } else { b"staying_pistol" };
    if let Some((action_index, action)) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(name))
        .or_else(|| if firing {
            actions.iter().enumerate().find(|(_, action)| action.name.eq_ignore_ascii_case(b"firing_pistol"))
        } else { None })
    {
        let last = if moving && !firing { 20u16 } else { 5u16 };
        if let Some(frame_time) = action.frame_time.filter(|v| v.is_finite() && *v > 0.0) {
            let frame = if firing {
                (f64::from(fire_age.unwrap()) / (f64::from(frame_time) * 0.8))
                    .min(f64::from(last) - 0.000001)
            } else {
                (f64::from(time.max(0.0)) / f64::from(frame_time)).rem_euclid(f64::from(last))
            };
            let current = frame.floor() as u16;
            slots.push(PoseSlot { action_index, frame: current, next_frame: current + 1,
                fraction: frame.fract() as f32, flags: 8, blend_mode: 1,
                first: 0, last: i32::from(last), mode6_progress: None });
        }
    }
    if pain_remaining > 0.0 {
        let pain_age = (0.25 - pain_remaining).max(0.0);
        if let Some((action_index, action)) = [b"pain_chest".as_slice(), b"pain_abdomen", b"pain_head"]
            .into_iter()
            .find_map(|pname| actions.iter().enumerate().find(|(_, a)| a.name.eq_ignore_ascii_case(pname)))
            && let Some(frame_time) = action.frame_time.filter(|v| v.is_finite() && *v > 0.0)
        {
            let last = 5u16;
            let frame = (f64::from(pain_age) / f64::from(frame_time)).min(f64::from(last) - 0.000001);
            let current = frame.floor() as u16;
            slots.push(PoseSlot { action_index, frame: current, next_frame: current + 1,
                fraction: frame.fract() as f32, flags: 8, blend_mode: 1,
                first: 0, last: i32::from(last), mode6_progress: None });
        }
    }
    Some(slots)
}

fn bot_death_slot(actions: &[crate::renderer::formats::sma::Action], age: f32, variant: usize)
    -> Option<crate::renderer::formats::sma::PoseSlot>
{
    use crate::renderer::formats::sma::PoseSlot;
    if !age.is_finite() || age < 0.0 { return None; }
    const DEATH_NAMES: [&[u8]; 5] = [
        b"death_head_hit",
        b"death_chest_hit",
        b"death_abdomen_hit",
        b"death_leg_hit",
        b"death_back_hit",
    ];
    let preferred = DEATH_NAMES[variant % DEATH_NAMES.len()];
    let (action_index, action) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(preferred))
        .or_else(|| actions.iter().enumerate().find(|(_, action)| action.name.eq_ignore_ascii_case(b"death_abdomen_hit")))?;
    let frame_time = action.frame_time.filter(|v| v.is_finite() && *v > 0.0)?;
    let last = 61u16;
    let frame = (f64::from(age) / f64::from(frame_time)).min(f64::from(last));
    let current = frame.floor() as u16;
    Some(PoseSlot { action_index, frame: current, next_frame: (current + 1).min(last),
        fraction: frame.fract() as f32, flags: 8, blend_mode: 0,
        first: 0, last: i32::from(last), mode6_progress: None })
}

/// Approximate native actor; the original instruction graph is not executed.
pub struct BotActor {
    pub roster: crate::engine::bot_logic::BotRosterEntry,
    pub logic: Vec<crate::engine::bot_logic::LogicEntity>,
    pub feet: [f32; 3],
    pub yaw: f32,
    pub health: i32,
    pub armor: i32,
    pub owned_weapons: [bool; 9],
    pub ammo: [i32; 9],
    pub frags: i32,
    pub deaths: u32,
    pub respawn_timer: f32,
    pub velocity: [f32; 3],
    pub on_ground: bool,
    pub fire_cooldown: f32,
    fire_animation_remaining: f32,
    pub active_weapon: usize,
    pub crouching: bool,
    pain_animation_remaining: f32,
    death_variant: usize,
    pending_voice: Option<BotVoice>,
    gibbed_now: bool,
    gibbed: bool,
    drop_weapon_pending: bool,
    water_level: u8,
    air_timer: f32,
    drown_tick_timer: f32,
    underwater_sound_timer: f32,
    step_sound_cooldown: f32,
    bob_cycle: f32,
    pain_voice_cooldown: f32,
    patrol_index: usize,
    stuck_time: f32,
    patrol_target: Option<usize>,
    patrol_previous: Option<usize>,
    patrol_turn: usize,
    strafe_side: bool,
    strafe_timer: f32,
    teleport_cooldown: f32,
    jumppad_cooldown: f32,
    hurt_cooldown: f32,
    respawn_button_state: u8,
    hit_location_damage: [i16; 4],
    hit_location_bleed: [i8; 4],
    bleed_drop_timer: f32,
    bleed_accum: f32,
    pub boomer_timer: f32,
    pub protector_timer: f32,
    pub protector_regen_timer: f32,
    pub fatality_timer: f32,
    pub medipacks: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceMarkKind {
    Bullet,
    Burn,
    Blood,
    Oil,
    HyperBlaster,
}

impl BotActor {
    pub fn is_robotic(&self) -> bool {
        let model = self.roster.option(b"m").unwrap_or(&self.roster.logic);
        is_robotic_player_model(model)
    }
}

pub fn is_robotic_player_model(model: &[u8]) -> bool {
    model.windows(5).any(|w| w.eq_ignore_ascii_case(b"lr300"))
}

#[derive(Default)]
pub struct BotStepResult {
    pub player_damage: Vec<(usize, i32)>,
    pub shots: Vec<([f32; 3], usize)>,
    pub shot_yaws: Vec<f32>,
    pub spawns: Vec<[f32; 3]>,
    pub projectiles: Vec<Projectile>,
    pub surface_sounds: Vec<(&'static str, [f32; 3])>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotVoice { Pain(i32), Death }

impl BotActor {
    /// Whether this bot can perform a rocket jump (`CheckBotCanRocketJump` `0x100e1a30`).
    pub fn can_rocket_jump(&self, skill: u8, rules: &WeaponRulesOverrides) -> bool {
        if rules.tactical_mode || skill < 5 {
            return false;
        }
        if !self.owned_weapons[5] || self.ammo[5] < 1 {
            return false;
        }
        if !self.on_ground || self.crouching || self.health < 40 {
            return false;
        }
        let self_factor = rules.tct_self_radius_damage_factor;
        if self_factor > 0.7 {
            return false;
        }
        let effective_hp = if self.armor > 0 {
            self.health as f32 * 3.333
        } else {
            self.health as f32
        };
        effective_hp - 15.0 >= rules.damages[5] as f32 * self_factor
    }

    fn apply_raw_health_damage(&mut self, take: i32) {
        let previous = self.health;
        let raw_health = self.health - take;
        self.health = raw_health.max(0);
        if previous > 0 && raw_health <= -40 {
            self.gibbed_now = true;
            self.gibbed = true;
        }
        if previous > 0 && self.health == 0 {
            self.death_variant = (raw_health.unsigned_abs() as usize + self.deaths as usize) % 5;
            if self.active_weapon > 0 && self.active_weapon < 9 && self.ammo[self.active_weapon] > 0 {
                self.drop_weapon_pending = true;
            }
        } else if previous > 0 && self.health < previous {
            self.pain_animation_remaining = 0.25;
        }
        self.queue_damage_voice(previous);
    }

    fn apply_combat_damage(&mut self, damage: i32) {
        let absorbed = self.armor.min(damage / 2);
        self.armor -= absorbed;
        self.apply_raw_health_damage(damage - absorbed);
    }

    fn queue_damage_voice(&mut self, previous_health: i32) {
        if previous_health <= 0 || self.health >= previous_health { return; }
        if self.health <= 0 { self.pending_voice = Some(BotVoice::Death); }
        else if self.pain_voice_cooldown <= 0.0 {
            self.pending_voice = Some(BotVoice::Pain(self.health));
            self.pain_voice_cooldown = 0.5;
        } else if matches!(self.pending_voice, Some(BotVoice::Pain(_))) {
            self.pending_voice = Some(BotVoice::Pain(self.health));
        }
    }

    pub fn take_voice(&mut self) -> Option<BotVoice> {
        self.pending_voice.take()
    }

    pub fn take_gibbed(&mut self) -> bool {
        std::mem::take(&mut self.gibbed_now)
    }

    /// Select the highest-scoring owned weapon with ammo for the engagement distance,
    /// mirroring `EvaluateBotFightingWeaponScores` (`0x100b9760`), falling back to Pistol (0).
    pub fn select_combat_weapon(&self, distance: f32) -> usize {
        let mut best_weapon = 0usize;
        let mut best_score = 0.0f32;
        for w in 1..WEAPONS.len() {
            let ammo_slot = if w == 8 { 6 } else { w };
            let ammo_cost = if w == 8 { 100 } else { WEAPONS[w].ammo_per_shot };
            if !self.owned_weapons[w] || self.ammo[ammo_slot] < ammo_cost {
                continue;
            }
            let score = match w {
                // Shotgun: strong close-range
                2 => if distance < 200.0 { 70.0 } else if distance < 512.0 { 45.0 } else { 15.0 },
                // MachineGun: good close-to-mid
                1 => if distance < 256.0 { 40.0 } else if distance < 512.0 { 30.0 } else { 15.0 },
                // Grenade Launcher: mid-range, avoid point-blank self-damage
                3 => if distance < 150.0 { -20.0 } else if distance < 512.0 { 35.0 } else { 10.0 },
                // Rocket Launcher: strong mid-range, avoid point-blank self-damage
                5 => if distance < 150.0 { -25.0 } else if distance < 512.0 { 55.0 } else if distance < 1024.0 { 35.0 } else { 15.0 },
                // HyperBlaster: strong close-to-mid
                6 => if distance < 256.0 { 50.0 } else if distance < 512.0 { 45.0 } else { 25.0 },
                // Elektra: mid-to-long
                7 => 30.0 + (distance.min(2000.0) * 0.025),
                // Sniper Rifle: strong long-range
                4 => if distance > 1024.0 { 75.0 } else if distance > 512.0 { 45.0 } else { 20.0 },
                // Supersonic: very strong long-range
                8 => if distance > 1024.0 { 85.0 } else if distance > 512.0 { 55.0 } else { 10.0 },
                _ => 0.0,
            };
            if score > best_score {
                best_score = score;
                best_weapon = w;
            }
        }
        best_weapon
    }

    fn take_pickup(&mut self, kind: PickupKind) {
        match kind {
            PickupKind::Health { amount, overheal } => {
                self.health = (self.health + amount).min(if overheal { 200 } else { 100 });
                self.hit_location_bleed = [0; 4];
                self.bleed_drop_timer = 0.0;
                self.bleed_accum = 0.0;
            }
            PickupKind::Armor { amount, max_armor } =>
                self.armor = (self.armor + amount).min(max_armor),
            PickupKind::Weapon { weapon_idx, ammo_amount } if weapon_idx < 9 => {
                self.owned_weapons[weapon_idx] = true;
                let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                self.ammo[slot] = self.ammo[slot].saturating_add(ammo_amount);
            }
            PickupKind::Ammo { weapon_idx, amount } if weapon_idx < 9 => {
                let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                self.ammo[slot] = self.ammo[slot].saturating_add(amount);
            }
            PickupKind::Powerup(PowerupKind::Boomer) => self.boomer_timer = 20.0,
            PickupKind::Powerup(PowerupKind::Protector) => {
                self.protector_timer = 20.0;
                self.protector_regen_timer = 0.0;
            }
            PickupKind::Powerup(PowerupKind::Fatality) => self.fatality_timer = 20.0,
            PickupKind::Medipack => self.medipacks += 1,
            _ => {}
        }
    }
}

/// Intersect a normalized ray with a standing player's world-space bounds.
pub fn player_ray_distance(start: [f32; 3], dir: [f32; 3], feet: [f32; 3], max: f32) -> Option<f32> {
    let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
    let max_bounds = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT];
    let (mut near, mut far) = (0.0f32, max);
    for axis in 0..3 {
        if dir[axis].abs() < 1e-6 {
            if start[axis] < min[axis] || start[axis] > max_bounds[axis] { return None; }
        } else {
            let a = (min[axis] - start[axis]) / dir[axis];
            let b = (max_bounds[axis] - start[axis]) / dir[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far { return None; }
        }
    }
    Some(near)
}

struct HeldWeaponModel {
    triangles: Vec<([f32; 3], [f32; 2])>,
    flash_triangles: Vec<([f32; 3], [f32; 2])>,
    flash_texture_id: u32,
    flash_blend: (u32, u32),
    view: Option<ViewWeaponModel>,
    attachment: Option<crate::renderer::formats::smd::SmdModelData>,
    texture_id: u32,
}

struct ViewWeaponModel {
    mesh: crate::renderer::formats::smd::SmdModelData,
    action: Option<crate::renderer::formats::sma::Action>,
    groups: Vec<ViewWeaponGroup>,
}

struct ViewWeaponGroup {
    texture: u32,
    chrome_texture: u32,
    corners: Vec<(u16, u16)>,
}

// Recognize only the shipped chrome pass; unsupported effectors remain
// base-texture-only rather than being treated as arbitrary environment maps.
fn view_weapon_chrome_layer(tokens: &[String]) -> bool {
    let expected = ["layer", "1", "(", "map", "=", "env/chrome", "texgen", "=",
        "spheremapenvironment", "blend", "src_alpha one_minus_src_alpha",
        "alphagen", "fixed", "(", "0.2", ")", ")"];
    tokens.windows(expected.len()).any(|window|
        window.iter().map(String::as_str).eq(expected))
}

#[cfg(test)]
#[test]
fn shipped_weapon_chrome_layers_are_recognized_without_false_base_matches() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
    for name in ["shotgunEnv", "RLauncherEnv", "HyperblasterEnv"] {
        assert!(view_weapon_chrome_layer(scripts.get(name).unwrap()), "{name}");
    }
    for name in ["Hand", "shotgun", "RLauncher"] {
        assert!(!view_weapon_chrome_layer(scripts.get(name).unwrap()), "{name}");
    }
    assert!(!view_weapon_chrome_layer(&[]));
}

// Standing and firing ranges from the selected ShineEng weapon descriptors.
// The native firing clock is approximate; transitions and looping weapons are
// not yet driven by the original action state machine.
const VIEW_WEAPON_FRAMES: [(u16, u16, u16); 9] = [
    (50, 50, 60), (20, 20, 23), (150, 20, 35), (100, 20, 30),
    (60, 20, 25), (75, 20, 75), (20, 34, 46), (101, 30, 50), (101, 20, 60),
];

// ClientQueueFirstPersonWeaponModel adds this to the configured vertical gun
// offset when the (horizontal) v_fov is above 90 degrees. Native's FOV is
// currently vertical, so convert it to the equivalent horizontal angle.
fn view_weapon_fov_drop(vertical_fov: f32, aspect: f32) -> f32 {
    if !vertical_fov.is_finite() || !aspect.is_finite() || aspect <= 0.0 { return 0.0; }
    let vertical = vertical_fov.clamp(50.0, 120.0).to_radians();
    let horizontal = (2.0 * ((vertical * 0.5).tan() * aspect).atan()).to_degrees();
    -(horizontal - 90.0).max(0.0) * 0.2
}

pub(crate) fn shotgun_cycle_times(frame_time: f32) -> (f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let fire_end = 15.0 * frame_time;
    // The timing field is changed after dispatch, so the first already
    // scheduled frame retains its original duration.
    (fire_end, fire_end + frame_time + 44.0 * frame_time * 0.8)
}

pub(crate) fn grenade_cycle_times(frame_time: f32) -> (f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    (10.0 * frame_time, 27.0 * frame_time)
}

pub(crate) fn hyperblaster_startup_duration(frame_time: f32) -> f32 {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    10.0 * frame_time
}

// Approximate the original 59..61 post-fire action: the callback scales the
// frame duration after dispatch, leaving the first scheduled frame unchanged.
pub(crate) fn rifle_cycle_times(frame_time: f32) -> (f32, f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let fire_end = 5.0 * frame_time;
    let slow_frame_start = fire_end + frame_time;
    (fire_end, slow_frame_start, slow_frame_start + frame_time * 30.0 * 2.12)
}

fn view_weapon_frame(weapon: usize, fire_elapsed: Option<f32>, frame_time: f32, shotgun_reload: bool) -> Option<(u16, u16, f32)> {
    let &(idle, first, last) = VIEW_WEAPON_FRAMES.get(weapon)?;
    if let Some(elapsed) = fire_elapsed.filter(|v| v.is_finite() && *v >= 0.0) {
        if frame_time.is_finite() && frame_time > 0.0 && last > first {
            if weapon == 2 {
                let (fire_end, reload_end) = shotgun_cycle_times(frame_time);
                let frame = if elapsed < fire_end {
                    20.0 + elapsed / frame_time
                } else if shotgun_reload && elapsed < reload_end {
                    let reload_elapsed = elapsed - fire_end;
                    if reload_elapsed < frame_time {
                        70.0 + reload_elapsed / frame_time
                    } else {
                        71.0 + (reload_elapsed - frame_time) / (frame_time * 0.8)
                    }
                } else {
                    return Some((idle, idle, 0.0));
                };
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
            if weapon == 3 {
                let (fire_end, reload_end) = grenade_cycle_times(frame_time);
                let frame = if elapsed < fire_end {
                    20.0 + elapsed / frame_time
                } else if elapsed < reload_end {
                    70.0 + (elapsed - fire_end) / frame_time
                } else {
                    return Some((idle, idle, 0.0));
                };
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
            if weapon == 4 {
                let (fire_end, slow_start, cycle_end) = rifle_cycle_times(frame_time);
                let frame = if elapsed < fire_end {
                    20.0 + elapsed / frame_time
                } else if elapsed < slow_start {
                    59.0 + (elapsed - fire_end) / frame_time
                } else if elapsed < cycle_end {
                    60.0 + (elapsed - slow_start) / (cycle_end - slow_start)
                } else {
                    return Some((idle, idle, 0.0));
                };
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
            if weapon == 1 {
                // The startup descriptor dispatches the held loop, whose
                // timing field is multiplied by 1.5 when dispatch succeeds.
                // Scheduling, inclusive wrap and transitions are approximate.
                let startup = 3.0 * frame_time;
                if elapsed < startup {
                    let frame = 20.0 + elapsed / frame_time;
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                let position = ((elapsed - startup) / (frame_time * 1.5)).rem_euclid(15.0);
                let current = 31 + position.floor() as u16;
                let next = if current == 45 { 31 } else { current + 1 };
                return Some((current, next, position.fract()));
            }
            if weapon == 6 {
                // 23..33 startup dispatches the 34..46 held-fire descriptor.
                // Scheduling, inclusive wrap and shot timing remain approximate.
                let startup = hyperblaster_startup_duration(frame_time);
                if elapsed < startup {
                    let frame = 23.0 + elapsed / frame_time;
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                let position = ((elapsed - startup) / frame_time).rem_euclid(13.0);
                let current = 34 + position.floor() as u16;
                let next = if current == 46 { 34 } else { current + 1 };
                return Some((current, next, position.fract()));
            }
            if weapon == 7 {
                // Descriptor 20..30 enters the 30..50 looping descriptor.
                // Wrap interpolation and wall-clock timing are approximations.
                let position = elapsed / frame_time;
                if position < 10.0 {
                    let frame = 20.0 + position;
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                let loop_pos = (position - 10.0).rem_euclid(21.0);
                let current = 30 + loop_pos.floor() as u16;
                let next = if current == 50 { 30 } else { current + 1 };
                return Some((current, next, loop_pos.fract()));
            }
            if weapon == 8 {
                // Sonic doubles `flFrame_time` on dispatch (20..60 at 2 * frame_time).
                let frame = 20.0 + elapsed / (frame_time * 2.0);
                if frame < 60.0 {
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                return Some((idle, idle, 0.0));
            }
            if weapon == 5 {
                // Rocket Launcher plays 20..75 at normal frame_time (ready-again event at frame 40).
                let frame = 20.0 + elapsed / frame_time;
                if frame < 75.0 {
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                return Some((idle, idle, 0.0));
            }
            // Shots restart this clock. Fit tracks that are longer than the
            // native shot interval into that interval so automatic weapons can
            // progress through the whole track instead of freezing near its
            // beginning. This is a cadence approximation, not the original
            // engine's weapon-specific action state machine.
            let duration = (last - first) as f32 * frame_time;
            let cadence = WEAPONS[weapon].fire_interval;
            let effective_duration = if cadence.is_finite() && cadence > 0.0 {
                duration.min(cadence)
            } else {
                duration
            };
            let frame = first as f32 + elapsed * (last - first) as f32 / effective_duration;
            if frame < last as f32 {
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
        }
    }
    Some((idle, idle, 0.0))
}

#[test]
fn machinegun_view_animation_starts_then_loops() {
    let frame_time = 0.1;
    assert_eq!(view_weapon_frame(1, None, frame_time, false), Some((20, 20, 0.0)));
    assert_eq!(view_weapon_frame(1, Some(0.0), frame_time, false), Some((20, 21, 0.0)));
    let (frame, next, _) = view_weapon_frame(1, Some(0.31), frame_time, false).unwrap();
    assert_eq!((frame, next), (31, 32));
    let (frame, next, fraction) = view_weapon_frame(1, Some(2.475), frame_time, false).unwrap();
    assert_eq!((frame, next), (45, 31));
    assert!((fraction - 0.5).abs() < 0.0001);
    let (frame, next, fraction) = view_weapon_frame(1, Some(2.775), frame_time, false).unwrap();
    assert_eq!((frame, next), (32, 33));
    assert!((fraction - 0.5).abs() < 0.0001);
}

#[test]
fn hyperblaster_view_animation_loops_across_shots() {
    let frame_time = 0.05;
    assert_eq!(view_weapon_frame(6, None, frame_time, false), Some((20, 20, 0.0)));
    assert_eq!(view_weapon_frame(6, Some(0.0), frame_time, false), Some((23, 24, 0.0)));
    assert_eq!(view_weapon_frame(6, Some(0.5), frame_time, false), Some((34, 35, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(6, Some(1.125), frame_time, false).unwrap();
    assert_eq!((frame, next), (46, 34));
    assert!((fraction - 0.5).abs() < 0.0001);
    let (frame, next, fraction) = view_weapon_frame(6, Some(1.225), frame_time, false).unwrap();
    assert_eq!((frame, next), (35, 36));
    assert!((fraction - 0.5).abs() < 0.0001);
}

#[cfg(test)]
#[test]
fn elektra_view_animation_starts_then_loops_without_resetting() {
    let frame_time = 0.05;
    assert_eq!(view_weapon_frame(7, None, frame_time, false), Some((101, 101, 0.0)));
    assert_eq!(view_weapon_frame(7, Some(0.0), frame_time, false), Some((20, 21, 0.0)));
    assert_eq!(view_weapon_frame(7, Some(0.5), frame_time, false), Some((30, 31, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(7, Some(1.525), frame_time, false).unwrap();
    assert_eq!((frame, next), (50, 30));
    assert!((fraction - 0.5).abs() < 0.0001);
    let (frame, next, fraction) = view_weapon_frame(7, Some(1.6), frame_time, false).unwrap();
    assert_eq!((frame, next), (31, 32));
    assert!(fraction.abs() < 0.0001);
}

#[cfg(test)]
#[test]
fn rifle_fire_transitions_to_slow_post_fire_frames() {
    let (fire_end, slow_start, cycle_end) = rifle_cycle_times(0.033);
    assert_eq!(view_weapon_frame(4, Some(0.0), 0.033, false), Some((20, 21, 0.0)));
    assert_eq!(view_weapon_frame(4, Some(fire_end), 0.033, false), Some((59, 60, 0.0)));
    assert_eq!(view_weapon_frame(4, Some(slow_start), 0.033, false), Some((60, 61, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(4, Some((slow_start + cycle_end) * 0.5), 0.033, false).unwrap();
    assert_eq!((frame, next), (60, 61));
    assert!((fraction - 0.5).abs() < 0.0001);
    assert_eq!(view_weapon_frame(4, Some(cycle_end + 0.001), 0.033, false), Some((60, 60, 0.0)));
    assert!((cycle_end - WEAPONS[4].fire_interval).abs() < 0.0001);
}

#[cfg(test)]
#[test]
fn grenade_fire_transitions_to_post_fire_even_without_ammo() {
    let (fire_end, reload_end) = grenade_cycle_times(0.05);
    assert_eq!(view_weapon_frame(3, Some(0.25), 0.05, false), Some((25, 26, 0.0)));
    assert_eq!(view_weapon_frame(3, Some(fire_end), 0.05, false), Some((70, 71, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(3, Some(fire_end + 0.125), 0.05, false).unwrap();
    assert_eq!((frame, next), (72, 73));
    assert!((fraction - 0.5).abs() < 0.0001);
    assert_eq!(view_weapon_frame(3, Some(reload_end + 0.001), 0.05, false), Some((100, 100, 0.0)));
}

#[cfg(test)]
#[test]
fn view_weapon_animation_clock_uses_idle_and_bounded_fire_ranges() {
    assert_eq!(view_weapon_frame(2, None, 0.05, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(0.0), 0.05, false), Some((20, 21, 0.0)));
    let (a, b, fraction) = view_weapon_frame(2, Some(0.125), 0.05, false).unwrap();
    assert_eq!((a, b), (22, 23));
    assert!((fraction - 0.5).abs() < 0.001);
    assert_eq!(view_weapon_frame(2, Some(1.0), 0.05, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(f32::NAN), 0.05, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(0.1), 0.0, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(9, None, 0.05, false), None);
}

#[cfg(test)]
#[test]
fn shotgun_fire_track_uses_asset_frame_timing() {
    assert_eq!(view_weapon_frame(2, Some(0.125), 0.05, false), Some((22, 23, 0.5)));
}

#[cfg(test)]
#[test]
fn shotgun_cycle_transitions_to_reload_only_with_ammo() {
    let (fire_end, reload_end) = shotgun_cycle_times(0.033);
    assert_eq!(view_weapon_frame(2, Some(fire_end), 0.033, true), Some((70, 71, 0.0)));
    let (frame, _, _) = view_weapon_frame(2, Some(fire_end + 0.033 + 9.5 * 0.033 * 0.8), 0.033, true).unwrap();
    assert_eq!(frame, 80);
    assert_eq!(view_weapon_frame(2, Some(fire_end), 0.033, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(reload_end + 0.001), 0.033, true), Some((150, 150, 0.0)));
}

#[cfg(test)]
#[test]
fn weapon_cadences_follow_descriptor_event_estimates() {
    let frame = 0.033_f32;
    let expected = [
        10.0 * frame, 3.0 * frame * 1.5, 15.0 * frame,
        (10.0 + 17.0) * frame, (5.0 + 1.0) * frame + frame * 30.0 * 2.12,
        20.0 * frame, 3.0 * frame, frame, 80.0 * frame,
    ];
    for (weapon, expected) in WEAPONS.iter().zip(expected) {
        assert!((weapon.fire_interval - expected).abs() < 0.0001, "{}: {}", weapon.name, weapon.fire_interval);
    }
}

#[cfg(test)]
#[test]
fn weapon_cadence_events_match_selected_engine_when_available() {
    let Ok(dll) = std::fs::read("../Bin/ShineEng.dll") else { return };
    let word = |offset: usize| u32::from_le_bytes(dll[offset..offset + 4].try_into().unwrap());
    // MachineGun and HyperBlaster steady-state shot events.
    for (base, frames, callback) in [
        (0x1908a0, [31, 34, 37, 40, 43], 0x1011ae80),
        (0x190ed8, [34, 37, 40, 43, 46], 0x1011d460),
    ] {
        let stride = if base == 0x1908a0 { 32 } else { 16 };
        for (i, frame) in frames.into_iter().enumerate() {
            assert_eq!(word(base + i * stride), frame);
            assert_eq!(word(base + i * stride + 12), callback);
        }
    }
    assert_eq!((word(0x190a88 + 4), word(0x190a88 + 8)), (70, 87));
    assert_eq!((word(0x190c58 + 4), word(0x190c58 + 8)), (59, 61));
    assert_eq!((word(0x1910f8), word(0x1910fc), word(0x191104)), (30, 50, 0x1011dd10));
}

#[cfg(test)]
#[test]
fn rocket_smd_aligns_along_x_after_rigid_pose() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let bytes = std::fs::read(data.join("models/level/rocket.smd")).unwrap();
    let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&bytes).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    let sx = mesh.bounds_max[0] - mesh.bounds_min[0];
    let sy = mesh.bounds_max[1] - mesh.bounds_min[1];
    let sz = mesh.bounds_max[2] - mesh.bounds_min[2];
    assert!(sx > sy && sx > sz, "expected rocket nose along X, got extents ({sx}, {sy}, {sz})");
}

#[cfg(test)]
#[test]
fn view_weapon_high_fov_adjustment_uses_horizontal_angle() {
    let vertical_4_3 = (2.0 * (0.75f32).atan()).to_degrees();
    assert!(view_weapon_fov_drop(vertical_4_3, 4.0 / 3.0).abs() < 0.001);
    assert!((view_weapon_fov_drop(90.0, 1.0) - 0.0).abs() < 0.001);
    assert!(view_weapon_fov_drop(90.0, 16.0 / 9.0) < -3.0);
    assert_eq!(view_weapon_fov_drop(f32::NAN, 1.0), 0.0);
}

#[cfg(test)]
#[test]
fn view_weapon_ranges_match_selected_engine_descriptors_when_available() {
    let Ok(dll) = std::fs::read("../Bin/ShineEng.dll") else { return };
    // Baseline PE's .data section has matching RVA/file offsets.
    let descriptors = [
        (0x190da0, 0x190de8), (0x190858, 0x190950),
        (0x190b00, 0x190b48), (0x190a18, 0x190a60),
        (0x190be8, 0x190c30), (0x190cd0, 0x190d28),
        (0x190e60, 0x190f38), (0x191080, 0x191118),
        (0x190fb0, 0x191008),
    ];
    let word = |offset: usize| u32::from_le_bytes(dll[offset..offset + 4].try_into().unwrap());
    for (index, (idle, fire)) in descriptors.into_iter().enumerate() {
        let expected = VIEW_WEAPON_FRAMES[index];
        assert_eq!((word(idle + 4), word(fire + 4), word(fire + 8)),
            (expected.0.into(), expected.1.into(), expected.2.into()), "weapon {index}");
    }
}

fn view_weapon_posed_matrices(
    model: &ViewWeaponModel,
    weapon: usize,
    fire_elapsed: Option<f32>,
    release_elapsed: Option<f32>,
    shotgun_reload: bool,
) -> Option<Vec<[f32; 16]>> {
    let action = model.action.as_ref()?;
    let frame_time = action.frame_time?;
    let (frame, next, fraction) = if matches!(weapon, 1 | 6 | 7) {
        release_elapsed
            .and_then(|elapsed| release_weapon_frame(weapon, elapsed, frame_time))
            .or_else(|| view_weapon_frame(weapon, fire_elapsed, frame_time, shotgun_reload))?
    } else {
        view_weapon_frame(weapon, fire_elapsed, frame_time, shotgun_reload)?
    };
    let slot = crate::renderer::formats::sma::PoseSlot {
        action_index: 0,
        frame,
        next_frame: next,
        fraction,
        flags: 8,
        blend_mode: 0,
        first: 0,
        last: 0,
        mode6_progress: None,
    };
    model.mesh.skeleton.as_ref()?.layered_pose_matrices(std::slice::from_ref(action), &[slot], false).ok()
}

fn view_weapon_pose(model: &ViewWeaponModel, weapon: usize, fire_elapsed: Option<f32>, shotgun_reload: bool) -> Option<Vec<[f32; 3]>> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = view_weapon_frame(weapon, fire_elapsed, action.frame_time?, shotgun_reload)?;
    model.mesh.skeleton.as_ref()?.animated_rigid_vertices(
        model.mesh.rigid_source_vertices.as_deref()?, action, frame, next, fraction).ok()
}

fn release_weapon_frame(weapon: usize, elapsed: f32, frame_time: f32) -> Option<(u16, u16, f32)> {
    if !elapsed.is_finite() || elapsed < 0.0 || !frame_time.is_finite() || frame_time <= 0.0 {
        return None;
    }
    let (first, last, idle) = match weapon {
        1 => (24.0, 30.0, 20),
        6 => (170.0, 200.0, 20),
        7 => (50.0, 60.0, 101),
        _ => return None,
    };
    let frame = first + elapsed / frame_time;
    if frame >= last { return Some((idle, idle, 0.0)); }
    let current = frame.floor() as u16;
    Some((current, current + 1, frame - current as f32))
}

/// `(holster_first, holster_last, draw_first, draw_last)` from `ShineEng.dll` descriptors.
pub fn weapon_switch_frames(weapon: usize) -> (u16, u16, u16, u16) {
    match weapon {
        0 => (60, 70, 70, 80),
        1 => (24, 30, 20, 23),
        2 => (120, 130, 140, 150),
        3 => (30, 50, 50, 101),
        4 => (30, 42, 42, 60),
        5 => (75, 100, 100, 126),
        6 => (200, 230, 230, 261),
        7 => (60, 80, 80, 100),
        8 => (60, 80, 80, 101),
        _ => (50, 50, 50, 50),
    }
}

fn switch_weapon_frame(weapon: usize, is_draw: bool, elapsed: f32, frame_time: f32) -> Option<(u16, u16, f32)> {
    if !elapsed.is_finite() || elapsed < 0.0 || !frame_time.is_finite() || frame_time <= 0.0 {
        return None;
    }
    let (hf, hl, df, dl) = weapon_switch_frames(weapon);
    let (first, last) = if is_draw { (df, dl) } else { (hf, hl) };
    if last <= first {
        return Some((first, first, 0.0));
    }
    let frame = first as f32 + elapsed / frame_time;
    if frame >= last as f32 {
        return Some((last, last, 0.0));
    }
    let current = frame.floor() as u16;
    Some((current, current + 1, frame - current as f32))
}

fn switch_weapon_pose(model: &ViewWeaponModel, weapon: usize, is_draw: bool, elapsed: f32) -> Option<Vec<[f32; 3]>> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = switch_weapon_frame(weapon, is_draw, elapsed, action.frame_time?)?;
    model.mesh.skeleton.as_ref()?.animated_rigid_vertices(
        model.mesh.rigid_source_vertices.as_deref()?, action, frame, next, fraction).ok()
}

fn release_weapon_pose(model: &ViewWeaponModel, weapon: usize, elapsed: f32) -> Option<Vec<[f32; 3]>> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = release_weapon_frame(weapon, elapsed, action.frame_time?)?;
    model.mesh.skeleton.as_ref()?.animated_rigid_vertices(
        model.mesh.rigid_source_vertices.as_deref()?, action, frame, next, fraction).ok()
}

#[test]
fn elektra_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(7, 0.0, 0.05), Some((50, 51, 0.0)));
    assert_eq!(release_weapon_frame(7, 0.125, 0.05), Some((52, 53, 0.5)));
    assert_eq!(release_weapon_frame(7, 0.5, 0.05), Some((101, 101, 0.0)));
    assert_eq!(release_weapon_frame(7, f32::NAN, 0.05), None);
}

#[test]
fn machinegun_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(1, 0.0, 0.05), Some((24, 25, 0.0)));
    assert_eq!(release_weapon_frame(1, 0.125, 0.05), Some((26, 27, 0.5)));
    assert_eq!(release_weapon_frame(1, 0.31, 0.05), Some((20, 20, 0.0)));
    assert_eq!(release_weapon_frame(0, 0.0, 0.05), None);
}

#[test]
fn hyperblaster_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(6, 0.0, 0.05), Some((170, 171, 0.0)));
    assert_eq!(release_weapon_frame(6, 0.125, 0.05), Some((172, 173, 0.5)));
    assert_eq!(release_weapon_frame(6, 1.51, 0.05), Some((20, 20, 0.0)));
}

fn viewmodel_bob(time: f32, horizontal_speed: f32, on_ground: bool) -> (f32, f32) {
    if !on_ground || !time.is_finite() || !horizontal_speed.is_finite() || horizontal_speed < 10.0 {
        return (0.0, 0.0);
    }
    let amplitude = (horizontal_speed / 200.0).clamp(0.0, 1.0) * 0.25;
    ((time * 2.2).cos() * amplitude, (time * 4.4).sin() * amplitude)
}

#[cfg(any(target_os = "emscripten", test))]
/// Emscripten `LEGACY_GL_EMULATION` workaround: computes `GL_SPHERE_MAP` texture
/// coordinates on the CPU under the active `-90°` X-axis rotation and `offset` translation.
fn viewmodel_sphere_map_uv(pos: [f32; 3], normal: [f32; 3], offset: [f32; 3]) -> [f32; 2] {
    let p_eye = [pos[0] + offset[0], pos[2] + offset[2], -(pos[1] + offset[1])];
    let n_eye = [normal[0], normal[2], -normal[1]];
    let p_len = (p_eye[0] * p_eye[0] + p_eye[1] * p_eye[1] + p_eye[2] * p_eye[2]).sqrt();
    if p_len <= 1e-8 {
        return [0.5, 0.5];
    }
    let u = [p_eye[0] / p_len, p_eye[1] / p_len, p_eye[2] / p_len];
    let dot = 2.0 * (n_eye[0] * u[0] + n_eye[1] * u[1] + n_eye[2] * u[2]);
    let r = [u[0] - dot * n_eye[0], u[1] - dot * n_eye[1], u[2] - dot * n_eye[2]];
    let m = 2.0 * (r[0] * r[0] + r[1] * r[1] + (r[2] + 1.0) * (r[2] + 1.0)).sqrt();
    if m <= 1e-8 {
        [0.5, 0.5]
    } else {
        [r[0] / m + 0.5, r[1] / m + 0.5]
    }
}

#[cfg(test)]
#[test]
fn viewmodel_sphere_map_uv_centers_camera_facing_normal() {
    let uv = viewmodel_sphere_map_uv([0.0, 10.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 0.0]);
    assert!((uv[0] - 0.5).abs() < 1e-6 && (uv[1] - 0.5).abs() < 1e-6);
}

/// Viewmodel bob angles matching `ClientCalculateViewWeaponTransform` (`0x10014650`).
fn viewmodel_bob_angles(time: f32, horizontal_speed: f32, on_ground: bool, active_weapon: usize) -> [f32; 3] {
    if !time.is_finite() || !horizontal_speed.is_finite() {
        return [0.0; 3];
    }
    let speed = horizontal_speed.min(350.0);
    let sway = time.sin() * (speed + 40.0) * 0.01;
    if !on_ground || speed < 20.0 {
        return [sway, sway, sway];
    }
    let phase = time * 10.0;
    let bob_sin = phase.sin().abs();
    let bob_side = if phase.sin() < 0.0 { -1.0 } else { 1.0 };
    let scale = if active_weapon == 5 { 0.25 } else { 1.0 };
    let fbob = speed * bob_side * scale;
    [
        bob_sin * speed * 0.005 + sway,
        fbob * bob_sin * 0.01 + sway,
        fbob * bob_sin * 0.005 + sway,
    ]
}

#[cfg(test)]
#[test]
fn viewmodel_bob_requires_grounded_horizontal_movement() {
    for time in [0.0, 0.5, 1.0, 12.0] {
        assert_eq!(viewmodel_bob(time, 0.0, true), (0.0, 0.0));
        assert_eq!(viewmodel_bob(time, 200.0, false), (0.0, 0.0));
    }
    assert_ne!(viewmodel_bob(0.5, 200.0, true), (0.0, 0.0));
    assert_eq!(viewmodel_bob(f32::NAN, 200.0, true), (0.0, 0.0));
}

fn held_weapon_triangles(
    mesh: &crate::renderer::formats::smd::SmdModelData,
    name: &str,
) -> Option<(Vec<([f32; 3], [f32; 2])>, Vec<([f32; 3], [f32; 2])>)> {
    let skeleton = mesh.skeleton.as_ref()?;
    let flash = skeleton.shipped_hand_flash_range(name.as_bytes())?;
    // The solid geometry of the shipped hands/ attachments belongs to
    // their first joint. Its local -Y is the barrel axis in parsed SMD space.
    let body = *skeleton.vertex_ranges.first()?;
    let matrix = skeleton.matrices.first()?;
    // Project bind-pose up onto the plane perpendicular to the barrel.
    // Disk Y is up; the parser maps disk XYZ to (-Z, -X, Y).
    let up_x = -matrix[9];
    let up_z = matrix[5];
    let length = up_x.hypot(up_z);
    if length < 1e-5 { return None; }
    let (up_x, up_z) = (up_x / length, up_z / length);
    let mut triangles = Vec::new();
    let mut flash_triangles = Vec::new();
    for &(vertices, uvs) in &mesh.faces {
        use crate::renderer::formats::smd::face_in_vertex_range;
        let target = if face_in_vertex_range(vertices, flash) {
            &mut flash_triangles
        } else if face_in_vertex_range(vertices, body) {
            &mut triangles
        } else {
            return None;
        };
        for (&vertex, &uv) in vertices.iter().zip(&uvs) {
            let &[x, y, z] = mesh.vertices.get(vertex as usize)?;
            // Camera-relative (right, forward, up); right = forward × up.
            let point = [-up_z * x + up_x * z, -y, up_x * x + up_z * z];
            target.push((point, *mesh.texcoords.get(uv as usize)?));
        }
    }
    Some((triangles, flash_triangles))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceMaterial {
    #[default]
    Beton,
    Metal,
    Wood,
    Sand,
    Mud,
}

impl SurfaceMaterial {
    pub fn from_material_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "metal" => Self::Metal,
            "wood" => Self::Wood,
            "sand" => Self::Sand,
            "mud" => Self::Mud,
            _ => Self::Beton,
        }
    }

    pub fn footstep_sounds(self) -> &'static [&'static str; 2] {
        match self {
            Self::Beton => &["player/beton_run_1_l.wav", "player/beton_run_1_r.wav"],
            Self::Metal => &["player/metal_run_1_l.wav", "player/metal_run_1_r.wav"],
            Self::Wood => &["player/wood_run_1_l.wav", "player/wood_run_1_r.wav"],
            Self::Sand => &["player/sand_run_1_l.wav", "player/sand_run_1_r.wav"],
            Self::Mud => &["player/mud_run_1_l.wav", "player/mud_run_1_r.wav"],
        }
    }

    pub fn jump_sound(self) -> &'static str {
        match self {
            Self::Beton => "player/beton_jump.wav",
            Self::Metal => "player/metal_jump.wav",
            Self::Wood => "player/wood_jump.wav",
            Self::Sand => "player/sand_jump.wav",
            Self::Mud => "player/mud_jump.wav",
        }
    }
}

fn effector_surface_material(name: &str, scripts: &EffectorScriptIndex) -> SurfaceMaterial {
    let tokens = scripts
        .get(name)
        .or_else(|| scripts.get(&format!("{name}_bump")));
    let Some(tokens) = tokens else {
        return SurfaceMaterial::Beton;
    };
    crate::renderer::formats::effector::parse_ui_effector_body(tokens)
        .ok()
        .and_then(|eff| eff.material)
        .map(|mat| SurfaceMaterial::from_material_name(&mat))
        .unwrap_or(SurfaceMaterial::Beton)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CtfFlagVisual {
    pub origin: [f32; 3],
    pub yaw: f32,
    pub visible_in_first_person: bool,
    pub dlight: Option<([f32; 3], f32, [f32; 3])>,
}

pub struct LoadedMap {
    pub name: String,
    /// Worldspawn's initial sv_gravity; dynamic cvar changes are not yet modeled.
    pub gravity: f32,
    movement: MovementSettings,
    surfaces: Vec<LoadedSurface>,
    sky: Option<SkyPreview>,
    owned_textures: Vec<u32>,
    purple_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::PurpleFloorFire)>>,
    blue_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::DeskFire, u32)>>,
    red_fire: Option<std::cell::RefCell<(u32, crate::renderer::fire::DeskFire, u32)>>,
    spark_procedures: std::cell::RefCell<Vec<(u32, crate::renderer::fire::GenericSparkFire)>>,
    water_procedures: std::cell::RefCell<Vec<(u32, crate::renderer::water::WaterProcedure)>>,
    lava: Option<std::cell::RefCell<(u32, crate::renderer::lava::LavaPreview)>>,
    collision: CollisionData,
    patch_collision: Vec<crate::renderer::formats::patch_collision::PatchCollision>,
    first_node: i32,
    pub spawn_pos: [f32; 3],
    pub spawn_yaw: f32,
    pub bot_spawns: Vec<([f32; 3], f32)>,
    team_spawns: [Vec<([f32; 3], f32)>; 2],
    spawn_cursors: [std::cell::Cell<usize>; 3],
    pub ctf_bases: Option<[[f32; 3]; 2]>,
    pub dom_points: Vec<DominationPoint>,
    pub dom_scores: [i32; 2],
    bot_patrol_graph: Vec<crate::engine::bot_logic::PatrolPoint>,
    pub surface_count: usize,
    pub triangle_count: usize,
    pub jumppads: Vec<JumpPadTrigger>,
    pub teleports: Vec<TeleportTrigger>,
    teleporter_sprays: std::cell::RefCell<Vec<TeleporterSpray>>,
    teleporter_effect_texture: u32,
    particle_sprays: std::cell::RefCell<Vec<ParticleSprayInstance>>,
    poly_blends: Vec<PolyBlendInstance>,
    sky_planets: Vec<PolyBlendInstance>,
    sun_dir: [f32; 3],
    sun_flare: Vec<SunFlareRenderEntry>,
    sky_texture_infos: Vec<bool>,
    world_detail: u8,
    impact_anims: ImpactAnimSet,
    map_effect_flares: Vec<SurfaceFlare>,
    break_spray: Option<(ParticleSprayConfig, u32)>,
    break_flashes: std::cell::RefCell<Vec<BreakFlash>>,
    break_seed: std::cell::Cell<u32>,
    pub hurts: Vec<HurtTrigger>,
    gravity_triggers: Vec<GravityTrigger>,
    gravity_controls: Vec<RotatorTrigger>,
    lifts: Vec<Lift>,
    rotators: Vec<RotatingBrush>,
    rotator_time: f32,
    rotator_triggers: Vec<RotatorTrigger>,
    effect_triggers: Vec<EffectTrigger>,
    trigger_relays: Vec<TriggerRelay>,
    pending_triggers: Vec<PendingTrigger>,
    rotator_damage_cooldown: f32,
    rotator_one_shots: Vec<(String, [f32; 3])>,
    area_portals: AreaPortalGraph,
    locked_pvs_pos: std::cell::Cell<Option<[f32; 3]>>,
    sonic_preshot_start: std::cell::Cell<Option<f32>>,
    light_styles: Vec<LightStyleState>,
    base_lightmaps: Vec<Vec<u8>>,
    lightmap_ids: Vec<u32>,
    no_mipmaps_textures: Vec<u32>,
    style_atlases: Option<lightmap::StyleAtlases>,
    lightmap_style_refs: Vec<Vec<usize>>,
    lightmaps_dirty: std::cell::Cell<bool>,
    last_light_styles_opt: std::cell::Cell<bool>,
    breakables: Vec<BreakableBrush>,
    target_speakers: Vec<TargetSpeaker>,
    surface_materials: Vec<Option<SurfaceMaterial>>,
    last_break_sound: Option<String>,
    powerup_respawned: bool,
    debris_model: Option<LoadedPickupModel>,
    gib_models: Vec<LoadedPickupModel>,
    cartridge_model: Option<LoadedPickupModel>,
    grenade_model: Option<LoadedPickupModel>,
    rocket_model: Option<LoadedPickupModel>,
    debris_fragments: std::cell::RefCell<Vec<DebrisFragment>>,
    pending_brass_sounds: std::cell::RefCell<Vec<[f32; 3]>>,
    world_effects: std::cell::RefCell<Vec<MovingWorldEffect>>,
    curved_effects: std::cell::RefCell<Vec<CurvedSpriteEffect>>,
    screen_blood_until: std::cell::Cell<f32>,
    smoke_trail_texture: u32,
    dlight_spot_texture: u32,
    smoke_puffs: std::cell::RefCell<Vec<SmokeTrailPuff>>,
    last_flare_time: std::cell::Cell<f32>,
    pickup_models: Vec<LoadedPickupModel>,
    pub pickups: Vec<PickupItem>,
    torch_model: Option<LoadedPickupModel>,
    torches: Vec<([f32; 3], f32, f32)>,
    trees: Vec<TreeMesh>,
    ctf_flag_models: [Option<LoadedFlagModel>; 2],
    dom_mark_models: [Option<LoadedFlagModel>; 3],
    hand_models: [Option<HeldWeaponModel>; 9],
    local_player_model: Option<LoadedBotModel>,
    bot_models: Vec<Option<LoadedBotModel>>,
    pub bots: Vec<BotActor>,
    visibility: Option<crate::renderer::formats::slv::BspVisibility>,
    light_grid: Option<crate::renderer::formats::slv::BspLightGrid>,
    surface_marks: std::cell::RefCell<Vec<SurfaceMark>>,
    last_time: std::cell::Cell<f32>,
}

// Approximate the original leaf-linked curve objects for static world geometry.
// Movers and special material elements are excluded pending their own semantics.
fn world_patch_collision(geometry: &crate::renderer::formats::slv_geometry::Geometry,
    collision: &CollisionData, first_node: i32, submodels: &[crate::renderer::formats::slv::Submodel])
    -> Vec<crate::renderer::formats::patch_collision::PatchCollision>
{
    use crate::renderer::formats::patch_collision::{prepare_grid, PatchCollision};
    let mut surface_indices = std::collections::BTreeSet::new();
    let mut visited = vec![false; collision.nodes.len()];
    let mut pending = vec![first_node];
    while let Some(node) = pending.pop() {
        if node >= 0 {
            let Some(seen) = visited.get_mut(node as usize) else { continue };
            if *seen { continue; }
            *seen = true;
            pending.extend(collision.nodes[node as usize].children);
        } else if let Some(leaf) = collision.leaves.get((!node) as usize) {
            let (Ok(first), Ok(count)) = (usize::try_from(leaf.first_leaf_face), usize::try_from(leaf.leaf_face_count)) else { continue };
            if let Some(end) = first.checked_add(count) {
                if let Some(faces) = geometry.leaf_faces.get(first..end) { surface_indices.extend(faces.iter().copied()); }
            }
        }
    }
    surface_indices.into_iter().filter_map(|index| {
        let surface = geometry.surfaces.get(index)?;
        if surface.kind != 2 || submodels.iter().skip(1).any(|model| {
            let [_, start, count] = model.source_words;
            start >= 0 && count > 0 && (index as i64) >= i64::from(start) && (index as i64) < i64::from(start) + i64::from(count)
        }) { return None; }
        let info = geometry.texture_info.get(usize::try_from(surface.texture_info).ok()?)?;
        if info.flags & 4 != 0 { return None; }
        let width = u32::from_le_bytes(surface.disk_record[128..132].try_into().ok()?) as usize;
        let height = u32::from_le_bytes(surface.disk_record[132..136].try_into().ok()?) as usize;
        let points: Vec<_> = geometry.vertices.get(surface.vertex_range.clone())?.iter().map(|v| v.position).collect();
        PatchCollision::from_grid(&prepare_grid(width, height, &points).ok()?)
    }).collect()
}

impl Drop for LoadedMap {
    fn drop(&mut self) {
        if !self.owned_textures.is_empty() {
            unsafe {
                glDeleteTextures(self.owned_textures.len() as c_int, self.owned_textures.as_ptr());
            }
            self.owned_textures.clear();
        }
    }
}

/// Find `<map_name>.slv` case-insensitively inside `maps_dir`.
pub fn find_map_file_ci(maps_dir: &Path, map_name: &str) -> Option<PathBuf> {
    let trimmed = map_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stem = trimmed
        .strip_suffix(".slv")
        .or_else(|| trimmed.strip_suffix(".SLV"))
        .unwrap_or(trimmed);
    let wanted = format!("{stem}.slv");
    let direct = maps_dir.join(&wanted);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(maps_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case(&wanted) && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

/// Parse `SObjects` Quake-style entity text to locate a player spawn (`origin` + `angle`).
pub fn parse_spawn_point(objects: &[u8]) -> Option<([f32; 3], f32)> {
    let text = String::from_utf8_lossy(objects);
    let mut best_fallback: Option<([f32; 3], f32)> = None;

    for block in text.split('{').skip(1) {
        let body = block.split('}').next().unwrap_or("");
        let mut tokens = Vec::new();
        let mut rest = body;
        while let Some(start) = rest.find('"') {
            let after_start = &rest[start + 1..];
            let Some(end) = after_start.find('"') else { break };
            tokens.push(&after_start[..end]);
            rest = &after_start[end + 1..];
        }

        let mut classname = "";
        let mut origin: Option<[f32; 3]> = None;
        let mut angle = 0.0f32;
        for pair in tokens.chunks_exact(2) {
            let key = pair[0];
            let val = pair[1];
            if key.eq_ignore_ascii_case("classname") {
                classname = val;
            } else if key.eq_ignore_ascii_case("origin") {
                let nums: Vec<f32> = val
                    .split_whitespace()
                    .filter_map(|s| s.parse::<f32>().ok())
                    .collect();
                if nums.len() >= 3 && nums[..3].iter().all(|v| v.is_finite()) {
                    origin = Some([nums[0], nums[1], nums[2]]);
                }
            } else if key.eq_ignore_ascii_case("angle") {
                if let Ok(a) = val.trim().parse::<f32>() {
                    if a.is_finite() {
                        angle = a;
                    }
                }
            }
        }

        if let Some(pos) = origin {
            if classname.eq_ignore_ascii_case("info_player_start") {
                return Some((pos, angle));
            }
            if best_fallback.is_none()
                && (classname.eq_ignore_ascii_case("info_player_deathmatch")
                    || classname.to_ascii_lowercase().starts_with("info_player_"))
            {
                best_fallback = Some((pos, angle));
            }
        }
    }

    best_fallback
}

struct ParsedEntity<'a> {
    pairs: Vec<(&'a str, &'a str)>,
}

impl<'a> ParsedEntity<'a> {
    fn get(&self, key: &str) -> Option<&'a str> {
        self.pairs
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| *v)
    }
}

fn parse_vec3(val: &str) -> Option<[f32; 3]> {
    let mut nums = val.split_whitespace().filter_map(|s| s.parse::<f32>().ok());
    let x = nums.next()?;
    let y = nums.next()?;
    let z = nums.next()?;
    if x.is_finite() && y.is_finite() && z.is_finite() {
        Some([x, y, z])
    } else {
        None
    }
}

fn parse_entities(text: &str) -> Vec<ParsedEntity<'_>> {
    let mut out = Vec::new();
    for block in text.split('{').skip(1) {
        let body = block.split('}').next().unwrap_or("");
        let mut tokens = Vec::new();
        let mut rest = body;
        while let Some(start) = rest.find('"') {
            let after_start = &rest[start + 1..];
            let Some(end) = after_start.find('"') else { break };
            tokens.push(&after_start[..end]);
            rest = &after_start[end + 1..];
        }
        let mut pairs = Vec::with_capacity(tokens.len() / 2);
        for pair in tokens.chunks_exact(2) {
            pairs.push((pair[0], pair[1]));
        }
        if !pairs.is_empty() {
            out.push(ParsedEntity { pairs });
        }
    }
    out
}

fn worldspawn_gravity(entities: &[ParsedEntity<'_>]) -> f32 {
    entities.iter()
        .find(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("worldspawn")))
        .and_then(|e| e.get("sv_gravity"))
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .unwrap_or(800.0)
}

#[derive(Clone, Copy, Debug)]
struct MovementSettings {
    player_speed: f32,
    max_speed: f32,
    max_air_speed: f32,
    acceleration: f32,
    air_acceleration: f32,
    friction: f32,
    stop_speed: f32,
    jump_speed: f32,
}

impl MovementSettings {
    fn from_worldspawn(entities: &[ParsedEntity<'_>]) -> Self {
        let world = entities.iter().find(|e|
            e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("worldspawn")));
        let value = |key: &str, default| world.and_then(|e| e.get(key))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default);
        Self {
            player_speed: value("sv_speed", 320.0),
            max_speed: value("pl_maxspeed", 320.0),
            max_air_speed: value("pl_maxairspeed", 320.0),
            acceleration: value("pl_accelerate", 10.0),
            air_acceleration: value("pl_airaccelerate", 2.0),
            friction: value("pl_friction", 6.0),
            stop_speed: value("pl_stopspeed", 100.0),
            jump_speed: value("pl_jump_speed", 300.0),
        }
    }
}

// Dry, ordinary-ground subset of PlayerApplyMovementFriction (0x1011f9f0).
fn apply_ground_friction(velocity: &mut [f32; 3], normal: [f32; 3], settings: MovementSettings, dt: f32) {
    let normal_speed = (0..3).map(|i| velocity[i] * normal[i]).sum::<f32>();
    let normal_velocity = normal.map(|v| v * normal_speed);
    let tangent: [f32; 3] = std::array::from_fn(|i| velocity[i] - normal_velocity[i]);
    let speed = tangent.iter().map(|v| v * v).sum::<f32>().sqrt();
    if speed < 1.0 {
        *velocity = normal_velocity;
        return;
    }
    let total_speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    let control = if speed < settings.stop_speed { settings.stop_speed } else { total_speed };
    let scale = (speed - control * dt * settings.friction).max(0.0) / speed;
    *velocity = std::array::from_fn(|i| normal_velocity[i] + tangent[i] * scale);
}

// The original caps the component along the wish direction, not total speed.
fn accelerate_horizontal(velocity: &mut [f32; 3], wish: [f32; 2], speed: f32, acceleration: f32, dt: f32) {
    let remaining = speed - (velocity[0] * wish[0] + velocity[1] * wish[1]);
    if remaining > 0.0 {
        let amount = (speed * dt * acceleration).min(remaining);
        velocity[0] += amount * wish[0];
        velocity[1] += amount * wish[1];
    }
}

// Ground-move velocity projection in FUN_10121200; preserve the pre-clip speed.
fn project_ground_velocity(velocity: &mut [f32; 3], normal: [f32; 3]) {
    let speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    let dot = (0..3).map(|i| velocity[i] * normal[i]).sum::<f32>();
    if dot < 0.0 {
        for i in 0..3 { velocity[i] -= dot * normal[i]; }
    }
    let clipped_speed = velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    if clipped_speed > 1e-4 {
        for v in velocity { *v *= speed / clipped_speed; }
    } else {
        *velocity = [0.0; 3];
    }
}

// Candidate for PlayerSlideMoveWithGravity (1011eb00). Live movement uses
// approximate traces; the original collision rules are not complete yet.
fn slide_move_candidate(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>,
    mut trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) -> bool {
    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| a[i] * b[i]).sum()
    }
    fn clip(v: [f32; 3], n: [f32; 3]) -> [f32; 3] {
        let d = dot(v, n);
        if d < 0.0 { std::array::from_fn(|i| v[i] - d * 1.001 * n[i]) } else { v }
    }
    let mut end_velocity = *velocity;
    end_velocity[2] -= gravity * dt;
    velocity[2] = (velocity[2] + end_velocity[2]) * 0.5;
    if let Some(n) = ground_plane { *velocity = clip(*velocity, n); }
    let length = dot(*velocity, *velocity).sqrt();
    let mut planes = Vec::with_capacity(5);
    if let Some(n) = ground_plane { planes.push(n); }
    planes.push(if length > 0.0 { velocity.map(|v| v / length) } else { [0.0; 3] });
    let mut remaining = dt;
    let mut blocked = false;
    for _ in 0..6 {
        let end = std::array::from_fn(|i| position[i] + remaining * velocity[i]);
        let hit = trace(*position, end);
        if hit.all_solid && (hit.normal == [0.0; 3] || trace(*position, *position).all_solid) {
            velocity[2] = 0.0;
            return true;
        }
        if !hit.start_solid && hit.fraction > 0.001024 {
            *position = std::array::from_fn(|i| position[i] + hit.fraction * (end[i] - position[i]));
            planes.clear();
        }
        if hit.fraction >= 1.0 { break; }
        blocked = true;
        remaining *= 1.0 - hit.fraction;
        if planes.len() >= 5 {
            *velocity = [0.0; 3];
            return true;
        }
        if planes.iter().any(|&p| dot(p, hit.normal) > 0.99) {
            for i in 0..3 { velocity[i] += hit.normal[i]; }
            continue;
        }
        planes.push(hit.normal);
        for i in 0..planes.len() {
            if dot(*velocity, planes[i]) >= 0.1 { continue; }
            let mut next = clip(*velocity, planes[i]);
            let mut end_next = clip(end_velocity, planes[i]);
            for j in 0..planes.len() {
                if i == j || dot(next, planes[j]) >= 0.1 { continue; }
                next = clip(next, planes[j]);
                end_next = clip(end_next, planes[j]);
                if dot(next, planes[i]) < 0.0 {
                    let a = planes[i];
                    let b = planes[j];
                    let mut crease = [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
                    let len = dot(crease, crease).sqrt();
                    if len != 0.0 { crease = crease.map(|v| v / len); }
                    let d = dot(*velocity, crease);
                    let e = dot(end_velocity, crease);
                    next = crease.map(|v| v * d);
                    end_next = crease.map(|v| v * e);
                    if (0..planes.len()).any(|k| k != i && k != j && dot(next, planes[k]) < 0.01) {
                        *velocity = [0.0; 3];
                        return true;
                    }
                }
            }
            *velocity = next;
            end_velocity = end_next;
            break;
        }
    }
    *velocity = end_velocity;
    blocked
}

// Candidate transcription of PlayerStepSlideMove (1011f300), including its
// point-at-raised-position test and all-solid fallback. Trace validity and
// collision callbacks remain the caller's responsibility.
fn step_slide_candidate(
    position: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32, gravity: f32,
    ground_plane: Option<[f32; 3]>,
    mut trace: impl FnMut([f32; 3], [f32; 3]) -> crate::renderer::formats::slv::BrushTrace,
) {
    let start = *position;
    let original_velocity = *velocity;
    if !slide_move_candidate(position, velocity, dt, gravity, ground_plane, &mut trace) {
        return;
    }
    let down = [start[0], start[1], start[2] - 18.0];
    let ground = trace(start, down);
    if velocity[2] > 0.0 && (ground.fraction == 1.0 || ground.normal[2] < 0.7) {
        return;
    }
    let raised = [start[0], start[1], start[2] + 18.0];
    if trace(raised, raised).all_solid { return; }
    let unstepped = *position;
    *position = raised;
    *velocity = original_velocity;
    slide_move_candidate(position, velocity, dt, gravity, ground_plane, &mut trace);
    let down = [position[0], position[1], position[2] - 18.0];
    let mut hit = trace(*position, down);
    if hit.all_solid {
        let distance = (0..3).map(|i| (position[i] - raised[i]).powi(2)).sum::<f32>().sqrt();
        if distance < 1.0 {
            *position = unstepped;
        } else {
            *position = std::array::from_fn(|i| (raised[i] + position[i]) * 0.5);
            let down = [position[0], position[1], position[2] - 18.0];
            hit = trace(*position, down);
            if hit.all_solid {
                *position = unstepped;
            } else {
                *position = std::array::from_fn(|i| position[i] + hit.fraction * (down[i] - position[i]));
            }
        }
    } else {
        *position = std::array::from_fn(|i| position[i] + hit.fraction * (down[i] - position[i]));
    }
    if hit.fraction < 1.0 {
        let dot = (0..3).map(|i| velocity[i] * hit.normal[i]).sum::<f32>();
        if dot < 0.0 {
            for i in 0..3 { velocity[i] -= dot * 1.001 * hit.normal[i]; }
        }
    }
}

// Sample the entire up/across/down path rather than teleporting upward.
// This remains an approximation until swept traces are complete.
fn try_sampled_step(
    start: [f32; 3], axis: usize, delta: f32, height: f32,
    mut solid: impl FnMut([f32; 3]) -> bool,
) -> Option<[f32; 3]> {
    let steps = (height / 2.0).ceil().max(1.0) as usize;
    let mut raised = start;
    for i in 1..=steps {
        raised[2] = start[2] + height * i as f32 / steps as f32;
        if solid(raised) { return None; }
    }
    raised[axis] += delta;
    if solid(raised) { return None; }
    for i in (0..steps).rev() {
        let mut probe = raised;
        probe[2] = start[2] + height * i as f32 / steps as f32;
        if solid(probe) { break; }
        raised = probe;
    }
    Some(raised)
}

fn resolve_entity_bounds(
    ent: &ParsedEntity<'_>,
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> Option<([f32; 3], [f32; 3])> {
    if let Some(model) = ent.get("model") {
        if let Some(idx_str) = model.trim().strip_prefix('*') {
            if let Ok(idx) = idx_str.parse::<usize>() {
                if let Some(sub) = submodels.get(idx) {
                    return Some((sub.bounds_min, sub.bounds_max));
                }
            }
        }
    }
    if let Some(origin) = ent.get("origin").and_then(parse_vec3) {
        return Some((
            [origin[0] - 24.0, origin[1] - 24.0, origin[2] - 24.0],
            [origin[0] + 24.0, origin[1] + 24.0, origin[2] + 48.0],
        ));
    }
    None
}

fn parse_lifts(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel])
    -> Vec<(usize, Lift)>
{
    let text = String::from_utf8_lossy(objects);
    let entities = parse_entities(&text);
    let path_corners: std::collections::HashMap<String, ([f32; 3], Option<String>, f32, bool)> = entities
        .iter()
        .filter(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("path_corner")))
        .filter_map(|e| {
            let name = e.get("targetname")?.trim().to_ascii_lowercase();
            let origin = e.get("origin").and_then(parse_vec3)?;
            let next = e.get("target").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
            let wait = e.get("wait").and_then(|s| s.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
            let teleport = e.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).is_some_and(|f| f & 1 != 0);
            Some((name, (origin, next, wait, teleport)))
        })
        .collect();
    let mut lifts = Vec::new();
    for door in &entities {
        let Some(classname) = door.get("classname") else {
            continue;
        };
        let is_door = classname.eq_ignore_ascii_case("func_door");
        let is_plat = classname.eq_ignore_ascii_case("func_plat");
        let is_train = classname.eq_ignore_ascii_case("func_train");
        if !is_door && !is_plat && !is_train {
            continue;
        }
        let Some(model) = door.get("model").and_then(|s| s.strip_prefix('*'))
            .and_then(|s| s.parse::<usize>().ok()).filter(|&i| i > 0) else { continue };
        let Some(sub) = submodels.get(model) else { continue };
        if is_train {
            let mut waypoints = Vec::new();
            let mut cur = door.get("target").map(|s| s.trim().to_ascii_lowercase());
            let mut visited = std::collections::HashSet::new();
            while let Some(name) = cur {
                if !visited.insert(name.clone()) {
                    break;
                }
                if let Some((origin, next, wait, teleport)) = path_corners.get(&name) {
                    waypoints.push(TrainWaypoint {
                        pos: [
                            origin[0] - sub.bounds_min[0],
                            origin[1] - sub.bounds_min[1],
                            origin[2] - sub.bounds_min[2],
                        ],
                        wait: *wait,
                        teleport: *teleport,
                    });
                    cur = next.clone();
                } else {
                    break;
                }
            }
            if waypoints.len() < 2 {
                continue;
            }
            let start_pos = waypoints[0].pos;
            let bounds_min = std::array::from_fn(|i| sub.bounds_min[i] + start_pos[i]);
            let bounds_max = std::array::from_fn(|i| sub.bounds_max[i] + start_pos[i]);
            let delta = [
                waypoints[1].pos[0] - waypoints[0].pos[0],
                waypoints[1].pos[1] - waypoints[0].pos[1],
                waypoints[1].pos[2] - waypoints[0].pos[2],
            ];
            let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt().max(1.0);
            let direction = [delta[0] / distance, delta[1] / distance, delta[2] / distance];
            let speed = door.get("speed").and_then(|s| s.parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(100.0);
            let spawnflags = door.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
            lifts.push((model, Lift {
                targetname: door.get("targetname").map(|s| s.to_ascii_lowercase()),
                target: door.get("target").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()),
                spawnflags,
                first_node: sub.source_words[0],
                initial_bounds_min: sub.bounds_min,
                bounds_min,
                bounds_max,
                trigger_min: bounds_min,
                trigger_max: bounds_max,
                distance,
                direction,
                automatic: true,
                speed,
                offset: 0.0,
                phase: LiftPhase::Up,
                sounds: parse_mover_sounds(door, true),
                waypoints,
                waypoint_idx: 0,
                waypoint_wait: 0.0,
                portal_areas: None,
                portal_open: false,
            }));
            continue;
        }
        let direction = if is_plat {
            [0.0, 0.0, 1.0]
        } else {
            let angle = door.get("angle").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            if !angle.is_finite() { continue; }
            if angle == -1.0 { [0.0, 0.0, 1.0] } else if angle == -2.0 {
                [0.0, 0.0, -1.0]
            } else {
                let radians = angle.to_radians();
                [radians.cos(), radians.sin(), 0.0]
            }
        };
        let automatic = door.get("targetname").is_none();
        let (trigger_min, trigger_max) = if automatic {
            (std::array::from_fn(|i| sub.bounds_min[i] - if i < 2 { 60.0 } else { 0.0 }),
             std::array::from_fn(|i| sub.bounds_max[i] + if i < 2 { 60.0 } else { 0.0 }))
        } else {
            let name = door.get("targetname").unwrap();
            let Some(trigger) = entities.iter().find(|e|
                e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("trigger_multiple"))
                && e.get("target").is_some_and(|s| s.eq_ignore_ascii_case(name)))
                else { continue };
            let Some(bounds) = resolve_entity_bounds(trigger, submodels) else { continue };
            bounds
        };
        let lip = door.get("lip").and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite()).unwrap_or(8.0);
        let speed = door.get("speed").and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(if is_plat { 200.0 } else { 100.0 });
        let height_override = is_plat.then(|| {
            door.get("height").and_then(|s| s.trim().parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0)
        }).flatten();
        // SLV bounds were inflated by one unit on each side during parsing.
        let distance = height_override.unwrap_or_else(|| {
            (0..3).map(|i|
                direction[i].abs() * (sub.bounds_max[i] - sub.bounds_min[i] - 2.0)
            ).sum::<f32>() - lip
        });
        if !distance.is_finite() || distance <= 0.0 { continue; }
        let spawnflags = door.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
        lifts.push((model, Lift {
            targetname: door.get("targetname").map(|s| s.to_ascii_lowercase()),
            target: door.get("target").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()),
            spawnflags,
            first_node: sub.source_words[0], initial_bounds_min: sub.bounds_min, bounds_min: sub.bounds_min,
            bounds_max: sub.bounds_max, trigger_min, trigger_max,
            distance, direction, automatic, speed, offset: 0.0, phase: LiftPhase::Bottom,
            sounds: parse_mover_sounds(door, true),
            waypoints: Vec::new(),
            waypoint_idx: 0,
            waypoint_wait: 0.0,
            portal_areas: None,
            portal_open: is_door && (spawnflags & 1 != 0),
        }));
    }
    lifts
}

fn parse_rotating_brushes(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel])
    -> Vec<(usize, RotatingBrush)>
{
    let text = String::from_utf8_lossy(objects);
    parse_entities(&text).into_iter().filter_map(|ent| {
        let classname = ent.get("classname")?;
        let is_rot = classname.eq_ignore_ascii_case("func_rotating");
        let is_rot_door = classname.eq_ignore_ascii_case("func_door_rotating");
        if !is_rot && !is_rot_door { return None; }
        let model = ent.get("model")?.trim().strip_prefix('*')?.parse::<usize>().ok()?;
        if model == 0 || model >= submodels.len() { return None; }
        let origin = ent.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
        let flags = ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
        let direction = if flags & 2 != 0 { -1.0 } else { 1.0 };
        let axis = if is_rot_door {
            // InitializeRotDoorEntityOnSpawn (0x10071df0): 0x40 = X-axis, 0x80 = Y-axis, default Z-axis.
            if flags & 0x40 != 0 { [direction, 0.0, 0.0] }
            else if flags & 0x80 != 0 { [0.0, direction, 0.0] }
            else { [0.0, 0.0, direction] }
        } else {
            // 0x10071620 selects roll (4 -> +X), pitch (8 -> +Y, per 0x10148e70), otherwise yaw (+Z); 2 reverses.
            if flags & 4 != 0 { [direction, 0.0, 0.0] }
            else if flags & 8 != 0 { [0.0, direction, 0.0] }
            else { [0.0, 0.0, direction] }
        };
        let speed = ent.get("speed").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s != 0.0).unwrap_or(100.0);
        let damage = ent.get("dmg").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite()).map(|v| if v == 0.0 { if is_rot_door { 3 } else { 2 } } else { v.max(0.0).min(10000.0) as i32 })
            .unwrap_or(if is_rot_door { 3 } else { 2 });
        let sub = &submodels[model];
        if is_rot_door {
            let distance = ent.get("distance").and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v != 0.0).unwrap_or(90.0);
            let wait = ent.get("wait").and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(2.0);
            let start_open = flags & 1 != 0;
            let trigger_min = std::array::from_fn(|i| sub.bounds_min[i] - if i < 2 { 60.0 } else { 0.0 });
            let trigger_max = std::array::from_fn(|i| sub.bounds_max[i] + if i < 2 { 60.0 } else { 0.0 });
            return Some((model, RotatingBrush {
                targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
                origin,
                axis,
                speed,
                starts_on: start_open,
                active: start_open,
                base_angle: 0.0,
                changed_at: 0.0,
                damage,
                first_node: sub.source_words[0],
                bounds_min: sub.bounds_min,
                bounds_max: sub.bounds_max,
                sounds: parse_mover_sounds(&ent, true),
                door_target_angle: Some(distance),
                door_wait: wait,
                door_phase: if start_open { LiftPhase::Waiting(wait) } else { LiftPhase::Bottom },
                door_angle: if start_open { distance } else { 0.0 },
                door_automatic: ent.get("targetname").is_none(),
                trigger_min,
                trigger_max,
                portal_areas: None,
                portal_open: start_open,
            }));
        }
        let starts_on = flags & 1 != 0;
        Some((model, RotatingBrush {
            targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
            origin, axis, speed, starts_on, active: starts_on,
            base_angle: 0.0, changed_at: 0.0, damage,
            first_node: sub.source_words[0], bounds_min: sub.bounds_min, bounds_max: sub.bounds_max,
            sounds: parse_mover_sounds(&ent, false),
            door_target_angle: None,
            door_wait: 0.0,
            door_phase: LiftPhase::Bottom,
            door_angle: 0.0,
            door_automatic: false,
            trigger_min: [0.0; 3],
            trigger_max: [0.0; 3],
            portal_areas: None,
            portal_open: false,
        }))
    }).collect()
}

#[derive(Clone, Debug)]
struct EffectTrigger {
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    target: String,
    once: bool,
    fired: bool,
    inside: bool,
    delay: f32,
    wait: f32,
    next_fire_time: f32,
    is_button: bool,
    health: f32,
    max_health: f32,
}

#[derive(Clone, Debug)]
struct TriggerRelay {
    targetname: String,
    target: String,
    delay: f32,
}

#[derive(Clone, Debug)]
struct PendingTrigger {
    target: String,
    fire_time: f32,
}

fn parse_effect_triggers(
    entities: &[ParsedEntity<'_>],
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> Vec<EffectTrigger> {
    entities
        .iter()
        .filter_map(|ent| {
            let class = ent.get("classname")?;
            let is_once = class.eq_ignore_ascii_case("trigger_once");
            let is_button = class.eq_ignore_ascii_case("func_button");
            let is_trigger = is_once
                || class.eq_ignore_ascii_case("trigger_multiple")
                || is_button;
            if !is_trigger {
                return None;
            }
            let target = ent.get("target")?.trim();
            if target.is_empty() {
                return None;
            }
            let (bounds_min, bounds_max) = resolve_entity_bounds(ent, submodels)?;
            let delay = ent
                .get("delay")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(0.0);
            let wait = ent
                .get("wait")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(if is_once { 0.0 } else { 0.2 });
            let max_health = if is_button {
                ent.get("health")
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            Some(EffectTrigger {
                bounds_min,
                bounds_max,
                target: target.to_ascii_lowercase(),
                once: is_once,
                fired: false,
                inside: false,
                delay,
                wait,
                next_fire_time: 0.0,
                is_button,
                health: max_health,
                max_health,
            })
        })
        .collect()
}

fn parse_trigger_relays(entities: &[ParsedEntity<'_>]) -> Vec<TriggerRelay> {
    entities
        .iter()
        .filter_map(|ent| {
            if !ent
                .get("classname")
                .is_some_and(|s| s.eq_ignore_ascii_case("trigger_relay"))
            {
                return None;
            }
            let targetname = ent.get("targetname")?.trim();
            let target = ent.get("target")?.trim();
            if targetname.is_empty() || target.is_empty() {
                return None;
            }
            let delay = ent
                .get("delay")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(0.0);
            Some(TriggerRelay {
                targetname: targetname.to_ascii_lowercase(),
                target: target.to_ascii_lowercase(),
                delay,
            })
        })
        .collect()
}

fn parse_rotator_triggers(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel],
    rotators: &[(usize, RotatingBrush)]) -> Vec<RotatorTrigger>
{
    let text = String::from_utf8_lossy(objects);
    let entities = parse_entities(&text);
    entities.iter().filter_map(|trigger| {
        if !trigger.get("classname")?.eq_ignore_ascii_case("trigger_multiple") { return None; }
        let target = trigger.get("target")?;
        let targets: Vec<_> = rotators.iter().enumerate().filter_map(|(i, (model, _))| {
            entities.iter().any(|e| e.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("func_rotating"))
                && e.get("targetname").is_some_and(|s| s.eq_ignore_ascii_case(target))
                && e.get("model").and_then(|s| s.trim().strip_prefix('*'))
                    .and_then(|s| s.parse::<usize>().ok()) == Some(*model)).then_some(i)
        }).collect();
        if targets.is_empty() { return None; }
        let (bounds_min, bounds_max) = resolve_entity_bounds(trigger, submodels)?;
        Some(RotatorTrigger { bounds_min, bounds_max, targets, inside: false })
    }).collect()
}

fn parse_gravity_triggers(objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel]) -> Vec<GravityTrigger> {
    let text = String::from_utf8_lossy(objects);
    parse_entities(&text).iter().filter_map(|ent| {
        if !ent.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("trigger_gravity")) {
            return None;
        }
        let (bounds_min, bounds_max) = resolve_entity_bounds(ent, submodels)?;
        let gravity = ent.get("gravity").and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v != 0.0).unwrap_or(400.0);
        let active = ent.get("run").and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(1) != 0;
        let targetname = ent.get("targetname").map(|v| v.to_string());
        Some(GravityTrigger { bounds_min, bounds_max, gravity, active, targetname })
    }).collect()
}

fn parse_gravity_controls(
    objects: &[u8], submodels: &[crate::renderer::formats::slv::Submodel],
    gravity_triggers: &[GravityTrigger],
) -> Vec<RotatorTrigger> {
    let text = String::from_utf8_lossy(objects);
    parse_entities(&text).iter().filter_map(|ent| {
        if !ent.get("classname")?.eq_ignore_ascii_case("trigger_multiple") { return None; }
        let target = ent.get("target")?;
        let targets: Vec<_> = gravity_triggers.iter().enumerate().filter_map(|(i, gravity)| {
            gravity.targetname.as_ref().is_some_and(|name| name.eq_ignore_ascii_case(target)).then_some(i)
        }).collect();
        if targets.is_empty() { return None; }
        let (bounds_min, bounds_max) = resolve_entity_bounds(ent, submodels)?;
        Some(RotatorTrigger { bounds_min, bounds_max, targets, inside: false })
    }).collect()
}

fn update_gravity_controls(controls: &mut [RotatorTrigger], triggers: &mut [GravityTrigger], feet: [f32; 3]) {
    for control in controls {
        let inside = (0..2).all(|i| feet[i] + PLAYER_RADIUS >= control.bounds_min[i]
            && feet[i] - PLAYER_RADIUS <= control.bounds_max[i])
            && feet[2] + PLAYER_HEIGHT >= control.bounds_min[2]
            && feet[2] <= control.bounds_max[2];
        if inside && !control.inside {
            for &index in &control.targets {
                if let Some(trigger) = triggers.get_mut(index) { trigger.active = !trigger.active; }
            }
        }
        control.inside = inside;
    }
}

fn gravity_trigger_velocity_delta(
    triggers: &[GravityTrigger], feet: [f32; 3], world_gravity: f32, dt: f32,
) -> f32 {
    let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
    let max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT];
    triggers.iter().filter(|t| t.active && (0..3).all(|i|
        min[i] <= t.bounds_max[i] && max[i] >= t.bounds_min[i]))
        .map(|t| (world_gravity - t.gravity) * dt).sum()
}

fn parse_map_triggers(
    objects: &[u8],
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> (Vec<JumpPadTrigger>, Vec<TeleportTrigger>, Vec<HurtTrigger>) {
    let text = String::from_utf8_lossy(objects);
    let entities = parse_entities(&text);

    let mut targets: std::collections::HashMap<String, ([f32; 3], f32, Option<f32>)> =
        std::collections::HashMap::new();
    for ent in &entities {
        let Some(targetname) = ent.get("targetname") else {
            continue;
        };
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else {
            continue;
        };
        let yaw = ent
            .get("angle")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .or_else(|| ent.get("angles").and_then(parse_vec3).map(|a| a[1]))
            .unwrap_or(0.0);
        let speed = ent
            .get("speed")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite());
        targets.insert(targetname.to_ascii_lowercase(), (origin, yaw, speed));
    }

    let mut jumppads = Vec::new();
    let mut teleports = Vec::new();
    let mut hurts = Vec::new();

    for ent in &entities {
        let Some(classname) = ent.get("classname") else {
            continue;
        };
        if classname.eq_ignore_ascii_case("trigger_jumppad")
            || classname.eq_ignore_ascii_case("trigger_push")
        {
            let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else {
                continue;
            };
            let is_push = classname.eq_ignore_ascii_case("trigger_push");
            let speed = ent
                .get("speed")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(if is_push { 1000.0 } else { 800.0 });
            let velocity = if let Some(mangle) = ent.get("mangle").and_then(parse_vec3) {
                let p = mangle[0].to_radians();
                let y = mangle[1].to_radians();
                [p.cos() * y.cos() * speed, p.cos() * y.sin() * speed, p.sin() * speed]
            } else if let Some(angles) = ent.get("angles").and_then(parse_vec3) {
                let p = angles[0].to_radians();
                let y = angles[1].to_radians();
                let z_sign = if is_push { -1.0 } else { 1.0 };
                [
                    p.cos() * y.cos() * speed,
                    p.cos() * y.sin() * speed,
                    z_sign * p.sin() * speed,
                ]
            } else if let Some(angle) = ent
                .get("angle")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
            {
                if (angle - -1.0).abs() < 0.01 {
                    [0.0, 0.0, speed]
                } else if (angle - -2.0).abs() < 0.01 {
                    [0.0, 0.0, -speed]
                } else {
                    let y = angle.to_radians();
                    [y.cos() * speed, y.sin() * speed, 0.0]
                }
            } else if let Some((dest, _, _)) = ent
                .get("target")
                .and_then(|t| targets.get(&t.to_ascii_lowercase()))
            {
                let center = [
                    (bounds_min[0] + bounds_max[0]) * 0.5,
                    (bounds_min[1] + bounds_max[1]) * 0.5,
                    (bounds_min[2] + bounds_max[2]) * 0.5,
                ];
                let dz = (dest[2] - center[2]).max(32.0);
                let time = (2.0 * dz / 800.0).sqrt().max(0.2);
                [
                    (dest[0] - center[0]) / time,
                    (dest[1] - center[1]) / time,
                    800.0 * time,
                ]
            } else {
                [0.0, 0.0, speed]
            };
            jumppads.push(JumpPadTrigger {
                bounds_min,
                bounds_max,
                velocity,
                continuous_push: is_push,
            });
        } else if classname.eq_ignore_ascii_case("teleport")
            || classname.eq_ignore_ascii_case("misc_teleporter")
            || classname.eq_ignore_ascii_case("teleporter")
            || classname.eq_ignore_ascii_case("trigger_teleport")
        {
            let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else {
                continue;
            };
            if let Some((dest_origin, dest_yaw, max_speed)) = ent
                .get("target")
                .and_then(|t| targets.get(&t.to_ascii_lowercase()))
            {
                teleports.push(TeleportTrigger {
                    bounds_min,
                    bounds_max,
                    dest_origin: *dest_origin,
                    dest_yaw: *dest_yaw,
                    max_speed: *max_speed,
                });
            }
        } else if classname.eq_ignore_ascii_case("trigger_hurt") {
            let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else {
                continue;
            };
            let damage = ent
                .get("dmg")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(5.0)
                .round()
                .max(1.0) as i32;
            let spawnflags = ent
                .get("spawnflags")
                .and_then(|v| v.trim().parse::<u32>().ok())
                .unwrap_or(0);
            let interval = if (spawnflags & 0x10) != 0 { 1.0 } else { 0.1 };
            hurts.push(HurtTrigger {
                bounds_min,
                bounds_max,
                damage,
                interval,
                active: (spawnflags & 1) == 0,
                targetname: ent.get("targetname").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()),
                toggleable: (spawnflags & 2) != 0,
            });
        }
    }

    (jumppads, teleports, hurts)
}

fn fallback_script_texture(tokens: &[String]) -> Option<(Vec<u8>, SurfaceBlend)> {
    let (name, blend) = fallback_wall_script_texture(tokens)?;
    Some((name, match blend {
        FallbackWallBlend::Opaque => SurfaceBlend::Opaque,
        FallbackWallBlend::Alpha(alpha) => SurfaceBlend::Alpha(alpha),
        FallbackWallBlend::Additive => SurfaceBlend::Additive,
        FallbackWallBlend::AdditiveAlpha => SurfaceBlend::AdditiveAlpha,
    }))
}

// The material gate is deliberately exact: unknown modifiers use fallback.
fn purple_floor_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", "nospots", ")", "layer", "0", "(", "map", "=",
        "test/purplegradient05", "procedure", "=", "hellfire05", ")"])
}

fn blue_ctf_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=",
        "test/bluegradient1", "procedure", "=", "ctf_base", ")"])
}

fn red_ctf_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=",
        "test/redgradient1", "procedure", "=", "ctf_base", ")"])
}

fn upload_ctf_fire(data_dir: &Path, palette_name: &[u8]) -> Option<(u32, crate::renderer::fire::DeskFire, u32)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, palette_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let script = std::fs::read(find_relative_file_ci(data_dir, &["Effectors", "basic", "spark_procedures.ses"])?).ok()?;
    let mut fire = crate::renderer::fire::DeskFire::from_ctf_script(&script, source.indexed?.palette).ok()?;
    let pixels = fire.advance(0);
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, fire, 0))
}

fn upload_purple_floor(data_dir: &Path) -> Option<(u32, crate::renderer::fire::PurpleFloorFire)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, b"test/purplegradient05", 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let path = find_relative_file_ci(data_dir, &["Effectors", "basic", "spark_procedures.ses"])?;
    let script = std::fs::read(path).ok()?;
    let mut fire = crate::renderer::fire::PurpleFloorFire::from_script(&script, source.indexed?.palette)?;
    let pixels = fire.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, fire))
}

fn upload_spark_procedure(
    data_dir: &Path,
    tex_name: &[u8],
    proc_name: &str,
) -> Option<(u32, crate::renderer::fire::GenericSparkFire)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, tex_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let path = find_relative_file_ci(data_dir, &["Effectors", "basic", "spark_procedures.ses"])?;
    let script = std::fs::read(path).ok()?;
    let mut fire = crate::renderer::fire::GenericSparkFire::from_named_script(
        &script, proc_name, source.indexed?.palette)?;
    let w = fire.width() as c_int;
    let h = fire.height() as c_int;
    let pixels = fire.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, w, h, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, fire))
}

fn upload_water_procedure(
    data_dir: &Path,
    tex_name: &[u8],
    proc_name: &str,
) -> Option<(u32, crate::renderer::water::WaterProcedure)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, tex_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let mut water = None;
    for script_name in ["special_procedures.ses", "liquid_procedures.ses", "liquid_procedures_bump.ses"] {
        let Some(path) = find_relative_file_ci(data_dir, &["Effectors", "basic", script_name]) else {
            continue;
        };
        let Ok(script) = std::fs::read(path) else {
            continue;
        };
        if let Some(inst) = crate::renderer::water::WaterProcedure::from_named_script(
            &script, proc_name, source.width, source.height, &source.pixels,
        ) {
            water = Some(inst);
            break;
        }
    }
    let mut water = water?;
    let w = water.width() as c_int;
    let h = water.height() as c_int;
    let pixels = water.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, w, h, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, water))
}

fn generic_spark_proc_spec(tokens: &[String]) -> Option<(Vec<u8>, &'static str)> {
    let map_tex = tokens
        .windows(3)
        .find(|w| w[0] == "map" && w[1] == "=")
        .and_then(|w| normalize_archive_texture_name(w[2].as_bytes()));
    for w in tokens.windows(3) {
        if w[0] == "procedure" && w[1] == "=" {
            let (default_tex, proc_name): (&[u8], &'static str) = match w[2].as_str() {
                "monitornoise" => (b"test/graygradient", "sparks::monitornoise"),
                "hellfire01" => (b"test/firegradient01", "sparks::hellfire01"),
                "hellfire02" => (b"test/firegradient02", "sparks::hellfire02"),
                "hellfire03" => (b"test/firegradient03", "sparks::hellfire03"),
                "hellfire04" => (b"test/firegradient04", "sparks::hellfire04"),
                "hellfire06" => (b"test/firegradient06", "sparks::hellfire06"),
                "hellfire07" => (b"test/firegradient07", "sparks::hellfire07"),
                "hellfire08" => (b"test/firegradient08", "sparks::hellfire08"),
                "hellfire09" => (b"test/firegradient09", "sparks::hellfire09"),
                "hellfire10" => (b"test/firegradient10", "sparks::hellfire10"),
                "hellfire11" => (b"test/firegradient11", "sparks::hellfire11"),
                "hellfire12" => (b"test/firegradient12", "sparks::hellfire12"),
                "hellfire13" => (b"test/firegradient13", "sparks::hellfire13"),
                "hellrising01" => (b"test/hellredgradient02", "sparks::hellrising01"),
                "hellslime01" => (b"test/slimegradient01", "sparks::hellslime01"),
                "helllightning01" => (b"test/hellbluegradient01", "sparks::helllightning01"),
                "lightningblue256_01" => (b"test/hellbluegradient01", "sparks::lightningblue256_01"),
                "lightningblue256_02" => (b"test/hellbluegradient01", "sparks::lightningblue256_02"),
                _ => return None,
            };
            return Some((map_tex.unwrap_or_else(|| default_tex.to_vec()), proc_name));
        }
    }
    None
}

fn water_proc_spec(tokens: &[String]) -> Option<(Vec<u8>, &'static str)> {
    let map_tex = tokens
        .windows(3)
        .find(|w| w[0] == "map" && w[1] == "=")
        .and_then(|w| normalize_archive_texture_name(w[2].as_bytes()))?;
    for w in tokens.windows(3) {
        if w[0] == "procedure" && w[1] == "=" {
            let proc_name: &'static str = match w[2].as_str() {
                "pacific01" => "water::pacific01",
                "pacific02" => "water::pacific02",
                "lightrain01" => "water::lightrain01",
                "heavyrain01" => "water::heavyrain01",
                "proforpool01" => "water::proforpool01",
                "swamp01" => "water::swamp01",
                "noisy01" => "water::noisy01",
                "noisy02" => "water::noisy02",
                "pacific01_bump" => "waterphong::pacific01_bump",
                "pacific02_bump" => "waterphong::pacific02_bump",
                "lightrain01_bump" => "waterphong::lightrain01_bump",
                "heavyrain01_bump" => "waterphong::heavyrain01_bump",
                "swamp01_bump" => "waterphong::swamp01_bump",
                "noisy01_bump" => "waterphong::noisy01_bump",
                "noisy02_bump" => "waterphong::noisy02_bump",
                _ => return None,
            };
            return Some((map_tex, proc_name));
        }
    }
    None
}

fn upload_lava(data_dir: &Path) -> Option<(u32, crate::renderer::lava::LavaPreview)> {
    let textures = std::fs::read_dir(data_dir).ok()?.flatten().find_map(|entry| {
        (entry.file_name().to_string_lossy().eq_ignore_ascii_case("textures") && entry.path().is_dir())
            .then(|| entry.path())
    })?;
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &textures, b"liquids/lava01", 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let script = std::fs::read(find_relative_file_ci(data_dir, &["Effectors", "basic", "liquid_procedures.ses"])?).ok()?;
    let mut lava = crate::renderer::lava::LavaPreview::from_script(
        &script, source.width, source.height, &source.pixels)?;
    let pixels = lava.advance(0.0)?;
    let mut id = 0;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 { return None; }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0,
            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
    }
    Some((id, lava))
}

fn is_editor_utility_texture(name: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(name) else {
        return false;
    };
    let trimmed = s.trim_end_matches('\0').trim();
    matches!(
        trimmed.to_ascii_uppercase().as_str(),
        "T00/CLIP"
            | "T00/TRIGGER"
            | "T00/ORIGIN"
            | "T00/CLGAUGE"
            | "T00/HINT"
            | "T00/SKIP"
            | "T00/PORTAL"
    )
}

fn pickup_spec_for_classname(classname: &str) -> Option<(&'static str, PickupKind)> {
    match classname.to_ascii_lowercase().as_str() {
        "item_health_small" => Some(("level/health10.smd", PickupKind::Health { amount: 10, overheal: true })),
        "item_health" => Some(("level/health25.smd", PickupKind::Health { amount: 25, overheal: false })),
        "item_health_large" => Some(("level/health50.smd", PickupKind::Health { amount: 50, overheal: false })),
        "item_health_mega" => Some(("level/health100.smd", PickupKind::Health { amount: 100, overheal: true })),
        "item_armor_jacket" | "item_armor_shard" => {
            Some(("level/armor_kevlar.smd", PickupKind::Armor { amount: 25, max_armor: 100 }))
        }
        "item_armor_combat" => Some(("level/armor_kevlar.smd", PickupKind::Armor { amount: 50, max_armor: 150 })),
        "item_armor_body" => Some(("level/armor_titanium.smd", PickupKind::Armor { amount: 100, max_armor: 200 })),
        "weapon_pistol" => Some(("level/pistol.smd", PickupKind::Weapon { weapon_idx: 0, ammo_amount: 12 })),
        "weapon_machinegun" => Some(("level/machinegun.smd", PickupKind::Weapon { weapon_idx: 1, ammo_amount: 30 })),
        "weapon_shotgun" => Some(("level/shotgun.smd", PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 })),
        "weapon_grenadelauncher" => Some(("level/glauncher.smd", PickupKind::Weapon { weapon_idx: 3, ammo_amount: 10 })),
        "weapon_railgun" | "weapon_rifle" => Some(("level/rifle.smd", PickupKind::Weapon { weapon_idx: 4, ammo_amount: 10 })),
        "weapon_rocketlauncher" => Some(("level/rlauncher.smd", PickupKind::Weapon { weapon_idx: 5, ammo_amount: 10 })),
        "weapon_hyperblaster" => Some(("level/hyperblaster.smd", PickupKind::Weapon { weapon_idx: 6, ammo_amount: 30 })),
        "weapon_elektra" => Some(("level/elektra.smd", PickupKind::Weapon { weapon_idx: 7, ammo_amount: 20 })),
        "weapon_supersonic" | "weapon_bfg" => Some(("level/supersonic.smd", PickupKind::Weapon { weapon_idx: 8, ammo_amount: 10 })),
        "ammo_bullets" => Some(("level/ammob1.smd", PickupKind::Ammo { weapon_idx: 1, amount: 30 })),
        "ammo_shells" => Some(("level/ammob2.smd", PickupKind::Ammo { weapon_idx: 2, amount: 10 })),
        "ammo_slugs" | "ammo_nails" => Some(("level/ammob3.smd", PickupKind::Ammo { weapon_idx: 4, amount: 10 })),
        "ammo_grenades" => Some(("level/gbox.smd", PickupKind::Ammo { weapon_idx: 3, amount: 10 })),
        "ammo_rockets" => Some(("level/rbox.smd", PickupKind::Ammo { weapon_idx: 5, amount: 10 })),
        "ammo_cells" => Some(("level/cells.smd", PickupKind::Ammo { weapon_idx: 6, amount: 30 })),
        "item_quad" | "item_fatality" => Some(("level/fatality.smd", PickupKind::Powerup(PowerupKind::Fatality))),
        "item_protector" => Some(("level/protector.smd", PickupKind::Powerup(PowerupKind::Protector))),
        "item_boomerang" => Some(("level/boomerang.smd", PickupKind::Powerup(PowerupKind::Boomer))),
        "item_pack" => Some(("level/ete_pack.smd", PickupKind::Powerup(PowerupKind::Pack))),
        "item_medipack" => Some(("level/medipack.smd", PickupKind::Medipack)),
        _ => None,
    }
}

fn find_relative_file_ci(root: &Path, rel_parts: &[&str]) -> Option<PathBuf> {
    let mut cur = root.to_path_buf();
    for part in rel_parts {
        let direct = cur.join(part);
        if direct.exists() {
            cur = direct;
            continue;
        }
        let entries = std::fs::read_dir(&cur).ok()?;
        let mut matched = None;
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part) {
                matched = Some(entry.path());
                break;
            }
        }
        cur = matched?;
    }
    cur.is_file().then_some(cur)
}

fn resolve_smd_texture_name(
    effector_name: &[u8],
    scripts: Option<&EffectorScriptIndex>,
) -> Option<Vec<u8>> {
    if effector_name.is_empty() {
        return None;
    }
    if let Some(tokens) = scripts.and_then(|idx| {
        std::str::from_utf8(effector_name).ok().and_then(|s| idx.get(s))
    }) {
        if let Some((tex, _)) = fallback_script_texture(tokens) {
            return Some(tex);
        }
    }
    normalize_archive_texture_name(effector_name)
}

// Player materials are named <model>_<skin>0; model names can contain underscores.
// Only select an actual scripted team material, so custom models keep their default.
fn player_team_texture_name(
    default_effector: &[u8],
    team_game: bool,
    team: Option<&[u8]>,
    scripts: Option<&EffectorScriptIndex>,
) -> Option<Vec<u8>> {
    let color = match (team_game, team) {
        (true, Some(b"1")) => "blue",
        (true, Some(b"2")) => "red",
        _ => return None,
    };
    let default = std::str::from_utf8(default_effector).ok()?;
    let (model, _) = default.rsplit_once('_')?;
    let candidate = format!("{model}_{color}0");
    let tokens = scripts?.get(&candidate)?;
    fallback_script_texture(tokens).map(|(texture, _)| texture)
}

fn classify_material(
    name: &[u8],
    flags: u32,
    scripts: Option<&EffectorScriptIndex>,
) -> Option<(Vec<u8>, SurfaceBlend)> {
    if (flags & SURF_NODRAW) != 0 || is_editor_utility_texture(name) {
        return None;
    }
    let script = scripts.and_then(|idx| {
        std::str::from_utf8(name).ok().and_then(|s| idx.get(s))
    });
    if let Some(tokens) = script {
        if flags & 4 == 0 && invisible_clip_wall_script(tokens) {
            return None;
        }
        if let Some(layers) = lighting_n10_layers(tokens) {
            if let Some(first) = layers.into_iter().next() {
                return Some((first.name, SurfaceBlend::Additive));
            }
        }
        if let Some((tex, _, _, _)) = lighting_n11_script(tokens) {
            return Some((tex, SurfaceBlend::Opaque));
        }
        if let Some(wreck) = layered_wreck_wall_script(tokens) {
            return Some((wreck.base_name, SurfaceBlend::Opaque));
        }
        if let Some(tex) = wall_script_texture(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some((tex, _)) = environment_wall_script(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some(tex) = cutout_wall_script(tokens) {
            return Some((tex.name, SurfaceBlend::Cutout));
        }
        if let Some((tex, alpha)) = translucent_glass_wall_script(tokens) {
            return Some((tex, SurfaceBlend::Alpha(alpha)));
        }
        if let Some((tex, decay)) = lightflow_wall_preview(tokens) {
            return Some((tex, SurfaceBlend::VertDecay(decay)));
        }
        if let Some((tex, tint)) = lava_wall_preview(tokens) {
            return Some((tex, SurfaceBlend::Alpha(tint[3])));
        }
        if let Some(tex) = flare_wall_script_base(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some(tex) = first_frame_wall_sequence(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some((tex, _)) = first_frame_environment_wall_sequence(tokens) {
            return Some((tex.name, SurfaceBlend::Opaque));
        }
        if let Some((frames, _)) = additive_wall_sequence(tokens) {
            if let Some(first) = frames.into_iter().next() {
                return Some((first, SurfaceBlend::Additive));
            }
        }
        if let Some(spec) = wall_effect_spec(tokens) {
            let blend = match spec.blend {
                WallEffectBlend::Opaque => SurfaceBlend::Opaque,
                WallEffectBlend::Alpha(a) => SurfaceBlend::Alpha(a),
                WallEffectBlend::Additive => SurfaceBlend::Additive,
                WallEffectBlend::AdditiveAlpha => SurfaceBlend::AdditiveAlpha,
                WallEffectBlend::VertDecay(d) => SurfaceBlend::VertDecay(d),
            };
            return Some((spec.base_name, blend));
        }
        if let Some(fallback) = fallback_script_texture(tokens) {
            return Some(fallback);
        }
    }
    direct_wall_texture_name(name, flags, script.is_some())
        .map(|tex| (tex, SurfaceBlend::Opaque))
}

// Only suppress lighting for script forms whose base-layer interpretation is
// already recognized. Unknown fallback scripts retain the previous behavior.
fn recognized_wall_uses_lightmap(tokens: &[String]) -> Option<bool> {
    if lighting_n10_layers(tokens).is_some() || lighting_n11_script(tokens).is_some() {
        return Some(false);
    }
    wall_script_texture(tokens)
        .or_else(|| layered_wreck_wall_script(tokens).map(|w| crate::renderer::formats::resource::WallScriptTexture {
            name: w.base_name,
            use_lightmap: w.use_lightmap,
        }))
        .or_else(|| environment_wall_script(tokens).map(|(base, _)| base))
        .or_else(|| cutout_wall_script(tokens))
        .or_else(|| flare_wall_script_base(tokens))
        .or_else(|| first_frame_wall_sequence(tokens))
        .or_else(|| first_frame_environment_wall_sequence(tokens).map(|(base, _)| base))
        .or_else(|| wall_effect_spec(tokens).map(|w| crate::renderer::formats::resource::WallScriptTexture {
            name: w.base_name,
            use_lightmap: w.use_lightmap,
        }))
        .map(|base| base.use_lightmap)
}

#[derive(Clone, Debug, PartialEq)]
struct ParsedFlareSpec {
    texture: Vec<u8>,
    scale: f32,
    color: [f32; 3],
    offset: f32,
    emit_point: bool,
    light_style: Option<i32>,
    no_break: bool,
}

fn parse_flare_block(tokens: &[String]) -> Option<&[String]> {
    let start = tokens.windows(2).position(|w| w == ["flare", "("])?;
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(start + 1) {
        match tok.as_str() {
            "(" => depth += 1,
            ")" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&tokens[start + 2..idx]);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_surface_flare(tokens: &[String], scripts: &EffectorScriptIndex) -> Option<ParsedFlareSpec> {
    let block = parse_flare_block(tokens)?;
    let mut flare_name: Option<&str> = None;
    let mut base_color: Option<[f32; 3]> = None;
    let mut color_scale = 1.0f32;
    let mut offset = 0.0f32;
    let mut emit_point = false;
    let mut light_style = None;
    let mut no_break = false;

    let mut i = 0usize;
    while i < block.len() {
        match block[i].as_str() {
            "flare" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    flare_name = block.get(i + 2).map(String::as_str);
                    i += 3;
                    continue;
                }
            }
            "rgbstyle" => {
                let mode = block.get(i + 1).map(String::as_str).unwrap_or("");
                if mode == "fixed" {
                    if block.get(i + 2).map(String::as_str) == Some("(")
                        && block.get(i + 7).map(String::as_str) == Some(")")
                    {
                        let r = block[i + 3].parse::<f32>().ok()?;
                        let g = block[i + 4].parse::<f32>().ok()?;
                        let b = block[i + 5].parse::<f32>().ok()?;
                        let a = block[i + 6].parse::<f32>().ok()?;
                        if !(0.0..=1.0).contains(&r)
                            || !(0.0..=1.0).contains(&g)
                            || !(0.0..=1.0).contains(&b)
                            || !(0.0..=1.0).contains(&a)
                        {
                            return None;
                        }
                        base_color = Some([r * a, g * a, b * a]);
                        i += 8;
                        continue;
                    }
                    return None;
                } else if mode == "identity" {
                    base_color = Some([1.0, 1.0, 1.0]);
                    i += 2;
                    continue;
                } else if mode == "lightstyle" {
                    let style = block.get(i + 2).and_then(|s| s.parse::<i32>().ok());
                    light_style = style;
                    base_color = Some([1.0, 1.0, 1.0]);
                    i += if style.is_some() { 3 } else { 2 };
                    continue;
                }
            }
            "colorscale" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    let val = block.get(i + 2)?.parse::<f32>().ok()?;
                    if !(0.0..=4.0).contains(&val) {
                        return None;
                    }
                    color_scale = val;
                    i += 3;
                    continue;
                }
            }
            "offset" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    let val = block.get(i + 2)?.parse::<f32>().ok()?;
                    if !val.is_finite() {
                        return None;
                    }
                    offset = val;
                    i += 3;
                    continue;
                }
            }
            "emittype" => {
                if block.get(i + 1).map(String::as_str) == Some("=") {
                    if block.get(i + 2).map(String::as_str) == Some("point") {
                        emit_point = true;
                    }
                    i += 3;
                    continue;
                }
            }
            "nobreak" => {
                no_break = true;
            }
            _ => {}
        }
        i += 1;
    }

    let name = flare_name?;
    let effect = scripts.get(name)?;
    if !effect.windows(2).any(|w| w == ["clienteffect", "polyblend"]) {
        return None;
    }
    let mut flare_map: Option<&str> = None;
    let mut scale = 1.0f32;
    let mut k = 0usize;
    while k < effect.len() {
        if effect[k] == "map" && effect.get(k + 1).map(String::as_str) == Some("=") {
            if let Some(m) = effect.get(k + 2) {
                flare_map = Some(m.as_str());
            }
            k += 3;
            continue;
        }
        if effect[k] == "scale" && effect.get(k + 1).map(String::as_str) == Some("=") {
            if let Some(val) = effect.get(k + 2).and_then(|s| s.parse::<f32>().ok()) {
                if val.is_finite() {
                    scale = val;
                }
            }
            k += 3;
            continue;
        }
        k += 1;
    }
    let texture = normalize_archive_texture_name(flare_map?.as_bytes())?;
    let mut color = base_color?;
    for c in &mut color {
        *c *= color_scale;
    }
    Some(ParsedFlareSpec { texture, scale, color, offset, emit_point, light_style, no_break })
}

// Approximate the shipped fixed-color N06/N07 coronas, not the general
// PolyBlend evaluator or its line-of-sight trace.
fn fixed_corona_color(tokens: &[String], scripts: &EffectorScriptIndex) -> Option<[f32; 3]> {
    flare_wall_script_base(tokens)?;
    parse_surface_flare(tokens, scripts).map(|spec| spec.color)
}

fn corona_geometry(vertices: &[Vertex]) -> Option<([f32; 3], [f32; 3], f32)> {
    if vertices.is_empty() { return None; }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut nsum = [0.0f32; 3];
    for vertex in vertices {
        for axis in 0..3 {
            let value = vertex.position[axis];
            if !value.is_finite() { return None; }
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
            if vertex.normal[axis].is_finite() {
                nsum[axis] += vertex.normal[axis];
            }
        }
    }
    let center = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
    let extent = (0..3).map(|i| max[i] - min[i]).fold(0.0f32, f32::max);
    if !(1.0..=256.0).contains(&extent) || !center.iter().all(|v| v.is_finite()) { return None; }
    let nlen = (nsum[0] * nsum[0] + nsum[1] * nsum[1] + nsum[2] * nsum[2]).sqrt();
    let normal = if nlen > 1e-4 {
        [nsum[0] / nlen, nsum[1] / nlen, nsum[2] / nlen]
    } else {
        [0.0, 0.0, 1.0]
    };
    Some((center, normal, (extent * 0.75).clamp(8.0, 96.0)))
}

fn parse_light_styles(entities: &[ParsedEntity<'_>]) -> Vec<LightStyleState> {
    let mut named_styles: HashMap<String, i32> = HashMap::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.to_ascii_lowercase().starts_with("light") { continue; }
        let Some(targetname) = ent.get("targetname") else { continue };
        let Some(style_index) = ent.get("style")
            .or_else(|| ent.get("lightstyle"))
            .and_then(|s| s.trim().parse::<i32>().ok())
            .filter(|&s| s >= 32)
        else { continue };
        named_styles.insert(targetname.to_ascii_lowercase(), style_index);
    }

    let mut styles = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.to_ascii_lowercase().starts_with("light") { continue; }
        let style_index = ent.get("style")
            .or_else(|| ent.get("lightstyle"))
            .and_then(|s| s.trim().parse::<i32>().ok())
            .filter(|&s| s >= 32)
            .or_else(|| {
                ent.get("lightstylename")
                    .and_then(|name| named_styles.get(&name.to_ascii_lowercase()).copied())
            });
        let Some(style_index) = style_index else { continue };
        let spawnflags = ent.get("spawnflags")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let targetname = ent.get("targetname").map(|s| s.to_ascii_lowercase());
        styles.push(LightStyleState {
            style_index,
            targetname,
            on: (spawnflags & 1) == 0,
        });
    }
    styles
}

/// A shot-out lamp goes dark instantly and stays out until the break window ends.
fn flare_fade_factor(fade_start: f32, fade_end: f32, time_sec: f32) -> f32 {
    if fade_start == 0.0 || time_sec < fade_start || fade_end <= time_sec {
        1.0
    } else {
        0.0
    }
}

fn light_style_rgb(
    light_styles: &[LightStyleState],
    break_scale: &HashMap<i32, f32>,
    style_index: i32,
    enabled: bool,
) -> [f32; 3] {
    if !enabled {
        return [0.0, 0.0, 0.0];
    }
    let mut scale = if style_index < 32 || style_index >= 128 {
        light_styles
            .iter()
            .find(|s| s.style_index == style_index)
            .map_or(1.0, |s| if s.on { 1.0 } else { 0.0 })
    } else if light_styles.iter().find(|s| s.style_index == style_index).is_some_and(|s| s.on) {
        1.0
    } else {
        0.0
    };
    if let Some(&f) = break_scale.get(&style_index) {
        scale *= f;
    }
    [scale, scale, scale]
}

fn normalize_speaker_sound(raw: &str) -> Option<String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() { return None; }
    let rel = trimmed.strip_prefix("Sounds/").or_else(|| trimmed.strip_prefix("sounds/")).unwrap_or(&trimmed);
    let mut out = rel.to_string();
    if !out.rsplit('/').next().is_some_and(|name| name.contains('.')) {
        out.push_str(".wav");
    }
    Some(out)
}

fn step_target_speaker_list(
    speakers: &mut [TargetSpeaker],
    listener: [f32; 3],
    dt: f32,
) -> (Vec<(String, f32, Option<[f32; 3]>)>, Vec<(String, f32, Option<[f32; 3]>)>) {
    let mut one_shots = Vec::new();
    let mut active_loops: Vec<(String, f32, Option<[f32; 3]>)> = Vec::new();
    if !dt.is_finite() || dt <= 0.0 {
        return (one_shots, active_loops);
    }
    for spk in speakers {
        let is_global = (spk.spawnflags & 4) != 0 || spk.attenuation <= 0.0;
        let pos = (!is_global).then_some(spk.origin);
        let gain = if is_global {
            spk.volume
        } else {
            let dx = spk.origin[0] - listener[0];
            let dy = spk.origin[1] - listener[1];
            let dz = spk.origin[2] - listener[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let max_dist = 1000.0 / spk.attenuation.max(0.1);
            ((1.0 - dist / max_dist).clamp(0.0, 1.0)) * spk.volume
        };
        if (spk.spawnflags & 1) != 0 {
            if gain > 0.01 {
                if let Some(existing) = active_loops.iter_mut().find(|(p, _, _)| p.eq_ignore_ascii_case(&spk.noises[0])) {
                    if gain > existing.1 {
                        existing.1 = gain;
                        existing.2 = pos;
                    }
                } else {
                    active_loops.push((spk.noises[0].clone(), gain, pos));
                }
            }
        } else if (spk.spawnflags & 3) == 0 {
            spk.next_play_time -= dt;
            if spk.next_play_time <= 0.0 {
                let mut total_w = 0.0f32;
                let mut weights = [0.0f32; 8];
                let count = spk.noises.len().min(8);
                for i in 0..count {
                    total_w += if spk.last_index == Some(i) { 0.25 } else { 1.0 };
                    weights[i] = total_w;
                }
                spk.rng = spk.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let r = (((spk.rng >> 16) & 0x7fff) as f32 / 32767.0) * total_w;
                let mut chosen = 0usize;
                for i in 0..count {
                    chosen = i;
                    if r <= weights[i] { break; }
                }
                spk.last_index = Some(chosen);
                if gain > 0.01 {
                    one_shots.push((spk.noises[chosen].clone(), gain, pos));
                }
                spk.rng = spk.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let r2 = ((spk.rng >> 16) & 0x7fff) as f32 / 32767.0;
                spk.next_play_time = spk.tradius + r2 * spk.randomwait;
            }
        }
    }
    (one_shots, active_loops)
}

fn parse_target_speakers(entities: &[ParsedEntity<'_>]) -> Vec<TargetSpeaker> {
    let mut speakers = Vec::new();
    for (idx, ent) in entities.iter().enumerate() {
        if !ent.get("classname").is_some_and(|s| s.eq_ignore_ascii_case("target_speaker")) {
            continue;
        }
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        let mut noises = Vec::new();
        for key in ["noise0", "noise1", "noise2", "noise3", "noise4", "noise5", "noise6", "noise7"] {
            if let Some(path) = ent.get(key).and_then(normalize_speaker_sound) {
                noises.push(path);
            }
        }
        if noises.is_empty() {
            if let Some(path) = ent.get("noise").and_then(normalize_speaker_sound) {
                noises.push(path);
            }
        }
        if noises.is_empty() { continue; }
        let mut volume = ent.get("volume").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite()).unwrap_or(1.0);
        if volume <= 0.0 { volume = 1.0; }
        if volume > 1.0 { volume *= 0.00390625; }
        let volume = (volume.clamp(0.0, 1.0)) * 0.5;
        let raw_atten = ent.get("attenuation").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite()).unwrap_or(0.0);
        let attenuation = if raw_atten == 0.0 { 1.0 } else if raw_atten == -1.0 { 0.0 } else { raw_atten.max(0.0) };
        let tradius = ent.get("tradius").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(10.0);
        let randomwait = ent.get("randomwait").and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(0.0);
        let spawnflags = ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
        let mut rng = 0x51a7_3c1du32.wrapping_add((idx as u32 + 1).wrapping_mul(2_654_435_761));
        let mut next_f32 = || {
            rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((rng >> 16) & 0x7fff) as f32 / 32767.0
        };
        let next_play_time = if (spawnflags & 3) == 0 {
            next_f32() * tradius + next_f32() * randomwait
        } else {
            0.0
        };
        speakers.push(TargetSpeaker {
            origin,
            noises,
            volume,
            attenuation,
            tradius,
            randomwait,
            spawnflags,
            next_play_time,
            last_index: None,
            rng,
            pvs_gated: false,
        });
    }
    speakers
}

fn parse_breakables(
    entities: &[ParsedEntity<'_>],
    submodels: &[crate::renderer::formats::slv::Submodel],
) -> Vec<BreakableBrush> {
    let mut breakables = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("func_breakable") { continue; }
        let Some(model_str) = ent.get("model") else { continue };
        let Ok(model) = model_str.trim().trim_start_matches('*').parse::<usize>() else { continue };
        if model == 0 || model >= submodels.len() { continue; }
        let Some((bounds_min, bounds_max)) = resolve_entity_bounds(ent, submodels) else { continue };
        let health = ent.get("inithealth")
            .or_else(|| ent.get("init_health"))
            .or_else(|| ent.get("health"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(30.0);
        let respawn_time = ent.get("respawntime")
            .or_else(|| ent.get("respawn_time"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(0.0);
        let debris_count = ent.get("ndebris")
            .or_else(|| ent.get("debriscount"))
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(10);
        let target = ent.get("target").map(|s| s.to_ascii_lowercase());
        let sound_start = ent.get("sound_start")
            .or_else(|| ent.get("soundstart"))
            .or_else(|| ent.get("sound"))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.replace('\\', "/"));
        breakables.push(BreakableBrush {
            model,
            bounds_min,
            bounds_max,
            health,
            max_health: health,
            respawn_time,
            respawn_timer: 0.0,
            debris_count,
            target,
            sound_start,
            broken: false,
        });
    }
    breakables
}

fn parse_teleporter_effects(entities: &[ParsedEntity<'_>]) -> Vec<[f32; 3]> {
    let mut origins = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("client_effect") { continue; }
        let Some(clefname) = ent.get("clefname") else { continue };
        if !clefname.eq_ignore_ascii_case("teleporter") { continue; }
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        origins.push(origin);
    }
    origins
}

fn parse_client_effect_sprays(
    entities: &[ParsedEntity<'_>],
    scripts: Option<&EffectorScriptIndex>,
) -> Vec<ParticleSprayInstance> {
    let Some(scripts) = scripts else { return Vec::new(); };
    let mut sprays = Vec::new();
    for (i, ent) in entities.iter().enumerate() {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("client_effect")
            && !classname.eq_ignore_ascii_case("map_effect")
        {
            continue;
        }
        let Some(clefname) = ent.get("clefname") else { continue };
        if clefname.eq_ignore_ascii_case("teleporter") { continue; }
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        let yaw_deg = ent.get("angle")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .or_else(|| ent.get("angles").and_then(parse_vec3).map(|a| a[1]))
            .unwrap_or(0.0);
        let Some(tokens) = scripts.get(clefname) else { continue };
        let Some(config) = parse_particle_spray_config(tokens) else { continue };
        sprays.push(ParticleSprayInstance::new(
            origin,
            yaw_deg,
            config,
            0x51f2_3a4bu32.wrapping_add(i as u32 + 1),
        ));
    }
    sprays
}

fn parse_map_effect_flares<F>(
    entities: &[ParsedEntity<'_>],
    scripts: Option<&EffectorScriptIndex>,
    texture_cache: &mut HashMap<Vec<u8>, u32>,
    owned_textures: &mut Vec<u32>,
    mut upload_texture: F,
) -> Vec<SurfaceFlare>
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    let Some(scripts) = scripts else { return Vec::new(); };
    let mut flares = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("map_effect") { continue };
        let Some(clefname) = ent.get("clefname") else { continue };
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        let Some(tokens) = scripts.get(clefname) else { continue };
        let Some(spec) = parse_surface_flare(tokens, scripts) else { continue };
        let key = spec.texture.to_ascii_lowercase();
        let texture_id = if let Some(&cached) = texture_cache.get(&key) {
            cached
        } else {
            let id = upload_texture(&spec.texture).unwrap_or(0);
            if id != 0 { owned_textures.push(id); }
            texture_cache.insert(key, id);
            id
        };
        if texture_id == 0 { continue; }
        flares.push(SurfaceFlare {
            texture_id,
            center: origin,
            normal: [0.0, 0.0, 1.0],
            offset: spec.offset,
            emit_point: true,
            scale: spec.scale,
            color: spec.color,
            light_style: spec.light_style,
            breakable_light_style: None,
            no_break: spec.no_break,
            fade_start_time: 0.0,
            fade_end_time: 0.0,
            fade_alpha: std::cell::Cell::new(0.0),
            attached_lift: None,
            attached_rotator: None,
            targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
            enabled: ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) & 1 == 0,
        });
    }
    flares
}

// Approximate the original visibility-dependent render batches with connected
// surfaces of the same effector and mover. Different SLV texture-info records
// can name the same effector; exact shared positions connect their faces.
fn assign_decay_group_maxima(surfaces: &mut [LoadedSurface]) {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<usize> = (0..surfaces.len()).collect();
    let mut positions = HashMap::new();
    for (i, surface) in surfaces.iter().enumerate() {
        if !matches!(surface.blend, SurfaceBlend::VertDecay(_)) { continue; }
        for vertex in &surface.vertices {
            let bits = vertex.position.map(|x| if x == 0.0 { 0 } else { x.to_bits() });
            let key = (surface.decay_material, surface.mover, surface.rotator, bits);
            if let Some(&other) = positions.get(&key) {
                let a = root(&mut parent, i);
                let b = root(&mut parent, other);
                parent[a] = b;
            } else {
                positions.insert(key, i);
            }
        }
    }
    let mut maxima = vec![-99999.0f32; surfaces.len()];
    for (i, surface) in surfaces.iter().enumerate() {
        if !matches!(surface.blend, SurfaceBlend::VertDecay(_)) { continue; }
        let group = root(&mut parent, i);
        for vertex in &surface.vertices {
            maxima[group] = maxima[group].max(vertex.position[2]);
        }
    }
    for (i, surface) in surfaces.iter_mut().enumerate() {
        if matches!(surface.blend, SurfaceBlend::VertDecay(_)) {
            surface.decay_max_z = maxima[root(&mut parent, i)];
        }
    }
}

fn upload_lightmap_rgba(rgba: &[u8]) -> Option<u32> {
    if rgba.len() != lightmap::RGBA_BYTES {
        return None;
    }
    let mut id = 0u32;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 {
            return None;
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as c_int,
            LIGHTMAP_SIDE as c_int,
            LIGHTMAP_SIDE as c_int,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            rgba.as_ptr().cast(),
        );
    }
    Some(id)
}

fn upload_dlight_spot_texture() -> u32 {
    const SIZE: usize = 64;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        let dy = (y as f32 + 0.5) / (SIZE as f32 * 0.5) - 1.0;
        for x in 0..SIZE {
            let dx = (x as f32 + 0.5) / (SIZE as f32 * 0.5) - 1.0;
            let r2 = dx * dx + dy * dy;
            let v = (1.0 - r2).clamp(0.0, 1.0);
            let intensity = (v * v * 255.0).round() as u8;
            rgba.extend_from_slice(&[intensity, intensity, intensity, 255]);
        }
    }
    let mut id = 0u32;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 {
            return 0;
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as c_int,
            SIZE as c_int,
            SIZE as c_int,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            rgba.as_ptr().cast(),
        );
    }
    id
}

pub fn load_slv_map<F>(
    map_name: &str,
    maps_dir: &Path,
    data_dir: Option<&Path>,
    mut upload_texture: F,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    load_slv_map_with_sky_uploader(map_name, maps_dir, data_dir, &mut upload_texture, None::<fn(&[u8]) -> Option<u32>>, 1)
}

pub fn load_slv_map_with_sky_uploader<F, S>(
    map_name: &str,
    maps_dir: &Path,
    data_dir: Option<&Path>,
    upload_texture: F,
    upload_sky_texture: Option<S>,
    world_detail: u8,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
    S: FnMut(&[u8]) -> Option<u32>,
{
    load_slv_map_with_sky_uploader_and_shift(
        map_name,
        maps_dir,
        data_dir,
        upload_texture,
        upload_sky_texture,
        world_detail,
        0,
    )
}

pub fn load_slv_map_with_sky_uploader_and_shift<F, S>(
    map_name: &str,
    maps_dir: &Path,
    data_dir: Option<&Path>,
    mut upload_texture: F,
    mut upload_sky_texture: Option<S>,
    world_detail: u8,
    lightmap_shift: u32,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
    S: FnMut(&[u8]) -> Option<u32>,
{
    let path = find_map_file_ci(maps_dir, map_name)
        .ok_or_else(|| format!("map '{map_name}' not found in {}", maps_dir.display()))?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let metadata = SlvMetadata::parse(&bytes).map_err(|e| format!("SLV metadata error: {e:?}"))?;
    let collision = CollisionData::parse(&bytes).map_err(|e| format!("SLV collision error: {e:?}"))?;
    let visibility = crate::renderer::formats::slv::BspVisibility::parse_from_slv(&bytes)
        .ok()
        .flatten();
    let mut light_grid = crate::renderer::formats::slv::BspLightGrid::parse_from_slv(&bytes)
        .ok()
        .flatten();
    if let Some(grid) = light_grid.as_mut() {
        grid.apply_overbright_shift(lightmap_shift);
    }
    let first_node = metadata.submodels.first().map_or(0, |m| m.source_words[0]);
    let lit = LitGeometry::parse(&bytes, lightmap_shift, false)
        .map_err(|e| format!("SLV geometry error: {e:?}"))?;
    let mut parsed_lifts = parse_lifts(&metadata.objects, &metadata.submodels);
    let mut parsed_rotators = parse_rotating_brushes(&metadata.objects, &metadata.submodels);
    let rotator_triggers = parse_rotator_triggers(&metadata.objects, &metadata.submodels, &parsed_rotators);
    let object_text = String::from_utf8_lossy(&metadata.objects);
    let entities = parse_entities(&object_text);
    let effect_triggers = parse_effect_triggers(&entities, &metadata.submodels);
    let trigger_relays = parse_trigger_relays(&entities);
    let light_styles = parse_light_styles(&entities);
    let breakables = parse_breakables(&entities, &metadata.submodels);
    let mut target_speakers = parse_target_speakers(&entities);
    let teleporter_sprays: Vec<TeleporterSpray> = parse_teleporter_effects(&entities)
        .into_iter()
        .enumerate()
        .map(|(i, origin)| TeleporterSpray::new(origin, 0x9e37_79b9u32.wrapping_add(i as u32 + 1)))
        .collect();

    let scripts = data_dir.and_then(|d| EffectorScriptIndex::scan_directory(d).ok());
    let mut particle_sprays = parse_client_effect_sprays(&entities, scripts.as_ref());
    let fog_volumes = parse_bsp_fog_volumes(&bytes, &collision, scripts.as_ref());
    let mut owned_textures = Vec::new();
    let mut no_mipmaps_textures = Vec::new();
    let mut texture_cache: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut materials: Vec<Option<(u32, SurfaceBlend)>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut corona_colors = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut animations = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut wave_deforms = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut base_tc_mods = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tc_mods_list: Vec<Vec<TexCoordMod>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tex_gen_list: Vec<TexGenMode> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut rgb_wave_list: Vec<Option<ShaderWave>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut alpha_wave_list: Vec<Option<ShaderWave>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut rgb_mode_list: Vec<ShaderColorMode> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut alpha_mode_list: Vec<ShaderColorMode> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut additive_env_layers_list = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut extra_wall_layers_list: Vec<Vec<WallExtraLayer>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut decal_textures = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut detail_textures = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut overlays = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut use_lightmaps = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tints = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut lava_animations = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut cull_modes = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut tesla_materials = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut purple_fire = None;
    let mut purple_attempted = false;
    let mut blue_fire = None;
    let mut blue_attempted = false;
    let mut red_fire = None;
    let mut red_attempted = false;
    let mut spark_procedures: Vec<(u32, crate::renderer::fire::GenericSparkFire)> = Vec::new();
    let mut spark_proc_cache: HashMap<(Vec<u8>, &'static str), u32> = HashMap::new();
    let mut water_procedures: Vec<(u32, crate::renderer::water::WaterProcedure)> = Vec::new();
    let mut water_proc_cache: HashMap<(Vec<u8>, &'static str), u32> = HashMap::new();
    let mut lava_procedure = None;
    let mut lava_attempted = false;
    let mut sky = None;
    let mut sky_materials = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut surface_materials = Vec::with_capacity(lit.geometry.texture_info.len());

    for info in &lit.geometry.texture_info {
        let surf_mat = if info.flags & SURF_NODRAW != 0 {
            None
        } else {
            Some(
                scripts
                    .as_ref()
                    .and_then(|index| std::str::from_utf8(&info.name).ok().map(|n| effector_surface_material(n, index)))
                    .unwrap_or_default(),
            )
        };
        surface_materials.push(surf_mat);
        let mut load_cached_tex = |name: &[u8]| -> u32 {
            let key = name.to_ascii_lowercase();
            if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }
        };
        let tesla_spec = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            tesla_script_spec(index.get(name)?)
        }).filter(|_| info.flags & SURF_NODRAW == 0);
        let tesla = tesla_spec.and_then(|spec| {
            let base_id = spec.base_opaque.map(|b| load_cached_tex(b.as_bytes())).unwrap_or(0);
            let electric = [
                load_cached_tex(spec.electric[0].as_bytes()),
                load_cached_tex(spec.electric[1].as_bytes()),
            ];
            let grid_id = spec.grid.map(|g| load_cached_tex(g.as_bytes())).unwrap_or(0);
            (base_id != 0 || electric.iter().any(|&id| id != 0) || grid_id != 0).then_some(
                TeslaSurfaceLayers {
                    base_opaque: (base_id != 0).then_some(base_id),
                    use_lightmap_env: spec.use_lightmap_env,
                    electric,
                    grid: (grid_id != 0).then_some(grid_id),
                },
            )
        });
        tesla_materials.push(tesla);
        let sky_definition = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            sky_script(index.get(name)?)
        });
        sky_materials.push(sky_definition.is_some());
        if sky.is_none() {
            if let Some((base, cloud, gradient, speed, depth, size)) = sky_definition {
                let mut faces = [0; 6];
                for (id, suffix) in faces.iter_mut().zip(["_ft", "_bk", "_lf", "_rt", "_dn", "_up"]) {
                    let mut name = base.clone();
                    name.extend_from_slice(suffix.as_bytes());
                    *id = match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&name).unwrap_or(0),
                        None => upload_texture(&name).unwrap_or(0),
                    };
                    if *id != 0 { owned_textures.push(*id); }
                }
                let cloud = if cloud.is_empty() { 0 } else {
                    match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&cloud).unwrap_or(0),
                        None => upload_texture(&cloud).unwrap_or(0),
                    }
                };
                if cloud != 0 { owned_textures.push(cloud); }
                let lightning = scripts.as_ref().and_then(|index| {
                    let name = std::str::from_utf8(&info.name).ok()?;
                    let spec = sky_lightning_script(index.get(name)?)?;
                    let (bolt_tex_name, bolt_depth, bolt_size) =
                        sky_lightning_bolt_layer(index.get(&spec.effector_name)?)?;
                    let bolt_tex = match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&bolt_tex_name).unwrap_or(0),
                        None => upload_texture(&bolt_tex_name).unwrap_or(0),
                    };
                    if bolt_tex == 0 {
                        return None;
                    }
                    owned_textures.push(bolt_tex);
                    Some(std::cell::RefCell::new(SkyLightningRuntime::new(
                        bolt_tex,
                        bolt_depth,
                        bolt_size,
                        spec,
                    )))
                });
                sky = Some(SkyPreview { faces, cloud, gradient, speed, depth, size, lightning });
            }
        }
        let cull_mode = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            tokens.windows(3).find_map(|w| {
                if w[0].eq_ignore_ascii_case("cull") && w[1] == "=" {
                    match w[2].to_ascii_lowercase().as_str() {
                        "front" => Some(0u8),
                        "back" => Some(1u8),
                        "twosided" | "disable" | "none" => Some(2u8),
                        _ => None,
                    }
                } else {
                    None
                }
            })
        }).unwrap_or(0u8);
        cull_modes.push(cull_mode);
        let is_purple = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(purple_floor_script(index.get(name)?))
        }).unwrap_or(false);
        let is_blue = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(blue_ctf_script(index.get(name)?))
        }).unwrap_or(false);
        let is_red = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(red_ctf_script(index.get(name)?))
        }).unwrap_or(false);
        let lava = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            lava_wall_preview(index.get(name)?)
        });
        let spark_proc = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            generic_spark_proc_spec(index.get(name)?)
        });
        let water_proc = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            water_proc_spec(index.get(name)?)
        });
        let n11 = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            lighting_n11_script(index.get(name)?)
        });
        let n10 = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            lighting_n10_layers(index.get(name)?)
        });
        let base_tc_mod = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let (_, scale, rotate) = single_layer_additive_tcmod(index.get(name)?)?;
            Some((scale, rotate))
        });
        let wall_eff = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            wall_effect_spec(index.get(name)?)
        });
        wave_deforms.push(
            n11.as_ref()
                .map(|(_, _, wave, _)| *wave)
                .or_else(|| wall_eff.as_ref().and_then(|w| w.wave_deform)),
        );
        base_tc_mods.push(base_tc_mod);
        tc_mods_list.push(wall_eff.as_ref().map(|w| w.tc_mods.clone()).unwrap_or_default());
        tex_gen_list.push(wall_eff.as_ref().map(|w| w.tex_gen).unwrap_or_default());
        rgb_wave_list.push(wall_eff.as_ref().and_then(|w| w.rgb_wave));
        alpha_wave_list.push(wall_eff.as_ref().and_then(|w| w.alpha_wave));
        rgb_mode_list.push(wall_eff.as_ref().map(|w| w.rgb_mode).unwrap_or(ShaderColorMode::Identity));
        alpha_mode_list.push(wall_eff.as_ref().map(|w| w.alpha_mode).unwrap_or(ShaderColorMode::Identity));
        lava_animations.push(lava.is_some());
        tints.push(
            n11.as_ref().map(|(_, tint, _, _)| *tint)
                .or_else(|| lava.as_ref().map(|(_, tint)| *tint))
                .or_else(|| wall_eff.as_ref().map(|w| w.tint))
                .unwrap_or([1.0; 4]),
        );
        use_lightmaps.push(!is_purple && !is_blue && !is_red && spark_proc.is_none() && scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            recognized_wall_uses_lightmap(index.get(name)?)
        }).unwrap_or(true));
        let corona = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            parse_surface_flare(index.get(name)?, index)
        });
        corona_colors.push(corona);
        let classified = if tesla.is_some() { Some((Vec::new(), SurfaceBlend::Additive)) }
            else if *sky_materials.last().unwrap() { None }
            else { classify_material(&info.name, info.flags, scripts.as_ref()) };
        let resolved = classified.map(|(tex_name, blend)| {
            if let Some(layers) = tesla { return (layers.base_opaque.unwrap_or(layers.electric[0]), blend); }
            if lava.is_some() {
                if !lava_attempted {
                    lava_attempted = true;
                    lava_procedure = data_dir.and_then(upload_lava);
                    if let Some((id, _)) = &lava_procedure { owned_textures.push(*id); }
                }
                if let Some((id, _)) = &lava_procedure { return (*id, blend); }
            }
            if is_purple {
                if !purple_attempted {
                    purple_attempted = true;
                    purple_fire = data_dir.and_then(upload_purple_floor);
                    if let Some((id, _)) = &purple_fire { owned_textures.push(*id); }
                }
                if let Some((id, _)) = &purple_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_blue {
                if !blue_attempted {
                    blue_attempted = true;
                    blue_fire = data_dir.and_then(|d| upload_ctf_fire(d, b"test/bluegradient1"));
                    if let Some((id, _, _)) = &blue_fire { owned_textures.push(*id); }
                }
                if let Some((id, _, _)) = &blue_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_red {
                if !red_attempted {
                    red_attempted = true;
                    red_fire = data_dir.and_then(|d| upload_ctf_fire(d, b"test/redgradient1"));
                    if let Some((id, _, _)) = &red_fire { owned_textures.push(*id); }
                }
                if let Some((id, _, _)) = &red_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if let Some((spark_tex, proc_name)) = spark_proc {
                let cache_key = (spark_tex.clone(), proc_name);
                if let Some(&cached_id) = spark_proc_cache.get(&cache_key) {
                    if cached_id != 0 { return (cached_id, SurfaceBlend::Opaque); }
                } else {
                    let uploaded = data_dir.and_then(|d| upload_spark_procedure(d, &spark_tex, proc_name));
                    let id = if let Some((id, fire)) = uploaded {
                        owned_textures.push(id);
                        spark_procedures.push((id, fire));
                        id
                    } else { 0 };
                    spark_proc_cache.insert(cache_key, id);
                    if id != 0 { return (id, SurfaceBlend::Opaque); }
                }
            }
            if let Some((water_tex, proc_name)) = water_proc {
                let proc_key = (water_tex.to_ascii_lowercase(), proc_name);
                if let Some(&cached_id) = water_proc_cache.get(&proc_key) {
                    if cached_id != 0 { return (cached_id, blend); }
                } else {
                    let uploaded = data_dir.and_then(|d| upload_water_procedure(d, &water_tex, proc_name));
                    let id = if let Some((id, water)) = uploaded {
                        owned_textures.push(id);
                        water_procedures.push((id, water));
                        id
                    } else { 0 };
                    water_proc_cache.insert(proc_key, id);
                    if id != 0 { return (id, blend); }
                }
            }
            if n11.is_some() {
                let proc_key = (tex_name.to_ascii_lowercase(), "water::pattern01");
                if let Some(&cached_id) = water_proc_cache.get(&proc_key) {
                    if cached_id != 0 { return (cached_id, blend); }
                } else {
                    let uploaded = data_dir.and_then(|d| upload_water_procedure(d, &tex_name, "water::pattern01"));
                    let id = if let Some((id, water)) = uploaded {
                        owned_textures.push(id);
                        water_procedures.push((id, water));
                        id
                    } else { 0 };
                    water_proc_cache.insert(proc_key, id);
                    if id != 0 { return (id, blend); }
                }
            }
            let key = tex_name.to_ascii_lowercase();
            let tex_id = if let Some(&cached) = texture_cache.get(&key) {
                cached
            } else {
                let id = upload_texture(&tex_name).unwrap_or(0);
                if id != 0 {
                    owned_textures.push(id);
                }
                texture_cache.insert(key, id);
                id
            };
            if tex_id != 0 {
                let has_nomipmaps = scripts.as_ref().is_some_and(|index| {
                    std::str::from_utf8(&info.name).ok().and_then(|n| index.get(n))
                        .is_some_and(|tokens| tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps")))
                });
                if has_nomipmaps && !no_mipmaps_textures.contains(&tex_id) {
                    no_mipmaps_textures.push(tex_id);
                }
            }
            (tex_id, blend)
        });
        materials.push(resolved);
        let animation = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            additive_wall_sequence(tokens)
                .or_else(|| wall_texture_sequence(tokens))
                .or_else(|| wall_effect_spec(tokens).and_then(|w| w.sequence))
        }).and_then(|(frames, frame_seconds)| {
            let ids: Vec<_> = frames.iter().map(|name| {
                let key = name.to_ascii_lowercase();
                if let Some(&id) = texture_cache.get(&key) { return id; }
                let id = upload_texture(name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }).collect();
            ids.iter().any(|&id| id != 0)
                .then(|| std::sync::Arc::new(WallAnimation { frames: ids, frame_seconds }))
        });
        animations.push(animation);
        let overlay = n11.as_ref().and_then(|(_, _, _, layer)| {
            let key = layer.name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&layer.name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id,
                alpha: layer.alpha,
                scale: layer.scale,
                additive: true,
                turbulence: layer.turbulence,
                rotate_deg_per_sec: layer.rotate_deg_per_sec,
                scroll: [0.0, 0.0],
            })
        }).or_else(|| scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            environment_wall_script(tokens)
                .or_else(|| first_frame_environment_wall_sequence(tokens))
        }).and_then(|(_, overlay)| {
            let key = overlay.name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&overlay.name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id, alpha: overlay.alpha, scale: overlay.scale,
                additive: overlay.additive, turbulence: overlay.lighting_n04_turbulence,
                rotate_deg_per_sec: 0.0,
                scroll: [0.0, 0.0],
            })
        }));
        overlays.push(overlay);
        let mut env_layers: Vec<SurfaceOverlay> = n10.unwrap_or_default().into_iter().filter_map(|layer| {
            let key = layer.name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&layer.name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id,
                alpha: layer.alpha,
                scale: layer.scale,
                additive: true,
                turbulence: layer.turbulence,
                rotate_deg_per_sec: layer.rotate_deg_per_sec,
                scroll: [0.0, 0.0],
            })
        }).collect();
        let wreck = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            layered_wreck_wall_script(index.get(name)?)
        });
        if let Some(ref w) = wreck {
            let key = w.env_name.to_ascii_lowercase();
            let texture_id = if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&w.env_name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            };
            if texture_id != 0 {
                env_layers.push(SurfaceOverlay {
                    texture_id,
                    alpha: 1.0,
                    scale: [1.0, 1.0],
                    additive: true,
                    turbulence: false,
                    rotate_deg_per_sec: 0.0,
                    scroll: [0.0, w.env_v_scroll],
                });
            }
        }
        let decal_id = wreck.as_ref().map(|w| {
            let key = w.decal_name.to_ascii_lowercase();
            if let Some(&id) = texture_cache.get(&key) { id } else {
                let id = upload_texture(&w.decal_name).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }
        }).unwrap_or(0);
        decal_textures.push(decal_id);
        additive_env_layers_list.push(env_layers);
        let mut extra_layers = Vec::new();
        if let Some(ref w) = wall_eff {
            for layer in &w.extra_layers {
                let mut load_tex = |name: &[u8]| -> u32 {
                    let key = name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                };
                let texture_id = load_tex(&layer.base_name);
                let animation = layer.sequence.as_ref().and_then(|(frames, sec)| {
                    let ids: Vec<u32> = frames.iter().map(|f| load_tex(f)).collect();
                    ids.iter().any(|&id| id != 0).then_some((ids, *sec))
                });
                if texture_id != 0 || animation.is_some() {
                    extra_layers.push(WallExtraLayer {
                        texture_id,
                        animation,
                        blend: layer.blend,
                        tint: layer.tint,
                        tc_mods: layer.tc_mods.clone(),
                        tex_gen: layer.tex_gen,
                        rgb_mode: layer.rgb_mode,
                        alpha_mode: layer.alpha_mode,
                    });
                }
            }
        }
        extra_wall_layers_list.push(extra_layers);
        let detail_id = if matches!(materials.last().and_then(|m| *m), Some((_, SurfaceBlend::Opaque | SurfaceBlend::Cutout))) {
            let tokens = scripts.as_ref().and_then(|index| {
                std::str::from_utf8(&info.name).ok().and_then(|s| index.get(s))
            });
            surface_detail_texture(tokens).map(|dname| {
                let key = dname.to_ascii_lowercase();
                if let Some(&id) = texture_cache.get(&key) { id } else {
                    let id = upload_texture(&dname).unwrap_or(0);
                    if id != 0 { owned_textures.push(id); }
                    texture_cache.insert(key, id);
                    id
                }
            }).unwrap_or(0)
        } else { 0 };
        detail_textures.push(detail_id);
    }

    let corona_textures: Vec<u32> = corona_colors.iter().map(|spec| {
        let Some(spec) = spec else { return 0; };
        let key = spec.texture.to_ascii_lowercase();
        if let Some(&id) = texture_cache.get(&key) {
            return id;
        }
        let id = upload_texture(&spec.texture).unwrap_or(0);
        if id != 0 { owned_textures.push(id); }
        texture_cache.insert(key, id);
        id
    }).collect();
    let teleporter_effect_texture = if !teleporter_sprays.is_empty() {
        let id = upload_texture(b"lens/a03").unwrap_or(0);
        if id != 0 { owned_textures.push(id); }
        id
    } else { 0 };
    for spray in &mut particle_sprays {
        if matches!(
            spray.config.mode,
            ParticleSprayMode::PolySegs | ParticleSprayMode::Polygons | ParticleSprayMode::Beam
        ) {
            if let Some(name) = spray.config.texture_name.as_deref() {
                if let Some(&cached) = texture_cache.get(name) {
                    spray.texture_id = cached;
                } else {
                    let id = upload_texture(name).unwrap_or(0);
                    if id != 0 {
                        owned_textures.push(id);
                        texture_cache.insert(name.to_vec(), id);
                    }
                    spray.texture_id = id;
                }
            }
        }
    }
    let mut poly_blends = Vec::new();
    let mut sky_planets = Vec::new();
    let mut sun_dir = [0.441835f32, 0.56807, 0.694313];
    let mut sun_flare = Vec::new();
    if let Some(scripts) = scripts.as_ref() {
        let sun_flare_specs = scripts
            .get("SunFlares")
            .map(|t| parse_sun_flares(t))
            .unwrap_or_default();
        let orient_table: Vec<OrientBasis> = scripts
            .get("Orients")
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        for ent in &entities {
            let Some(classname) = ent.get("classname") else { continue };
            let is_planet = classname.eq_ignore_ascii_case("planet");
            let is_effect = classname.eq_ignore_ascii_case("client_effect")
                || classname.eq_ignore_ascii_case("map_effect");
            if !is_planet && !is_effect {
                continue;
            }
            let Some(clefname) = ent.get("clefname") else { continue };
            if clefname.eq_ignore_ascii_case("teleporter") {
                continue;
            }
            let origin = ent.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
            let end_origin = ent.get("endorigin").and_then(parse_vec3);
            let Some(tokens) = scripts.get(clefname) else { continue };
            let Some(spec) = parse_poly_blend_spec(tokens, &orient_table) else { continue };
            if sun_flare.is_empty()
                && let Some(ref flare_name) = spec.cur_flare
                && let Some(flare_spec) = sun_flare_specs.iter().find(|s| s.name.eq_ignore_ascii_case(flare_name))
            {
                for entry in &flare_spec.entries {
                    let key = entry.texture.to_ascii_lowercase();
                    let tex_id = if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(&entry.texture).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    };
                    if tex_id != 0 {
                        sun_flare.push(SunFlareRenderEntry {
                            texture: tex_id,
                            location: entry.location,
                            scale: entry.scale,
                            color: entry.color,
                        });
                    }
                }
            }
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|name| {
                    let key = name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .collect();
            if frames.iter().all(|&id| id == 0) {
                continue;
            }
            let spawnflags = ent
                .get("spawnflags")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(0);
            let sky_sun_dir = is_planet && (spawnflags & 1) != 0;
            if sky_sun_dir {
                let len = (origin[0] * origin[0] + origin[1] * origin[1] + 2000.0 * 2000.0).sqrt();
                if len > 1e-6 {
                    sun_dir = [origin[0] / len, origin[1] / len, 2000.0 / len];
                }
            }
            let target_lc = ent.get("target").map(|s| s.to_ascii_lowercase());
            let attached_lift = target_lc.as_deref().and_then(|t| {
                parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(t))
            });
            let attached_rotator = target_lc.as_deref().and_then(|t| {
                parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(t))
            });
            let inst = PolyBlendInstance {
                origin,
                end_origin,
                spec,
                frames,
                start_time: 0.0,
                is_sky: is_planet,
                sky_sun_dir,
                attached_lift,
                attached_rotator,
                targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
                enabled: ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) & 1 == 0,
            };
            if is_planet {
                sky_planets.push(inst);
            } else {
                poly_blends.push(inst);
            }
        }
    }

    let mut trees = Vec::new();
    if let Some(scripts) = scripts.as_ref() {
        for (ent_idx, ent) in entities.iter().enumerate() {
            let Some(classname) = ent.get("classname") else { continue; };
            if !classname.eq_ignore_ascii_case("client_effect")
                && !classname.eq_ignore_ascii_case("map_effect")
            {
                continue;
            }
            let Some(clefname) = ent.get("clefname") else { continue; };
            let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue; };
            let Some(tokens) = scripts.get(clefname) else { continue; };
            let Some(spec) = parse_tree_spec(tokens, scripts) else { continue; };
            let mut load_tex = |name: Option<&[u8]>| -> u32 {
                let Some(n) = name else { return 0; };
                let key = n.to_ascii_lowercase();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(n).unwrap_or(0);
                    if id != 0 { owned_textures.push(id); }
                    texture_cache.insert(key, id);
                    id
                }
            };
            let bark_tex = load_tex(spec.bark_texture.as_deref());
            let leaf_tex = load_tex(spec.leaf_texture.as_deref());
            let mut tree = build_procedural_tree(
                origin,
                &spec,
                bark_tex,
                leaf_tex,
                0x71e3_0001u32.wrapping_add(ent_idx as u32),
            );
            if let Some(target_lc) = ent.get("target").map(|s| s.to_ascii_lowercase()) {
                tree.attached_lift = parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(target_lc.as_str()));
                tree.attached_rotator = parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(target_lc.as_str()));
            }
            trees.push(tree);
        }
    }
    for spray in &mut particle_sprays {
        if let Some(ent) = entities.iter().find(|e| {
            e.get("classname").is_some_and(|c| c.eq_ignore_ascii_case("client_effect") || c.eq_ignore_ascii_case("map_effect"))
                && e.get("origin").and_then(parse_vec3) == Some(spray.base_origin)
        }) {
            spray.targetname = ent.get("targetname").map(|s| s.to_ascii_lowercase());
            spray.enabled = ent.get("spawnflags").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) & 1 == 0;
            if let Some(target_lc) = ent.get("target").map(|s| s.to_ascii_lowercase()) {
                spray.attached_lift = parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(target_lc.as_str()));
                spray.attached_rotator = parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(target_lc.as_str()));
            }
        }
    }

    let mut map_effect_flares = parse_map_effect_flares(
        &entities,
        scripts.as_ref(),
        &mut texture_cache,
        &mut owned_textures,
        &mut upload_texture,
    );
    for flare in &mut map_effect_flares {
        if let Some(ent) = entities.iter().find(|e| {
            e.get("classname").is_some_and(|c| c.eq_ignore_ascii_case("map_effect"))
                && e.get("origin").and_then(parse_vec3) == Some(flare.center)
        }) && let Some(target_lc) = ent.get("target").map(|s| s.to_ascii_lowercase())
        {
            flare.attached_lift = parsed_lifts.iter().position(|(_, l)| l.targetname.as_deref() == Some(target_lc.as_str()));
            flare.attached_rotator = parsed_rotators.iter().position(|(_, r)| r.targetname.as_deref() == Some(target_lc.as_str()));
        }
    }

    // partBreak0 (weapon_actions.ses, media id 0x10): sparks emitted when a lamp is shot out.
    let break_spray = scripts.as_ref()
        .and_then(|s| s.get("partBreak0"))
        .and_then(|tokens| parse_particle_spray_config(tokens))
        .map(|cfg| {
            let tex = cfg.texture_name.as_deref().map_or(0, |name| {
                if let Some(&cached) = texture_cache.get(name) { return cached; }
                let id = upload_texture(name).unwrap_or(0);
                if id != 0 {
                    owned_textures.push(id);
                    texture_cache.insert(name.to_vec(), id);
                }
                id
            });
            (cfg, tex)
        });

    let base_lightmaps = lit.static_lightmaps.clone().unwrap_or_default();
    let style_atlases = lit.style_atlases;
    let total_style_placements = style_atlases.as_ref().map_or(0, |a| a.placements.len());
    let mut lightmap_style_refs = vec![Vec::new(); base_lightmaps.len()];
    let mut lightmap_ids = Vec::with_capacity(base_lightmaps.len());

    let hidden_trigger_ranges: Vec<(usize, usize)> = entities
        .iter()
        .filter_map(|ent| {
            let classname = ent.get("classname")?;
            let lower = classname.to_ascii_lowercase();
            if !lower.starts_with("trigger_")
                && !matches!(lower.as_str(), "teleport" | "teleporter" | "misc_teleporter")
            {
                return None;
            }
            let model = ent.get("model")?.trim().strip_prefix('*')?.parse::<usize>().ok()?;
            if model == 0 {
                return None;
            }
            let words = metadata.submodels.get(model)?.source_words;
            let start = usize::try_from(words[1]).ok()?;
            let count = usize::try_from(words[2]).ok()?;
            let end = start.checked_add(count)?;
            Some((start, end))
        })
        .collect();

    if let Some(ref atlases) = style_atlases {
        for (idx, surf) in lit.geometry.surfaces.iter().enumerate() {
            if hidden_trigger_ranges.iter().any(|&(start, end)| idx >= start && idx < end) {
                continue;
            }
            let Ok(ti) = usize::try_from(surf.texture_info) else { continue };
            if !use_lightmaps.get(ti).copied().unwrap_or(true) {
                continue;
            }
            let Some(lm_idx) = lightmap::surface_lightmap(surf.lightmap, base_lightmaps.len()) else {
                continue;
            };
            let range = surf.style_range(total_style_placements);
            let refs = &mut lightmap_style_refs[lm_idx];
            for p_idx in range {
                if !refs.contains(&p_idx) {
                    refs.push(p_idx);
                }
            }
        }
        let mut composited = vec![0u8; lightmap::RGBA_BYTES];
        for (lm_idx, base) in base_lightmaps.iter().enumerate() {
            let id = if lightmap_style_refs[lm_idx].is_empty() {
                upload_lightmap_rgba(base).unwrap_or(0)
            } else {
                lightmap::composite_lightmap_styles(
                    base,
                    &mut composited,
                    &atlases.placements,
                    &lightmap_style_refs[lm_idx],
                    &atlases.images,
                    |style_idx| light_style_rgb(&light_styles, &HashMap::new(), style_idx, true),
                );
                upload_lightmap_rgba(&composited).unwrap_or(0)
            };
            if id != 0 {
                owned_textures.push(id);
            }
            lightmap_ids.push(id);
        }
    } else {
        for base in &base_lightmaps {
            let id = upload_lightmap_rgba(base).unwrap_or(0);
            if id != 0 {
                owned_textures.push(id);
            }
            lightmap_ids.push(id);
        }
    }

    let mut surfaces = Vec::new();
    let mut decay_materials: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut triangle_count = 0usize;
    let mut min_pt = [f32::INFINITY; 3];
    let mut max_pt = [f32::NEG_INFINITY; 3];

    for idx in 0..lit.geometry.surfaces.len() {
        if hidden_trigger_ranges.iter().any(|&(start, end)| idx >= start && idx < end) {
            continue;
        }
        let surf_rec = &lit.geometry.surfaces[idx];
        let (mesh, patch_source) = if surf_rec.kind == 2 {
            let threshold = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_subdivisions(world_detail);
            let Ok(patch_mesh) = lit.geometry.tessellate_patch_adaptive(idx, threshold) else {
                continue;
            };
            let Ok(ti) = usize::try_from(surf_rec.texture_info) else {
                continue;
            };
            if ti >= lit.geometry.texture_info.len() {
                continue;
            }
            let pw = u32::from_le_bytes(surf_rec.disk_record[128..132].try_into().unwrap()) as usize;
            let ph = u32::from_le_bytes(surf_rec.disk_record[132..136].try_into().unwrap()) as usize;
            let mut p_min = [f32::INFINITY; 3];
            let mut p_max = [f32::NEG_INFINITY; 3];
            for v in &patch_mesh.vertices {
                for axis in 0..3 {
                    p_min[axis] = p_min[axis].min(v.position[axis]);
                    p_max[axis] = p_max[axis].max(v.position[axis]);
                }
            }
            let center = [
                (p_min[0] + p_max[0]) * 0.5,
                (p_min[1] + p_max[1]) * 0.5,
                (p_min[2] + p_max[2]) * 0.5,
            ];
            let radius = ((p_max[0] - center[0]).powi(2)
                + (p_max[1] - center[1]).powi(2)
                + (p_max[2] - center[2]).powi(2))
            .sqrt();
            let patch_src = lit.geometry.vertices.get(surf_rec.vertex_range.clone()).map(|control| {
                PatchSource {
                    width: pw,
                    height: ph,
                    control: control.to_vec(),
                    grid_width: patch_mesh.grid_width,
                    grid_height: patch_mesh.grid_height,
                    row_lod_errors: patch_mesh.row_lod_errors,
                    col_lod_errors: patch_mesh.col_lod_errors,
                    radius,
                }
            });
            (
                crate::renderer::formats::slv_geometry::SurfaceMesh {
                    texture_info: ti,
                    kind: surf_rec.kind,
                    lightmap: surf_rec.lightmap,
                    vertices: patch_mesh.vertices,
                    indices: patch_mesh.indices,
                },
                patch_src,
            )
        } else {
            let Ok(Some(mesh)) = lit.geometry.surface_mesh(idx, 4) else {
                continue;
            };
            (mesh, None)
        };
        if mesh.indices.is_empty() || mesh.vertices.is_empty() {
            continue;
        }
        let material = if sky_materials.get(mesh.texture_info).copied().unwrap_or(false) {
            Some((0, SurfaceBlend::Sky))
        } else { materials.get(mesh.texture_info).copied().flatten() };
        let Some((texture_id, blend)) = material else {
            continue;
        };
        for v in &mesh.vertices {
            for axis in 0..3 {
                min_pt[axis] = min_pt[axis].min(v.position[axis]);
                max_pt[axis] = max_pt[axis].max(v.position[axis]);
            }
        }
        let uses_lightmap = use_lightmaps.get(mesh.texture_info).copied().unwrap_or(true);
        let lightmap_id = if uses_lightmap {
            lightmap::surface_lightmap(mesh.lightmap, lightmap_ids.len())
                .map(|lm_idx| lightmap_ids[lm_idx]).unwrap_or(0)
        } else { 0 };
        triangle_count += mesh.indices.len() / 3;
        let flare = corona_colors.get(mesh.texture_info).and_then(|s| s.as_ref())
            .and_then(|spec| {
                let texture_id = corona_textures.get(mesh.texture_info).copied().unwrap_or(0);
                if texture_id == 0 { return None; }
                let flare_surf_idx = i32::from_le_bytes(
                    lit.geometry.surfaces[idx].disk_record[128..132].try_into().unwrap()
                );
                let breakable_light_style = usize::try_from(flare_surf_idx)
                    .ok()
                    .filter(|&i| i > 0)
                    .and_then(|i| lit.geometry.surfaces.get(i))
                    .map(|fs| i32::from_le_bytes(fs.disk_record[132..136].try_into().unwrap()))
                    .filter(|&style| style >= 128);
                corona_geometry(&mesh.vertices)
                    .map(|(center, normal, _)| SurfaceFlare {
                        texture_id,
                        center,
                        normal,
                        offset: spec.offset,
                        emit_point: spec.emit_point,
                        scale: spec.scale,
                        color: spec.color,
                        light_style: spec.light_style,
                        breakable_light_style,
                        no_break: spec.no_break,
                        fade_start_time: 0.0,
                        fade_end_time: 0.0,
                        fade_alpha: std::cell::Cell::new(0.0),
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                    })
            });
        let next_material = decay_materials.len();
        let decay_material = *decay_materials.entry(
            lit.geometry.texture_info[mesh.texture_info].name.to_ascii_lowercase()
        ).or_insert(next_material);
        let mut s_min = [f32::INFINITY; 3];
        let mut s_max = [f32::NEG_INFINITY; 3];
        for v in &mesh.vertices {
            for axis in 0..3 {
                s_min[axis] = s_min[axis].min(v.position[axis]);
                s_max[axis] = s_max[axis].max(v.position[axis]);
            }
        }
        let center = std::array::from_fn(|axis| {
            let sum: f64 = mesh.vertices.iter().map(|v| f64::from(v.position[axis])).sum();
            (sum / mesh.vertices.len() as f64) as f32
        });
        let is_mirror = lit
            .geometry
            .texture_info[mesh.texture_info]
            .name
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case(b"mirror"));
        surfaces.push(LoadedSurface {
            texture_id,
            decal_texture_id: decal_textures.get(mesh.texture_info).copied().unwrap_or(0),
            animation: animations.get(mesh.texture_info).cloned().flatten(),
            lightmap_id,
            detail_texture_id: detail_textures.get(mesh.texture_info).copied().unwrap_or(0),
            blend,
            flare,
            decay_material,
            decay_max_z: -99999.0,
            center,
            bounds_min: s_min,
            bounds_max: s_max,
            overlay: overlays.get(mesh.texture_info).copied().flatten(),
            additive_env_layers: additive_env_layers_list.get(mesh.texture_info).cloned().unwrap_or_default(),
            extra_wall_layers: extra_wall_layers_list.get(mesh.texture_info).cloned().unwrap_or_default(),
            wave_deform: wave_deforms.get(mesh.texture_info).copied().flatten(),
            base_tc_mod: base_tc_mods.get(mesh.texture_info).copied().flatten(),
            tc_mods: tc_mods_list.get(mesh.texture_info).cloned().unwrap_or_default(),
            tex_gen: tex_gen_list.get(mesh.texture_info).copied().unwrap_or_default(),
            rgb_wave: rgb_wave_list.get(mesh.texture_info).copied().flatten(),
            alpha_wave: alpha_wave_list.get(mesh.texture_info).copied().flatten(),
            rgb_mode: rgb_mode_list.get(mesh.texture_info).copied().unwrap_or(ShaderColorMode::Identity),
            alpha_mode: alpha_mode_list.get(mesh.texture_info).copied().unwrap_or(ShaderColorMode::Identity),
            tesla_layers: tesla_materials.get(mesh.texture_info).copied().flatten(),
            fog: usize::try_from(lit.geometry.surfaces[idx].fog).ok()
                .and_then(|i| fog_volumes.get(i).copied().flatten()),
            patch_source,
            cull_mode: cull_modes.get(mesh.texture_info).copied().unwrap_or(0),
            tint: tints.get(mesh.texture_info).copied().unwrap_or([1.0; 4]),
            lava_animation: lava_animations.get(mesh.texture_info).copied().unwrap_or(false),
            vertices: mesh.vertices,
            indices: mesh.indices,
            mover: parsed_lifts.iter().position(|(model, _)| {
                let words = metadata.submodels[*model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return false };
                let Ok(count) = usize::try_from(words[2]) else { return false };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end)
            }),
            rotator: parsed_rotators.iter().position(|(model, _)| {
                let words = metadata.submodels[*model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return false };
                let Ok(count) = usize::try_from(words[2]) else { return false };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end)
            }),
            breakable: breakables.iter().position(|brk| {
                let words = metadata.submodels[brk.model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return false };
                let Ok(count) = usize::try_from(words[2]) else { return false };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end)
            }),
            is_mirror,
        });
    }
    assign_decay_group_maxima(&mut surfaces);

    let fallback_pos = if min_pt[0].is_finite() {
        [
            (min_pt[0] + max_pt[0]) * 0.5,
            (min_pt[1] + max_pt[1]) * 0.5,
            (min_pt[2] + max_pt[2]) * 0.5,
        ]
    } else {
        [0.0, 64.0, 0.0]
    };
    let (raw_spawn, spawn_yaw) = parse_spawn_point(&metadata.objects)
        .unwrap_or((fallback_pos, 0.0));
    let bot_spawns = entities.iter().filter_map(|ent| {
        let classname = ent.get("classname")?;
        if !classname.eq_ignore_ascii_case("info_player_deathmatch")
            && !classname.eq_ignore_ascii_case("info_player_start") { return None; }
        let position = ent.get("origin").and_then(parse_vec3)?;
        let angle = ent.get("angle").and_then(|a| a.parse::<f32>().ok())
            .filter(|a| a.is_finite()).unwrap_or(0.0);
        Some((position, angle))
    }).collect();
    let team_spawns: [Vec<([f32; 3], f32)>; 2] = std::array::from_fn(|team| {
        let wanted = format!("info_player_team{}", team + 1);
        entities.iter().filter_map(|ent| {
            if !ent.get("classname")?.eq_ignore_ascii_case(&wanted) { return None; }
            let position = ent.get("origin").and_then(parse_vec3)?;
            let yaw = ent.get("angle").and_then(|a| a.parse::<f32>().ok())
                .filter(|a| a.is_finite()).unwrap_or(0.0);
            Some((position, yaw))
        }).collect()
    });
    let flag_ent = |name: &str| entities.iter().find_map(|ent| {
        if !ent.get("classname")?.eq_ignore_ascii_case(name) { return None; }
        let origin = ent.get("origin").and_then(parse_vec3)?;
        let spawnflags = ent.get("spawnflags").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        Some((origin, spawnflags))
    });
    let blue_flag_ent = flag_ent("team_CTF_blueflag");
    let red_flag_ent = flag_ent("team_CTF_redflag");
    let ctf_bases = blue_flag_ent.zip(red_flag_ent).map(|((b, _), (r, _))| [b, r]);
    let ctf_base_spawnflags = blue_flag_ent.zip(red_flag_ent).map(|((_, bs), (_, rs))| [bs, rs]);
    let dom_points: Vec<DominationPoint> = entities.iter().filter_map(|ent| {
        if !ent.get("classname")?.eq_ignore_ascii_case("team_cpoint") { return None; }
        let origin = ent.get("origin").and_then(parse_vec3)?;
        Some(DominationPoint { origin, owner_team: 0, score_timer: 0.0 })
    }).take(16).collect();
    let (jumppads, teleports, hurts) = parse_map_triggers(&metadata.objects, &metadata.submodels);
    let gravity_triggers = parse_gravity_triggers(&metadata.objects, &metadata.submodels);
    let gravity_controls = parse_gravity_controls(&metadata.objects, &metadata.submodels, &gravity_triggers);

    let mut pickup_models: Vec<LoadedPickupModel> = Vec::new();
    let mut pickup_model_cache: HashMap<&'static str, usize> = HashMap::new();
    let mut pickups: Vec<PickupItem> = Vec::new();
    if let Some(d) = data_dir {
        let obj_text = String::from_utf8_lossy(&metadata.objects);
        for ent in parse_entities(&obj_text) {
            let Some(classname) = ent.get("classname") else {
                continue;
            };
            let Some((smd_rel, kind)) = pickup_spec_for_classname(classname) else {
                continue;
            };
            let Some(origin) = ent.get("origin").and_then(parse_vec3) else {
                continue;
            };
            let yaw = ent
                .get("angle")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            let model_index = if let Some(&idx) = pickup_model_cache.get(smd_rel) {
                idx
            } else {
                let parts: Vec<&str> = std::iter::once("models")
                    .chain(smd_rel.split('/'))
                    .collect();
                let Some(smd_path) = find_relative_file_ci(d, &parts) else {
                    continue;
                };
                let Ok(smd_bytes) = std::fs::read(&smd_path) else {
                    continue;
                };
                let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes) else {
                    continue;
                };
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .map(|tex_name| {
                        let key = tex_name.to_ascii_lowercase();
                        if let Some(&cached) = texture_cache.get(&key) {
                            cached
                        } else {
                            let id = upload_texture(&tex_name).unwrap_or(0);
                            if id != 0 {
                                owned_textures.push(id);
                            }
                            texture_cache.insert(key, id);
                            id
                        }
                    })
                    .unwrap_or(0);
                let idx = pickup_models.len();
                // Level SMD vertices are bone-local: health25 and shotgun use
                // different Joint1 bases. Pose once before the world-Z spin.
                mesh.prepare_rigid_player_preview();
                pickup_models.push(LoadedPickupModel {
                    mesh,
                    texture_id: tex_id,
                });
                pickup_model_cache.insert(smd_rel, idx);
                idx
            };
            pickups.push(PickupItem {
                origin,
                yaw,
                kind,
                model_index,
                respawn_timer: 0.0,
                despawn_timer: None,
                drop_to_floor: ent.get("spawnflags").and_then(|v| v.parse::<u32>().ok())
                    .is_none_or(|flags| flags & 0x1000 == 0),
            });
        }
    }

    let mut torch_model: Option<LoadedPickupModel> = None;
    let mut torches: Vec<([f32; 3], f32, f32)> = Vec::new();
    if let Some(d) = data_dir {
        let obj_text = String::from_utf8_lossy(&metadata.objects);
        let orient_table: Vec<OrientBasis> = scripts
            .as_ref()
            .and_then(|s| s.get("Orients"))
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        let burn_spec = scripts
            .as_ref()
            .and_then(|s| s.get("BurnSpriteN01"))
            .and_then(|t| parse_poly_blend_spec(t, &orient_table));
        let mut burn_frames: Option<Vec<u32>> = None;

        for ent in parse_entities(&obj_text) {
            let Some(classname) = ent.get("classname") else { continue; };
            if !classname.eq_ignore_ascii_case("light_torch") { continue; }
            let Some(mut origin) = ent.get("origin").and_then(parse_vec3) else { continue; };
            let mut pitch = 0.0f32;
            let mut yaw = ent
                .get("angle")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            let spawnflags = ent
                .get("spawnflags")
                .and_then(|v| v.trim().parse::<u32>().ok())
                .unwrap_or(0);
            if (spawnflags & 0x1000) == 0 {
                // OrientDecorTorchToWall (ShineEng 0x10110ff0): trace 8 horizontal/vertical dirs for nearest wall.
                let dirs = [
                    [64.0f32, 0.0, 0.0],
                    [-64.0, 0.0, 0.0],
                    [0.0, 64.0, 0.0],
                    [0.0, -64.0, 0.0],
                    [45.0, 45.0, 0.0],
                    [-45.0, 45.0, 0.0],
                    [45.0, -45.0, 0.0],
                    [-45.0, -45.0, 0.0],
                ];
                let mut best_dist = 1000.0f32;
                let mut best_hit: Option<([f32; 3], [f32; 3])> = None;
                for dir in dirs {
                    let end = [origin[0] + dir[0], origin[1] + dir[1], origin[2] + dir[2]];
                    if let Ok(tr) = collision.trace_world_brushes(origin, end, [0.0; 3], [0.0; 3], first_node, CONTENTS_SOLID_MASK)
                        && tr.fraction < 1.0
                    {
                        let d = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt() * tr.fraction;
                        if d < best_dist {
                            best_dist = d;
                            let hit_pos = [
                                origin[0] + dir[0] * tr.fraction,
                                origin[1] + dir[1] * tr.fraction,
                                origin[2] + dir[2] * tr.fraction,
                            ];
                            best_hit = Some((hit_pos, tr.normal));
                        }
                    }
                }
                if let Some((hit_pos, normal)) = best_hit {
                    origin = hit_pos;
                    yaw = (normal[1].atan2(normal[0]).to_degrees() + 180.0).rem_euclid(360.0);
                    if (spawnflags & 0x2000) != 0 {
                        let horiz = (normal[0] * normal[0] + normal[1] * normal[1]).sqrt();
                        pitch = (-normal[2]).atan2(horiz).to_degrees();
                    }
                }
            }
            if torch_model.is_none()
                && let Some(smd_path) = find_relative_file_ci(d, &["models", "decor", "torch.smd"])
                && let Ok(smd_bytes) = std::fs::read(&smd_path)
                && let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes)
            {
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .map(|tex_name| {
                        let key = tex_name.to_ascii_lowercase();
                        if let Some(&cached) = texture_cache.get(&key) {
                            cached
                        } else {
                            let id = upload_texture(&tex_name).unwrap_or(0);
                            if id != 0 { owned_textures.push(id); }
                            texture_cache.insert(key, id);
                            id
                        }
                    })
                    .unwrap_or(0);
                mesh.prepare_rigid_player_preview();
                torch_model = Some(LoadedPickupModel { mesh, texture_id: tex_id });
            }
            torches.push((origin, pitch, yaw));
            target_speakers.push(TargetSpeaker {
                origin,
                noises: vec!["ambient/torch.wav".to_string()],
                volume: 0.5,
                attenuation: 1.0,
                tradius: 0.0,
                randomwait: 0.0,
                spawnflags: 1,
                next_play_time: 0.0,
                last_index: None,
                rng: 1,
                pvs_gated: true,
            });
            if let Some(ref spec) = burn_spec {
                let frames = burn_frames.get_or_insert_with(|| {
                    spec.frames
                        .iter()
                        .map(|name| {
                            let key = name.to_ascii_lowercase();
                            if let Some(&cached) = texture_cache.get(&key) {
                                cached
                            } else {
                                let id = upload_texture(name).unwrap_or(0);
                                if id != 0 { owned_textures.push(id); }
                                texture_cache.insert(key, id);
                                id
                            }
                        })
                        .collect()
                });
                if frames.iter().any(|&id| id != 0) {
                    poly_blends.push(PolyBlendInstance {
                        origin,
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: 0.0,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                    });
                }
            }
        }
    }

    let mut impact_anims = ImpactAnimSet::default();
    if let Some(scripts) = scripts.as_ref() {
        let orient_table: Vec<OrientBasis> = scripts
            .get("Orients")
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        let mut load_anim = |name: &str| -> Option<(PolyBlendSpec, Vec<u32>)> {
            let tokens = scripts.get(name)?;
            let spec = parse_poly_blend_spec(tokens, &orient_table)?;
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|f| {
                    let key = f.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(f).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .collect();
            frames.iter().any(|&id| id != 0).then_some((spec, frames))
        };
        for name in ["Explode0", "Explode1", "Explode2", "Explode3", "Explode4", "Explode5", "Explode6"] {
            if let Some(v) = load_anim(name) { impact_anims.explode.push(v); }
        }
        for name in ["PlasmaExp0", "PlasmaExp1", "PlasmaExp2", "PlasmaExp3"] {
            if let Some(v) = load_anim(name) { impact_anims.plasma.push(v); }
        }
        for name in ["smokeGrey0", "smokeGrey1", "smokeGrey2"] {
            if let Some(v) = load_anim(name) { impact_anims.smoke.push(v); }
        }
        for name in ["polyBloodExplode1", "polyBloodExplode2", "polyBloodExplode3", "polyBloodExplode4", "polyBloodExplode5"] {
            if let Some(v) = load_anim(name) { impact_anims.blood.push(v); }
        }
        for name in ["polyOilExplode1", "polyOilExplode2", "polyOilExplode3", "polyOilExplode4", "polyOilExplode5"] {
            if let Some(v) = load_anim(name) { impact_anims.oil.push(v); }
        }
        impact_anims.beam_blaster = load_anim("polyBeamBlaster0");
        impact_anims.beam_mgun = load_anim("polyBeamMgun0");
        impact_anims.beam_sonic = load_anim("polyBeamSonic0");
        impact_anims.proj_blaster = load_anim("HBFly");
        impact_anims.proj_sonic = load_anim("SonicProjectile");
        impact_anims.hb_fly_trail = load_anim("HBfly_trail");
        for name in ["HBExp1", "HBExp2", "HBExpWave"] {
            if let Some(v) = load_anim(name) { impact_anims.hb_exp.push(v); }
        }
        for name in ["ExpN01", "partExplRocket0", "partExplRocketSpark0"] {
            if let Some(v) = load_anim(name) { impact_anims.rocket_exp.push(v); }
        }
        for name in ["partExplGrenFire0", "partExplGrenSmoke0", "partExplGrenSpark0"] {
            if let Some(v) = load_anim(name) { impact_anims.grenade_exp.push(v); }
        }
        impact_anims.sonic_cloud = load_anim("SonicCloud");
        impact_anims.sonic_preshot = load_anim("SonicPreShot");
        impact_anims.friend_sprite = load_anim("PlSprFriend");
        impact_anims.water_bubble = load_anim("waterBubble0");
        impact_anims.shock_wave = load_anim("ShockWave");
        impact_anims.tele_out = load_anim("tele_out");
        impact_anims.player_spawn = load_anim("player_spawn");
        impact_anims.screen_blood = load_anim("ScreenBlood0");
        for name in ["BloodTrail0", "BloodTrail1"] {
            if let Some(v) = load_anim(name) { impact_anims.blood_trail.push(v); }
        }
        impact_anims.pulser_ribbon = load_anim("PulserRibbon");
        drop(load_anim);
        if impact_anims.pulser_ribbon.is_none() {
            // `PulserRibbon` in `weapon_actions.ses` has no `ClientEffect` block, only `Layer '0'`.
            let tex_id = upload_texture(b"gfx/pulser_ribbon").unwrap_or(0);
            if tex_id != 0 {
                owned_textures.push(tex_id);
                texture_cache.insert(b"gfx/pulser_ribbon".to_vec(), tex_id);
                let spec = PolyBlendSpec {
                    is_anim: false,
                    width: 1.5,
                    height: 1.5,
                    is_beam: false,
                    orients: vec![OrientBasis::default()],
                    frames: vec![b"gfx/pulser_ribbon".to_vec()],
                    frame_seconds: 0.1,
                    loop_anim: false,
                    blend_src: 1,
                    blend_dst: 1,
                    tint: [1.0; 4],
                    no_depth_test: false,
                    rgb_decay: None,
                    alpha_decay: None,
                    cur_flare: None,
                };
                impact_anims.pulser_ribbon = Some((spec, vec![tex_id]));
            }
        }
        let mut load_spray = |name: &str| -> Option<(ParticleSprayConfig, u32)> {
            let tokens = scripts.get(name)?;
            let cfg = parse_particle_spray_config(tokens)?;
            let tex_id = if let Some(tex_name) = &cfg.texture_name {
                let key = tex_name.to_ascii_lowercase();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(tex_name).unwrap_or(0);
                    if id != 0 { owned_textures.push(id); }
                    texture_cache.insert(key, id);
                    id
                }
            } else {
                0
            };
            Some((cfg, tex_id))
        };
        for name in ["partExplRocket0", "partExplRocketSpark0"] {
            if let Some(s) = load_spray(name) { impact_anims.rocket_sprays.push(s); }
        }
        for name in ["partExplGrenFire0", "partExplGrenSmoke0", "partExplGrenSpark0"] {
            if let Some(s) = load_spray(name) { impact_anims.grenade_sprays.push(s); }
        }
        drop(load_spray);
        let mut load_mark = |name: &str| -> u32 {
            let Some(tokens) = scripts.get(name) else { return 0; };
            let Some(spec) = parse_poly_blend_spec(tokens, &orient_table) else { return 0; };
            let Some(first) = spec.frames.first() else { return 0; };
            let key = first.to_ascii_lowercase();
            if let Some(&cached) = texture_cache.get(&key) {
                cached
            } else {
                let id = upload_texture(first).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                texture_cache.insert(key, id);
                id
            }
        };
        impact_anims.mark_bullet = load_mark("S_bullet_mrk");
        impact_anims.mark_burn = load_mark("S_burn_med_mrk");
        impact_anims.mark_blood = load_mark("BloodMark0");
        impact_anims.mark_oil = load_mark("OilMark0");
        impact_anims.mark_hb = load_mark("HB_Mark");
        impact_anims.mark_shadow = load_mark("ShadowMark");
        impact_anims.mark_wake = load_mark("WakeMark");
    }

    let mut hand_models = std::array::from_fn(|_| None);
    if let Some(d) = data_dir {
        for (idx, wdef) in WEAPONS.iter().enumerate() {
            let parts: Vec<&str> = std::iter::once("models")
                .chain(wdef.hand_smd.split('/'))
                .collect();
            let Some(smd_path) = find_relative_file_ci(d, &parts) else {
                continue;
            };
            let Ok(smd_bytes) = std::fs::read(&smd_path) else {
                continue;
            };
            let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes) else {
                continue;
            };
            let Some((triangles, flash_triangles)) = held_weapon_triangles(&mesh, wdef.hand_smd) else {
                continue;
            };
            let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                .map(|tex_name| {
                    let key = tex_name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(&tex_name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .unwrap_or(0);
            // The hands/ meshes are player attachments. The camera has a
            // separate, articulated model under models/<weapon>/<weapon>.smd.
            let basename = wdef.hand_smd.rsplit('/').next().unwrap_or("").trim_end_matches(".smd");
            let filename = format!("{basename}.smd");
            let mut view_model = None;
            if let Some(mut view) = find_relative_file_ci(d, &["models", basename, &filename])
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())
                .filter(|model| model.skeleton.is_some())
            {
                if view.prepare_rigid_player_preview() {
                    let skeleton = view.skeleton.as_ref().unwrap();
                    let mut groups = Vec::new();
                    for (bone, &range) in skeleton.vertex_ranges.iter().enumerate() {
                        if range.1 == 0 { continue; }
                        let material = skeleton.bone_materials.get(bone).and_then(Option::as_deref)
                            .unwrap_or(&view.default_effector);
                        let texture = resolve_smd_texture_name(material, scripts.as_ref()).map(|name| {
                            let key = name.to_ascii_lowercase();
                            if let Some(&id) = texture_cache.get(&key) { return id; }
                            let id = upload_texture(&name).unwrap_or(0);
                            if id != 0 { owned_textures.push(id); }
                            texture_cache.insert(key, id);
                            id
                        }).unwrap_or(0);
                        let chrome_texture = std::str::from_utf8(material).ok()
                            .and_then(|name| scripts.as_ref()?.get(name))
                            .filter(|tokens| view_weapon_chrome_layer(tokens))
                            .map(|_| {
                                let key = b"env/chrome".to_vec();
                                if let Some(&id) = texture_cache.get(&key) { return id; }
                                let id = upload_texture(&key).unwrap_or(0);
                                if id != 0 { owned_textures.push(id); }
                                texture_cache.insert(key, id);
                                id
                            }).unwrap_or(0);
                        let mut vertices = Vec::new();
                        for &(face, uvs) in &view.faces {
                            if !crate::renderer::formats::smd::face_in_vertex_range(face, range) { continue; }
                            for (&index, &uv) in face.iter().zip(&uvs) {
                                if view.vertices.get(index as usize).is_some() && view.texcoords.get(uv as usize).is_some() {
                                    vertices.push((index, uv));
                                }
                            }
                        }
                        if !vertices.is_empty() { groups.push(ViewWeaponGroup { texture, chrome_texture, corners: vertices }); }
                    }
                    let animation_file = format!("{basename}.sma");
                    let script_file = format!("{basename}.sms");
                    let action = find_relative_file_ci(d, &["models", basename, &animation_file])
                        .and_then(|path| std::fs::read(path).ok())
                        .and_then(|bytes| crate::renderer::formats::sma::parse_actions(&bytes).ok())
                        .or_else(|| find_relative_file_ci(d, &["models", basename, &script_file])
                            .and_then(|path| std::fs::read_to_string(path).ok())
                            .and_then(|text| crate::renderer::formats::sms_animation::parse_player_actions(&text).ok()))
                        .and_then(|actions| actions.into_iter().next());
                    if !groups.is_empty() { view_model = Some(ViewWeaponModel { mesh: view, action, groups }); }
                }
            }
            let flash_bone_name: &[u8] = if wdef.hand_smd.to_ascii_lowercase().ends_with("machinegun.smd") {
                b"Joint3"
            } else {
                b"Joint2"
            };
            let flash_material = mesh.skeleton.as_ref().and_then(|skel| {
                let bidx = skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(flash_bone_name))?;
                skel.bone_materials.get(bidx).and_then(Option::as_deref)
            }).unwrap_or(&mesh.default_effector);
            let flash_texture_id = resolve_smd_texture_name(flash_material, scripts.as_ref())
                .map(|tex_name| {
                    let key = tex_name.to_ascii_lowercase();
                    if let Some(&cached) = texture_cache.get(&key) {
                        cached
                    } else {
                        let id = upload_texture(&tex_name).unwrap_or(0);
                        if id != 0 {
                            owned_textures.push(id);
                        }
                        texture_cache.insert(key, id);
                        id
                    }
                })
                .unwrap_or(0);
            let flash_blend = std::str::from_utf8(flash_material)
                .ok()
                .and_then(|name| scripts.as_ref()?.get(name))
                .and_then(|tokens| parse_ui_effector_body(tokens).ok())
                .filter(|eff| eff.blend_enabled)
                .map(|eff| (eff.blend_src, eff.blend_dst))
                .unwrap_or((GL_SRC_ALPHA, GL_ONE));
            hand_models[idx] = Some(HeldWeaponModel {
                triangles,
                flash_triangles,
                flash_texture_id,
                flash_blend,
                view: view_model,
                attachment: if mesh.prepare_rigid_player_preview() { Some(mesh) } else { None },
                texture_id: tex_id,
            });
        }
    }

    let display_name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| map_name.to_string());

    let patch_collision = world_patch_collision(&lit.geometry, &collision, first_node, &metadata.submodels);
    let mut load_simple_smd = |rel: &[&str]| -> Option<LoadedPickupModel> {
        let d = data_dir?;
        let smd_path = find_relative_file_ci(d, rel)?;
        let smd_bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let texture_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
            .map(|tex_name| {
                let key = tex_name.to_ascii_lowercase();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(&tex_name).unwrap_or(0);
                    if id != 0 {
                        owned_textures.push(id);
                    }
                    texture_cache.insert(key, id);
                    id
                }
            })
            .unwrap_or(0);
        Some(LoadedPickupModel { mesh, texture_id })
    };
    let debris_model = load_simple_smd(&["models", "grenadeDebris.smd"]);
    let gib_models = [
        "gib1.smd", "gib2.smd", "gib3.smd", "gib4.smd", "gib5.smd",
        "head.smd", "body.smd", "hand.smd", "leg.smd", "elbow.smd", "shoulder.smd",
    ]
    .iter()
    .filter_map(|name| load_simple_smd(&["models", "gibs", name]))
    .collect::<Vec<_>>();
    let cartridge_model = load_simple_smd(&["models", "cartridge.smd"]);
    let grenade_model = load_simple_smd(&["models", "level", "grenade.smd"]);
    let rocket_model = load_simple_smd(&["models", "level", "rocket.smd"]);

    let mut load_ctf_flag = |filename: &str, default_color: [f32; 4]| -> Option<LoadedFlagModel> {
        let d = data_dir?;
        let smd_path = find_relative_file_ci(d, &["models", "level", filename])?;
        let smd_bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let color = std::str::from_utf8(&mesh.default_effector).ok()
            .and_then(|eff| scripts.as_ref()?.get(eff))
            .and_then(|tokens| {
                // `EQU.ses` CTF_blueflag / CTF_redflag: `RGBGen 'Fixed' ( r g b )`
                let pos = tokens.windows(2).position(|w| w[0].eq_ignore_ascii_case("rgbgen") && w[1].eq_ignore_ascii_case("fixed"))?;
                if tokens.get(pos + 2)?.as_str() != "(" { return None; }
                let r: f32 = tokens.get(pos + 3)?.parse().ok()?;
                let g: f32 = tokens.get(pos + 4)?.parse().ok()?;
                let b: f32 = tokens.get(pos + 5)?.parse().ok()?;
                Some([r, g, b, 1.0])
            })
            .unwrap_or(default_color);
        let chrome_key = b"env/chrome".to_vec();
        let chrome_texture_id = if let Some(&cached) = texture_cache.get(&chrome_key) {
            cached
        } else {
            let id = upload_texture(b"env/chrome").unwrap_or(0);
            if id != 0 {
                owned_textures.push(id);
            }
            texture_cache.insert(chrome_key, id);
            id
        };
        Some(LoadedFlagModel {
            mesh,
            color,
            chrome_texture_id,
            chrome_alpha: 0.2,
        })
    };
    let ctf_flag_models = [
        load_ctf_flag("blueflag.smd", [0.0, 0.0, 1.0, 1.0]),
        load_ctf_flag("redflag.smd", [1.0, 0.0, 0.0, 1.0]),
    ];
    let dom_mark_models = [
        load_ctf_flag("whitemark.smd", [1.0, 1.0, 1.0, 1.0]),
        load_ctf_flag("bluemark.smd", [16.0 / 255.0, 16.0 / 255.0, 1.0, 1.0]),
        load_ctf_flag("redmark.smd", [1.0, 16.0 / 255.0, 16.0 / 255.0, 1.0]),
    ];

    let smoke_trail_texture = resolve_smd_texture_name(b"smtrail1_sp", scripts.as_ref())
        .map(|tex_name| {
            let key = tex_name.to_ascii_lowercase();
            if let Some(&cached) = texture_cache.get(&key) {
                cached
            } else {
                let id = upload_texture(&tex_name).unwrap_or(0);
                if id != 0 {
                    owned_textures.push(id);
                }
                texture_cache.insert(key, id);
                id
            }
        })
        .unwrap_or(0);

    let dlight_spot_texture = upload_dlight_spot_texture();
    if dlight_spot_texture != 0 {
        owned_textures.push(dlight_spot_texture);
    }

    let mut area_portals = AreaPortalGraph::from_leaves(&collision.leaves);
    for (_, lift) in &mut parsed_lifts {
        if lift.waypoints.is_empty() {
            let bmin = [lift.bounds_min[0] - 1.0, lift.bounds_min[1] - 1.0, lift.bounds_min[2] - 1.0];
            let bmax = [lift.bounds_max[0] + 1.0, lift.bounds_max[1] + 1.0, lift.bounds_max[2] + 1.0];
            lift.portal_areas = collect_box_areas(&collision, first_node, bmin, bmax);
            if lift.portal_open && let Some((a1, a2)) = lift.portal_areas {
                area_portals.set_portal(a1, a2, true);
            }
        }
    }
    for (_, rot) in &mut parsed_rotators {
        if rot.door_target_angle.is_some() {
            let bmin = [rot.bounds_min[0] - 1.0, rot.bounds_min[1] - 1.0, rot.bounds_min[2] - 1.0];
            let bmax = [rot.bounds_max[0] + 1.0, rot.bounds_max[1] + 1.0, rot.bounds_max[2] + 1.0];
            rot.portal_areas = collect_box_areas(&collision, first_node, bmin, bmax);
            if rot.portal_open && let Some((a1, a2)) = rot.portal_areas {
                area_portals.set_portal(a1, a2, true);
            }
        }
    }

    let mut map = LoadedMap {
        name: display_name,
        gravity: worldspawn_gravity(&entities),
        movement: MovementSettings::from_worldspawn(&entities),
        surface_count: surfaces.len(),
        surfaces,
        sky,
        owned_textures,
        purple_fire: purple_fire.map(std::cell::RefCell::new),
        blue_fire: blue_fire.map(std::cell::RefCell::new),
        red_fire: red_fire.map(std::cell::RefCell::new),
        spark_procedures: std::cell::RefCell::new(spark_procedures),
        water_procedures: std::cell::RefCell::new(water_procedures),
        lava: lava_procedure.map(std::cell::RefCell::new),
        collision,
        patch_collision,
        first_node,
        spawn_pos: raw_spawn,
        spawn_yaw,
        bot_spawns,
        team_spawns,
        spawn_cursors: std::array::from_fn(|_| std::cell::Cell::new(0)),
        ctf_bases,
        dom_points,
        dom_scores: [0, 0],
        bot_patrol_graph: Vec::new(),
        triangle_count,
        jumppads,
        teleports: Vec::new(),
        teleporter_sprays: std::cell::RefCell::new(teleporter_sprays),
        teleporter_effect_texture,
        particle_sprays: std::cell::RefCell::new(particle_sprays),
        poly_blends,
        sky_planets,
        sun_dir,
        sun_flare,
        sky_texture_infos: lit
            .geometry
            .texture_info
            .iter()
            .enumerate()
            .map(|(i, info)| (info.flags & 4) != 0 || sky_materials.get(i).copied().unwrap_or(false))
            .collect(),
        world_detail,
        impact_anims,
        map_effect_flares,
        break_spray,
        break_flashes: std::cell::RefCell::new(Vec::new()),
        break_seed: std::cell::Cell::new(0x9e37_79b9),
        last_break_sound: None,
        target_speakers,
        surface_materials,
        powerup_respawned: false,
        hurts,
        gravity_triggers,
        gravity_controls,
        lifts: parsed_lifts.into_iter().map(|(_, lift)| lift).collect(),
        rotators: parsed_rotators.into_iter().map(|(_, rotator)| rotator).collect(),
        rotator_time: 0.0,
        rotator_triggers,
        effect_triggers,
        trigger_relays,
        pending_triggers: Vec::new(),
        rotator_damage_cooldown: 0.0,
        rotator_one_shots: Vec::new(),
        area_portals,
        locked_pvs_pos: std::cell::Cell::new(None),
        sonic_preshot_start: std::cell::Cell::new(None),
        light_styles,
        base_lightmaps,
        lightmap_ids,
        no_mipmaps_textures,
        style_atlases,
        lightmap_style_refs,
        lightmaps_dirty: std::cell::Cell::new(false),
        last_light_styles_opt: std::cell::Cell::new(true),
        breakables,
        debris_model,
        gib_models,
        cartridge_model,
        grenade_model,
        rocket_model,
        debris_fragments: std::cell::RefCell::new(Vec::new()),
        pending_brass_sounds: std::cell::RefCell::new(Vec::new()),
        world_effects: std::cell::RefCell::new(Vec::new()),
        curved_effects: std::cell::RefCell::new(Vec::new()),
        screen_blood_until: std::cell::Cell::new(0.0),
        smoke_trail_texture,
        dlight_spot_texture,
        smoke_puffs: std::cell::RefCell::new(Vec::new()),
        last_flare_time: std::cell::Cell::new(0.0),
        pickup_models,
        pickups,
        torch_model,
        torches,
        trees,
        ctf_flag_models,
        dom_mark_models,
        hand_models,
        local_player_model: None,
        bot_models: Vec::new(),
        bots: Vec::new(),
        visibility,
        light_grid,
        surface_marks: std::cell::RefCell::new(Vec::new()),
        last_time: std::cell::Cell::new(0.0),
    };
    for pickup in &mut map.pickups {
        if !pickup.drop_to_floor { continue; }
        let mesh = &map.pickup_models[pickup.model_index].mesh;
        let (mut min, mut max) = mesh.render_bounds();
        let padding = match pickup.kind {
            PickupKind::Health { .. } | PickupKind::Ammo { .. } => [10.0, 10.0, 0.0],
            _ => [16.0; 3],
        };
        for axis in 0..3 {
            min[axis] -= padding[axis];
            max[axis] += padding[axis];
        }
        if matches!(pickup.kind, PickupKind::Ammo { .. }) { max[2] = 16.0; }
        pickup.origin = drop_pickup_to_world(&map.collision, map.first_node, pickup.origin, min, max);
    }
    if let (Some(mut bases), Some(flags)) = (map.ctf_bases, ctf_base_spawnflags) {
        for i in 0..2 {
            // `CEntity::ItemDropToWorld` (0x100646a0) drops `CSFlagObject` bounds [-16..16]^3
            // 2000 units down via `ServerTraceBoxWorldAndObjects` unless spawnflag 0x1000 is set.
            if (flags[i] & 0x1000) == 0 {
                if let Ok(hit) = map.trace_world_box(
                    bases[i],
                    [bases[i][0], bases[i][1], bases[i][2] - 2000.0],
                    [-16.0; 3],
                    [16.0; 3],
                ) {
                    if !hit.start_solid && hit.fraction < 1.0 {
                        bases[i][2] -= 2000.0 * hit.fraction;
                    }
                }
            }
        }
        map.ctf_bases = Some(bases);
    }
    map.spawn_pos = map.resolve_spawn_feet(raw_spawn);
    map.bot_spawns = map.bot_spawns.iter().map(|&(p, yaw)| (map.resolve_spawn_feet(p), yaw)).collect();
    map.team_spawns = std::array::from_fn(|team| map.team_spawns[team].iter()
        .map(|&(p, yaw)| (map.resolve_spawn_feet(p), yaw)).collect());
    map.teleports = teleports
        .into_iter()
        .map(|mut tp| {
            tp.dest_origin = map.resolve_spawn_feet(tp.dest_origin);
            tp
        })
        .collect();
    Ok(map)
}

fn collect_stencil_silhouette_edges(
    vertices: &[[f32; 3]],
    faces: &[([u16; 3], [u16; 3])],
    local_ldir: [f32; 3],
) -> Vec<([f32; 3], [f32; 3])> {
    let mut front_edges: std::collections::HashSet<(u16, u16)> = std::collections::HashSet::with_capacity(faces.len() * 2);
    let mut ordered_front_edges: Vec<(u16, u16)> = Vec::with_capacity(faces.len() * 2);
    for (verts, _) in faces {
        let p0 = vertices[verts[0] as usize];
        let p1 = vertices[verts[1] as usize];
        let p2 = vertices[verts[2] as usize];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let nx = e1[1] * e2[2] - e1[2] * e2[1];
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        let nz = e1[0] * e2[1] - e1[1] * e2[0];
        if nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2] > 0.0 {
            let tri_edges = [(verts[0], verts[1]), (verts[1], verts[2]), (verts[2], verts[0])];
            for edge in tri_edges {
                front_edges.insert(edge);
                ordered_front_edges.push(edge);
            }
        }
    }
    ordered_front_edges
        .into_iter()
        .filter(|&(a, b)| !front_edges.contains(&(b, a)))
        .map(|(a, b)| (vertices[a as usize], vertices[b as usize]))
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    pub lightmaps: bool,
    pub full_bright: bool,
    pub sky_texture: bool,
    pub sky_rend_type: bool,
    pub sky_color: [f32; 3],
    pub sky_always: bool,
    pub lens_flares: bool,
    pub coronas: bool,
    pub corona_fade: f32,
    pub z_near: f32,
    pub z_far: f32,
    pub light_styles: bool,
    pub tex_procedures: bool,
    pub no_bind_textures: bool,
    pub show_lines: bool,
    pub show_normals: bool,
    pub no_vis: bool,
    pub lock_pvs: bool,
    pub mesh_model_lod_bias: f32,
    pub no_mesh_model: bool,
    pub no_cull: bool,
    pub draw_world: bool,
    pub no_draw: bool,
    pub wave_scale: f32,
    pub detail_textures: bool,
    pub detail_distance: f32,
    pub detail_scale: f32,
    pub detail_nums: u32,
    pub portals: bool,
    pub portals_recursive: bool,
    pub trees: bool,
    pub show_fog: bool,
    pub fog_quality_high: bool,
    pub two_part_fog: bool,
    pub dynamic_lights: bool,
    pub smooth_dlights: bool,
    pub model_lighting: bool,
    pub ambient_light_scale: f32,
    pub direct_light_scale: f32,
    pub particles: bool,
    pub show_blood: bool,
    pub show_weapon: bool,
    pub bullet_marks: bool,
    pub simple_items: bool,
    pub brass_trail: bool,
    pub water_splashes: bool,
    pub show_shadows: bool,
    pub enhanced_shadows: bool,
    pub bump_mapping: bool,
    pub compressed_textures: bool,
    pub hw_lights: bool,
    pub smoke_trails: bool,
    pub player_powerup_bits: u32,
    pub team_game: bool,
    pub domination_active: bool,
    pub damage_roll_deg: f32,
    pub view_bob_pitch_roll_up: [f32; 3],
    pub view_run_pitch_roll: [f32; 2],
    pub third_person_player: Option<([f32; 3], f32, [f32; 3], usize)>,
    pub third_person_player_death: Option<(f32, usize, bool)>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            lightmaps: true,
            full_bright: false,
            sky_texture: true,
            sky_rend_type: true,
            sky_color: [0.0, 0.0, 0.0],
            sky_always: false,
            lens_flares: true,
            coronas: true,
            corona_fade: 8.0,
            z_near: 4.0,
            z_far: 8192.0,
            light_styles: true,
            tex_procedures: true,
            no_bind_textures: false,
            show_lines: false,
            show_normals: false,
            no_vis: false,
            lock_pvs: false,
            mesh_model_lod_bias: 250.0,
            no_mesh_model: false,
            no_cull: false,
            draw_world: true,
            no_draw: false,
            wave_scale: 1.0,
            detail_textures: true,
            detail_distance: 200.0,
            detail_scale: 8.0,
            detail_nums: 2,
            portals: true,
            portals_recursive: false,
            trees: true,
            show_fog: true,
            fog_quality_high: false,
            two_part_fog: false,
            dynamic_lights: true,
            smooth_dlights: false,
            model_lighting: true,
            ambient_light_scale: 0.5,
            direct_light_scale: 1.0,
            particles: true,
            show_blood: true,
            show_weapon: true,
            bullet_marks: true,
            simple_items: false,
            brass_trail: true,
            water_splashes: true,
            show_shadows: true,
            enhanced_shadows: false,
            bump_mapping: false,
            compressed_textures: false,
            hw_lights: false,
            smoke_trails: false,
            player_powerup_bits: 0,
            team_game: false,
            domination_active: false,
            damage_roll_deg: 0.0,
            view_bob_pitch_roll_up: [0.0, 0.0, 0.0],
            view_run_pitch_roll: [0.0, 0.0],
            third_person_player: None,
            third_person_player_death: None,
        }
    }
}

impl LoadedMap {
    pub(crate) fn view_weapon_frame_time(&self, weapon: usize) -> f32 {
        self.hand_models.get(weapon).and_then(Option::as_ref)
            .and_then(|hand| hand.view.as_ref())
            .and_then(|view| view.action.as_ref())
            .and_then(|action| action.frame_time)
            .filter(|time| time.is_finite() && *time > 0.0)
            .unwrap_or(0.033)
    }
    /// Change the filtering of textures owned by this map, without affecting UI textures.
    pub fn set_texture_filter(&self, linear: bool) {
        self.set_texture_filter_options(linear, false, false, false);
    }

    /// Apply texture filtering, mipmap mode, and anisotropic filtering to map-owned textures,
    /// matching OG `SetTextureFilterByName` (`0x200805e0`).
    pub fn set_texture_filter_options(
        &self,
        linear: bool,
        mip_mapping: bool,
        trilinear: bool,
        anisotropic: bool,
    ) {
        const GL_NEAREST: c_int = 0x2600;
        const GL_NEAREST_MIPMAP_NEAREST: c_int = 0x2700;
        const GL_LINEAR_MIPMAP_NEAREST: c_int = 0x2701;
        const GL_LINEAR_MIPMAP_LINEAR: c_int = 0x2703;
        const GL_TEXTURE_MAX_ANISOTROPY_EXT: u32 = 0x84FE;
        let min_filter = if mip_mapping {
            if trilinear {
                GL_LINEAR_MIPMAP_LINEAR
            } else if linear {
                GL_LINEAR_MIPMAP_NEAREST
            } else {
                GL_NEAREST_MIPMAP_NEAREST
            }
        } else if linear {
            GL_LINEAR
        } else {
            GL_NEAREST
        };
        let mag_filter = if linear || trilinear { GL_LINEAR } else { GL_NEAREST };
        let aniso = if anisotropic { 2.0f32 } else { 1.0f32 };
        let supports_aniso = unsafe {
            let ext_ptr = glGetString(0x1F03); // GL_EXTENSIONS
            !ext_ptr.is_null()
                && std::ffi::CStr::from_ptr(ext_ptr.cast())
                    .to_string_lossy()
                    .split_whitespace()
                    .any(|e| e == "GL_EXT_texture_filter_anisotropic")
        };
        let lava_id = self.lava.as_ref().map(|c| c.borrow().0);
        let purple_id = self.purple_fire.as_ref().map(|c| c.borrow().0);
        let blue_id = self.blue_fire.as_ref().map(|c| c.borrow().0);
        let red_id = self.red_fire.as_ref().map(|c| c.borrow().0);
        let sparks = self.spark_procedures.borrow();
        let waters = self.water_procedures.borrow();
        unsafe {
            for &id in &self.owned_textures {
                if self.lightmap_ids.contains(&id) {
                    continue;
                }
                let is_procedural = lava_id == Some(id)
                    || purple_id == Some(id)
                    || blue_id == Some(id)
                    || red_id == Some(id)
                    || sparks.iter().any(|(pid, _)| *pid == id)
                    || waters.iter().any(|(pid, _)| *pid == id)
                    || self.no_mipmaps_textures.contains(&id);
                glBindTexture(GL_TEXTURE_2D, id);
                let effective_min = if is_procedural {
                    mag_filter
                } else {
                    #[cfg(not(target_os = "emscripten"))]
                    let has_mips = {
                        let mut mip1_w: c_int = 0;
                        glGetTexLevelParameteriv(GL_TEXTURE_2D, 1, 0x1000, &mut mip1_w);
                        mip1_w > 0
                    };
                    #[cfg(target_os = "emscripten")]
                    let has_mips = true;
                    if has_mips { min_filter } else { mag_filter }
                };
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, effective_min);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, mag_filter);
                if supports_aniso {
                    glTexParameterf(GL_TEXTURE_2D, GL_TEXTURE_MAX_ANISOTROPY_EXT, aniso);
                }
            }
        }
    }

    /// Rebuild curved Bezier patch meshes when `world_detail` (`0`=High, `1`=Medium, `2`=Low) changes.
    pub fn set_world_detail(&mut self, world_detail: u8) {
        if self.world_detail == world_detail {
            return;
        }
        self.world_detail = world_detail;
        let threshold = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_subdivisions(world_detail);
        for surf in &mut self.surfaces {
            let Some(src) = &mut surf.patch_source else {
                continue;
            };
            if let Ok(mesh) = crate::renderer::formats::slv_geometry::Geometry::tessellate_patch_grid_adaptive(
                src.width,
                src.height,
                &src.control,
                threshold,
            ) {
                src.grid_width = mesh.grid_width;
                src.grid_height = mesh.grid_height;
                src.row_lod_errors = mesh.row_lod_errors;
                src.col_lod_errors = mesh.col_lod_errors;
                surf.vertices = mesh.vertices;
                surf.indices = mesh.indices;
            }
        }
    }

    /// Native preview assumes the local player is blue (team 1).
    pub fn select_blue_team_spawn(&mut self) {
        if let Some(&(position, yaw)) = self.team_spawns[0].first() {
            self.spawn_pos = position;
            self.spawn_yaw = yaw;
        }
    }

    fn choose_spawn(&self, team_game: bool, team: Option<&[u8]>, occupied: &[[f32; 3]]) -> ([f32; 3], f32) {
        let team_index = if team_game {
            match team { Some(b"1") => Some(0), Some(b"2") => Some(1), _ => None }
        } else { None };
        let (points, cursor) = match team_index {
            Some(i) if !self.team_spawns[i].is_empty() => (&self.team_spawns[i], &self.spawn_cursors[i + 1]),
            _ => (&self.bot_spawns, &self.spawn_cursors[0]),
        };
        if points.is_empty() { return (self.spawn_pos, self.spawn_yaw); }
        let start = cursor.get() % points.len();
        let index = (0..points.len()).map(|offset| (start + offset) % points.len())
            .find(|&i| occupied.iter().all(|other| {
                (0..3).map(|axis| (points[i].0[axis] - other[axis]).powi(2)).sum::<f32>() > 32.0 * 32.0
            })).unwrap_or(start);
        cursor.set((index + 1) % points.len());
        points[index]
    }

    pub fn select_player_respawn(&self, team_game: bool) -> ([f32; 3], f32) {
        let occupied: Vec<_> = self.bots.iter().filter(|bot| bot.health > 0).map(|bot| bot.feet).collect();
        self.choose_spawn(team_game, Some(b"1"), &occupied)
    }
    /// Keep moving-brush collision in the same scene-clock pose as rendering.
    pub fn set_rotator_time(&mut self, time: f32) {
        if time.is_finite() && time >= 0.0 { self.rotator_time = time; }
    }

    /// Approximate player touch dispatch and moving-brush contact. Returns
    /// damage for an unresolved push, rate-limited independently of hazards.
    pub fn step_rotators(&mut self, feet: &mut [f32; 3], dt: f32) -> i32 {
        if !dt.is_finite() || dt <= 0.0 { return 0; }
        update_gravity_controls(&mut self.gravity_controls, &mut self.gravity_triggers, *feet);
        self.rotator_damage_cooldown = (self.rotator_damage_cooldown - dt).max(0.0);
        for trigger in &mut self.rotator_triggers {
            let inside = (0..2).all(|i| feet[i] + PLAYER_RADIUS >= trigger.bounds_min[i]
                && feet[i] - PLAYER_RADIUS <= trigger.bounds_max[i])
                && feet[2] + PLAYER_HEIGHT >= trigger.bounds_min[2]
                && feet[2] <= trigger.bounds_max[2];
            if inside && !trigger.inside {
                for &index in &trigger.targets {
                    if let Some(rot) = self.rotators.get_mut(index) {
                        rot.toggle(self.rotator_time);
                        let event_sound = if rot.active {
                            rot.sounds.sound_start.as_ref()
                        } else {
                            rot.sounds.sound_stop.as_ref()
                        };
                        if let Some(path) = event_sound {
                            self.rotator_one_shots.push((path.clone(), rot.origin));
                        }
                    }
                }
            }
            trigger.inside = inside;
        }
        let now = self.rotator_time;
        let mut to_fire: Vec<String> = Vec::new();
        self.pending_triggers.retain(|pending| {
            if now >= pending.fire_time {
                to_fire.push(pending.target.clone());
                false
            } else {
                true
            }
        });
        for trigger in &mut self.effect_triggers {
            let inside = (0..2).all(|i| {
                feet[i] + PLAYER_RADIUS >= trigger.bounds_min[i]
                    && feet[i] - PLAYER_RADIUS <= trigger.bounds_max[i]
            }) && feet[2] + PLAYER_HEIGHT >= trigger.bounds_min[2]
                && feet[2] <= trigger.bounds_max[2];
            if inside && !trigger.inside && (!trigger.once || !trigger.fired) && now >= trigger.next_fire_time {
                trigger.fired = true;
                if trigger.wait > 0.0 {
                    trigger.next_fire_time = now + trigger.wait;
                }
                if trigger.delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target: trigger.target.clone(),
                        fire_time: now + trigger.delay,
                    });
                } else {
                    to_fire.push(trigger.target.clone());
                }
            }
            trigger.inside = inside;
        }
        for target in to_fire {
            self.trigger_targets(&target);
        }
        for rot in &mut self.rotators {
            let Some(target_angle) = rot.door_target_angle else { continue; };
            let trigger = rot.door_automatic && (
                (feet[0] + PLAYER_RADIUS >= rot.trigger_min[0]
                    && feet[0] - PLAYER_RADIUS <= rot.trigger_max[0]
                    && feet[1] + PLAYER_RADIUS >= rot.trigger_min[1]
                    && feet[1] - PLAYER_RADIUS <= rot.trigger_max[1]
                    && feet[2] <= rot.trigger_max[2]
                    && feet[2] + PLAYER_HEIGHT >= rot.trigger_min[2])
                || self.bots.iter().any(|b| {
                    b.health > 0
                        && b.feet[0] + PLAYER_RADIUS >= rot.trigger_min[0]
                        && b.feet[0] - PLAYER_RADIUS <= rot.trigger_max[0]
                        && b.feet[1] + PLAYER_RADIUS >= rot.trigger_min[1]
                        && b.feet[1] - PLAYER_RADIUS <= rot.trigger_max[1]
                        && b.feet[2] <= rot.trigger_max[2]
                        && b.feet[2] + PLAYER_HEIGHT >= rot.trigger_min[2]
                })
            );
            let prev_phase = rot.door_phase;
            match rot.door_phase {
                LiftPhase::Bottom if trigger => rot.door_phase = LiftPhase::Up,
                LiftPhase::Down if trigger && rot.door_automatic => rot.door_phase = LiftPhase::Up,
                LiftPhase::Waiting(_) if trigger && rot.door_automatic => rot.door_phase = LiftPhase::Waiting(rot.door_wait),
                LiftPhase::Waiting(t) if t <= dt => rot.door_phase = LiftPhase::Down,
                LiftPhase::Waiting(t) => rot.door_phase = LiftPhase::Waiting(t - dt),
                _ => {}
            }
            match rot.door_phase {
                LiftPhase::Up => {
                    rot.door_angle = (rot.door_angle + rot.speed * dt).min(target_angle);
                    if rot.door_angle >= target_angle {
                        rot.door_phase = LiftPhase::Waiting(rot.door_wait);
                    }
                }
                LiftPhase::Down if !matches!(prev_phase, LiftPhase::Waiting(_)) => {
                    rot.door_angle = (rot.door_angle - rot.speed * dt).max(0.0);
                    if rot.door_angle <= 0.0 {
                        rot.door_phase = LiftPhase::Bottom;
                    }
                }
                _ => {}
            }
            rot.active = matches!(rot.door_phase, LiftPhase::Up | LiftPhase::Down);
            let door_open = match rot.door_phase {
                LiftPhase::Bottom => rot.starts_on,
                _ => true,
            };
            if door_open != rot.portal_open {
                rot.portal_open = door_open;
                if let Some((a1, a2)) = rot.portal_areas {
                    self.area_portals.set_portal(a1, a2, door_open);
                }
            }
            if rot.door_phase != prev_phase {
                let sound = match rot.door_phase {
                    LiftPhase::Up | LiftPhase::Down => rot.sounds.sound_start.as_ref(),
                    LiftPhase::Waiting(_) | LiftPhase::Bottom => rot.sounds.sound_stop.as_ref(),
                };
                if let Some(path) = sound {
                    self.rotator_one_shots.push((path.clone(), rot.origin));
                }
            }
        }
        let time = self.rotator_time;
        for (rot_index, rot) in self.rotators.iter().enumerate() {
            if !rot.active { continue; }
            let min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2] + 1.0];
            let max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT - 1.0];
            if rotator_box_contents(&self.collision, rot, min, max, time) & CONTENTS_SOLID_MASK == 0 { continue; }
            let previous = (time - dt).max(rot.changed_at);
            let center = [feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5];
            let moved = rot.transform_point(rot.local_point(center, previous), time);
            let delta: [f32; 3] = std::array::from_fn(|i| moved[i] - center[i]);
            let length = delta.iter().map(|x| x*x).sum::<f32>().sqrt();
            if length > 0.0001 {
                let direction = delta.map(|v| v / length);
                // Search along the direction of surface motion without moving
                // through a wall; conservative brush boxes can require slack.
                for step in 1..=64 {
                    let distance = step as f32 * 0.5;
                    let candidate = std::array::from_fn(|i| feet[i] + direction[i] * distance);
                    if self.box_contents_except_rotator(candidate, PLAYER_RADIUS, PLAYER_HEIGHT, Some(rot_index))
                        & CONTENTS_SOLID_MASK != 0 { break; }
                    if !self.box_solid(candidate, PLAYER_RADIUS, PLAYER_HEIGHT) {
                        *feet = candidate;
                        break;
                    }
                }
            }
            if self.box_solid(*feet, PLAYER_RADIUS, PLAYER_HEIGHT) && self.rotator_damage_cooldown <= 0.0 {
                self.rotator_damage_cooldown = 0.5;
                return rot.damage;
            }
        }
        0
    }
}

fn load_player_model_for_team<F>(
    data: &Path,
    model: &[u8],
    team_game: bool,
    team: Option<&[u8]>,
    scripts: Option<&EffectorScriptIndex>,
    upload_texture: &mut F,
) -> Option<(LoadedBotModel, u32)>
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    let safe_name = !model.is_empty() && model.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if !safe_name {
        return None;
    }
    let filename = format!("{}.smd", String::from_utf8_lossy(model));
    let mut mesh = find_relative_file_ci(data, &["models", "players", &filename])
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())?;
    mesh.prepare_rigid_player_preview();
    let weapon_bone = mesh.skeleton.as_ref()
        .and_then(|s| player_weapon_bone(data, model, &s.bone_names));
    let actions = player_animation_actions(data, model);
    let texture_id = player_team_texture_name(&mesh.default_effector, team_game, team, scripts)
        .and_then(|name| upload_texture(&name))
        .filter(|&id| id != 0)
        .or_else(|| resolve_smd_texture_name(&mesh.default_effector, scripts)
            .and_then(|name| upload_texture(&name)))
        .unwrap_or(0);
    Some((LoadedBotModel { model: LoadedPickupModel { mesh, texture_id }, actions, weapon_bone }, texture_id))
}

impl LoadedMap {
    /// Load the local player's selected model (`baster`, `lr300`, etc.) and team skin
    /// for third-person rendering (`ClientInitPlayerAppearanceAndTeamSkin` `0x100ed090`).
    pub fn load_local_player_model<F>(
        &mut self,
        data: &Path,
        model: &[u8],
        team_game: bool,
        team: Option<&[u8]>,
        mut upload_texture: F,
    ) -> bool
    where
        F: FnMut(&[u8]) -> Option<u32>,
    {
        let scripts = EffectorScriptIndex::scan_directory(data).ok();
        let Some((loaded_model, texture_id)) = load_player_model_for_team(
            data,
            model,
            team_game,
            team,
            scripts.as_ref(),
            &mut upload_texture,
        ) else {
            self.local_player_model = None;
            return false;
        };
        if texture_id != 0 {
            self.owned_textures.push(texture_id);
        }
        self.local_player_model = Some(loaded_model);
        true
    }

    /// Load roster-selected models and logic. Behavior is approximate and does
    /// not implement the original bot instruction interpreter.
    pub fn spawn_bot_previews<F>(
        &mut self,
        data: &Path,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        mut upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        self.bots.clear();
        self.bot_models.clear();
        let nav_name = format!("{}_rmp.map", self.name);
        self.bot_patrol_graph = find_relative_file_ci(data, &["BotMaps", &nav_name])
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| crate::engine::bot_logic::patrol_graph(&bytes))
            .unwrap_or_default();
        let scripts = EffectorScriptIndex::scan_directory(data).ok();
        let mut spawns = self.bot_spawns.clone();
        if team_game {
            spawns.extend(self.team_spawns.iter().flatten().copied());
        }
        spawns.retain(|(p, _)| (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>() > 32.0 * 32.0);
        spawns.sort_by(|a, b| {
            let distance = |p: [f32; 3]| (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>();
            distance(b.0).total_cmp(&distance(a.0))
        });
        let mut distinct: Vec<([f32; 3], f32)> = Vec::new();
        for spawn in spawns {
            if distinct.iter().all(|other| (0..3).map(|i| (spawn.0[i] - other.0[i]).powi(2)).sum::<f32>() > 32.0 * 32.0) {
                distinct.push(spawn);
            }
        }
        let mut warnings = Vec::new();
        let mut used = Vec::new();
        for (index, entry) in roster.iter().enumerate() {
            let preferred = if team_game {
                match entry.option(b"t") { Some(b"1") => Some(0), Some(b"2") => Some(1), _ => None }
            } else { None };
            let available = |p: &[f32; 3]| used.iter().all(|other: &[f32; 3]|
                (0..3).map(|i| (p[i] - other[i]).powi(2)).sum::<f32>() > 32.0 * 32.0);
            let spawn = preferred.and_then(|team| self.team_spawns[team].iter()
                .find(|(p, _)| available(p) && (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>() > 32.0 * 32.0))
                .or_else(|| distinct.iter().find(|(p, _)| available(p)));
            let Some(&(feet, yaw)) = spawn else {
                warnings.push(format!("No distinct spawn for bot {}", String::from_utf8_lossy(&entry.logic)));
                continue;
            };
            let safe_name = |v: &[u8]| !v.is_empty() && v.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
            if !safe_name(&entry.logic) {
                warnings.push("Invalid bot logic name".to_string());
                continue;
            }
            let logic_name = format!("{}.map", String::from_utf8_lossy(&entry.logic));
            let logic = find_relative_file_ci(data, &["Scripts", &logic_name])
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| crate::engine::bot_logic::parse(&bytes).ok());
            let Some(logic) = logic else {
                warnings.push(format!("Cannot load bot logic {logic_name}"));
                continue;
            };
            let model = entry.option(b"m").unwrap_or(&entry.logic);
            let Some((loaded_model, texture_id)) = load_player_model_for_team(
                data,
                model,
                team_game,
                entry.option(b"t"),
                scripts.as_ref(),
                &mut upload_texture,
            ) else {
                warnings.push(format!("Cannot load bot model {}", String::from_utf8_lossy(model)));
                continue;
            };
            if texture_id != 0 { self.owned_textures.push(texture_id); }
            self.bot_models.push(Some(loaded_model));
            self.bots.push(BotActor { roster: entry.clone(), logic, feet, yaw, health: 100, armor: 0,
                owned_weapons: [true, false, false, false, false, false, false, false, false],
                ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0], frags: 0, deaths: 0,
                respawn_timer: 0.0, velocity: [0.0; 3], on_ground: false, fire_cooldown: 0.5, fire_animation_remaining: 0.0,
                active_weapon: 0, crouching: false, pain_animation_remaining: 0.0, death_variant: 0,
                pending_voice: None, gibbed_now: false, gibbed: false, drop_weapon_pending: false,
                water_level: 0, air_timer: 20.0, drown_tick_timer: 0.0, underwater_sound_timer: 0.0,
                step_sound_cooldown: 0.0, bob_cycle: 0.0, pain_voice_cooldown: 0.0,
                patrol_index: index, stuck_time: 0.0,
                patrol_target: None, patrol_previous: None, patrol_turn: index,
                strafe_side: (index & 1) != 0, strafe_timer: 0.0,
                teleport_cooldown: 0.0, jumppad_cooldown: 0.0, hurt_cooldown: 0.0,
                respawn_button_state: 0,
                hit_location_damage: [0; 4],
                hit_location_bleed: [0; 4],
                bleed_drop_timer: 0.0,
                bleed_accum: 0.0,
                boomer_timer: 0.0,
                protector_timer: 0.0,
                protector_regen_timer: 0.0,
                fatality_timer: 0.0,
                medipacks: 0 });
            used.push(feet);
        }
        warnings
    }

    /// Approximate bot/player hitscan collision, including BSP occlusion.
    pub fn damage_bot_ray(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32) -> Option<[f32; 3]> {
        self.damage_bot_ray_kind(start, dir, max, damage).map(|(p, _)| p)
    }

    pub fn damage_bot_ray_kind(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_knockback(start, dir, max, damage, 0)
    }

    pub fn damage_bot_ray_knockback(&mut self, start: [f32; 3], dir: [f32; 3], max: f32, damage: i32, knockback: i32) -> Option<([f32; 3], bool)> {
        self.damage_bot_ray_tactical(start, dir, max, damage, knockback, None)
    }

    pub fn damage_bot_ray_tactical(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max: f32,
        damage: i32,
        knockback: i32,
        rules: Option<&WeaponRulesOverrides>,
    ) -> Option<([f32; 3], bool)> {
        let length = dir.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !length.is_finite() || length < 1e-6 || max <= 0.0 || damage <= 0 { return None; }
        let dir = dir.map(|x| x / length);
        let wall = self.trace_ray(start, dir, max).map(|p| {
            (0..3).map(|i| (p[i] - start[i]).powi(2)).sum::<f32>().sqrt()
        }).unwrap_or(max);
        let hit = self.bots.iter().enumerate().filter(|(_, b)| b.health > 0)
            .filter_map(|(i, b)| player_ray_distance(start, dir, b.feet, wall).map(|d| (i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let (index, distance) = hit?;
        let hit_pos = std::array::from_fn(|i| start[i] + dir[i] * distance);
        let robotic = self.bots[index].is_robotic();
        let bot = &mut self.bots[index];
        if knockback > 0 {
            let kb_factor = rules.map_or(1.0, |r| r.tct_knockback_factor);
            let scale = (kb_factor * knockback as f32 * 500.0) / 200.0;
            bot.velocity[0] += dir[0] * scale;
            bot.velocity[1] += dir[1] * scale;
            bot.velocity[2] += dir[2] * scale;
        }
        if let Some(rules) = rules {
            let scaled_damage = if bot.boomer_timer > 0.0 { damage * 2 } else { damage };
            let view_height = if bot.crouching { 24.0 } else { PLAYER_EYE_HEIGHT };
            let (loc, mult) = if rules.tactical_mode {
                tactical_hit_location_and_multiplier(hit_pos[2], bot.feet[2], view_height)
            } else {
                (0, 1.0)
            };
            let absorbed = apply_armor_absorption(scaled_damage, &mut bot.armor, rules.tactical_mode, loc);
            let take = (scaled_damage - absorbed).max(0);
            let final_damage = if rules.tactical_mode {
                if !robotic && take > 0 {
                    let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    let max_bleed = rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                    bot.hit_location_damage[loc] = (f32::from(bot.hit_location_damage[loc]) + take as f32).min(max_dmg) as i16;
                    bot.hit_location_bleed[loc] = (f32::from(bot.hit_location_bleed[loc]) + take as f32).min(max_bleed) as i8;
                }
                if take > 0 {
                    ((take as f32) * mult).round().max(1.0) as i32
                } else {
                    0
                }
            } else {
                take
            };
            bot.apply_raw_health_damage(final_damage);
        } else {
            bot.apply_combat_damage(damage);
        }
        if bot.health == 0 { bot.respawn_timer = BOT_RESPAWN_DELAY; bot.deaths = bot.deaths.saturating_add(1); }
        Some((hit_pos, robotic))
    }

    /// HyperBlaster's Arcade-sized box against approximate standing bot bounds.
    /// The caller supplies the first world hit fraction; ties favor the world.
    pub fn damage_bot_blaster(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32) -> Option<[f32; 3]>
    {
        self.damage_bot_blaster_kind(start, end, wall_fraction, damage).map(|(p, _)| p)
    }

    pub fn damage_bot_blaster_kind(&mut self, start: [f32; 3], end: [f32; 3],
        wall_fraction: f32, damage: i32) -> Option<([f32; 3], bool)>
    {
        if damage <= 0 { return None; }
        let (index, fraction) = nearest_projectile_actor(start, end, wall_fraction,
            self.bots.iter().enumerate().filter(|(_, b)| b.health > 0).map(|(i, b)| (i, b.feet)))?;
        let robotic = self.bots[index].is_robotic();
        let bot = &mut self.bots[index];
        bot.apply_combat_damage(damage);
        if bot.health == 0 { bot.respawn_timer = BOT_RESPAWN_DELAY; bot.deaths = bot.deaths.saturating_add(1); }
        Some((std::array::from_fn(|i| start[i] + (end[i] - start[i]) * fraction), robotic))
    }

    /// Approximate explosive falloff; walls block damage to bot centers.
    pub fn damage_bots_splash(&mut self, origin: [f32; 3], radius: f32, damage: i32) {
        self.damage_bots_splash_with_rules(origin, radius, damage, None, &WeaponRulesOverrides::default());
    }

    /// Explosive splash damage and knockback matching `ApplyRadiusDamageToEntities` (`0x10113e50`).
    pub fn damage_bots_splash_with_rules(
        &mut self,
        origin: [f32; 3],
        radius: f32,
        damage: i32,
        attacker_bot: Option<usize>,
        rules: &WeaponRulesOverrides,
    ) {
        if !radius.is_finite() || radius <= 0.0 || damage <= 0 { return; }
        let hits: Vec<_> = self.bots.iter().enumerate().filter(|(_, b)| b.health > 0)
            .filter_map(|(index, bot)| {
                let center = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_HEIGHT * 0.5];
                let delta: [f32; 3] = std::array::from_fn(|i| center[i] - origin[i]);
                let distance = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                if !distance.is_finite() || distance >= radius { return None; }
                if distance > 1e-4 && self.trace_ray(origin, delta.map(|v| v / distance), distance).is_some() { return None; }
                let dist_sq = distance * distance;
                let rad_sq = radius * radius;
                let falloff = (rad_sq - dist_sq) / rad_sq;
                let mut raw = falloff * damage as f32;
                let is_self = attacker_bot == Some(index);
                if is_self {
                    raw *= rules.tct_self_radius_damage_factor;
                }
                if bot.boomer_timer > 0.0 && !is_self {
                    raw *= 2.0;
                }
                let kb = raw * rules.tct_buhhh_kick_factor;
                let dir = if distance > 1e-4 {
                    delta.map(|v| v / distance)
                } else {
                    [0.0, 0.0, 1.0]
                };
                Some((index, raw.ceil() as i32, kb, dir, is_self))
            }).collect();
        for (index, amount, kb, dir, is_self) in hits {
            let bot = &mut self.bots[index];
            let push_scale = if is_self && !rules.tactical_mode { 1600.0 } else { 500.0 };
            let accel = (rules.tct_knockback_factor * kb * push_scale) / 200.0;
            bot.velocity[0] += dir[0] * accel;
            bot.velocity[1] += dir[1] * accel;
            bot.velocity[2] += dir[2] * accel;
            if accel > 50.0 {
                bot.on_ground = false;
            }
            let absorbed = apply_armor_absorption(amount, &mut bot.armor, rules.tactical_mode, 0);
            bot.apply_raw_health_damage((amount - absorbed).max(0));
            if bot.health == 0 { bot.respawn_timer = BOT_RESPAWN_DELAY; bot.deaths = bot.deaths.saturating_add(1); }
        }
    }

    /// Continuous `VolumeBuhhUpdateObjectForces` (`0x10062090`) cloud damage to bots.
    pub fn apply_sonic_cloud_damage(&mut self, origin: [f32; 3], radius: f32, max_damage: f32, dt: f32) {
        if !radius.is_finite() || radius <= 0.0 || max_damage <= 0.0 || dt <= 0.0 {
            return;
        }
        for bot in &mut self.bots {
            if bot.health <= 0 {
                continue;
            }
            let center = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_HEIGHT * 0.5];
            let dx = center[0] - origin[0];
            let dy = center[1] - origin[1];
            let dz = center[2] - origin[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist < radius {
                let falloff = (1.0 - dist / radius).max(0.0);
                let dmg = (max_damage * falloff * dt).round() as i32;
                if dmg > 0 {
                    let absorbed = apply_armor_absorption(dmg, &mut bot.armor, false, 0);
                    bot.apply_raw_health_damage((dmg - absorbed).max(0));
                    if bot.health == 0 {
                        bot.respawn_timer = BOT_RESPAWN_DELAY;
                        bot.deaths = bot.deaths.saturating_add(1);
                    }
                }
            }
        }
    }

    /// Radial wind & quake impulse matching `VolumeBuhhApplyNearbyImpulse` (`0x10061cc0`).
    pub fn apply_sonic_cloud_impulse(
        &mut self,
        origin: [f32; 3],
        radius: f32,
        rules: &WeaponRulesOverrides,
        dt: f32,
    ) {
        apply_sonic_cloud_impulse_to_bots(&mut self.bots, origin, radius, rules, dt);
    }

    /// Domination control-point capture & scoring (`TeamControlPointHandleTouch` `0x1006bc80`).
    /// Returns `true` if any point changed team ownership this step.
    pub fn step_domination(&mut self, player_feet: [f32; 3], player_alive: bool, dt: f32) -> bool {
        let mut captured_now = false;
        let player_center = [player_feet[0], player_feet[1], player_feet[2] + PLAYER_HEIGHT * 0.5];
        for pt in &mut self.dom_points {
            let mut toucher_team = None;
            if player_alive {
                let d2 = (player_center[0] - pt.origin[0]).powi(2)
                    + (player_center[1] - pt.origin[1]).powi(2)
                    + (player_center[2] - pt.origin[2]).powi(2);
                if d2 <= 48.0 * 48.0 {
                    toucher_team = Some(1u8);
                }
            }
            if toucher_team.is_none() {
                for bot in &self.bots {
                    if bot.health <= 0 { continue; }
                    let bc = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_HEIGHT * 0.5];
                    let d2 = (bc[0] - pt.origin[0]).powi(2)
                        + (bc[1] - pt.origin[1]).powi(2)
                        + (bc[2] - pt.origin[2]).powi(2);
                    if d2 <= 48.0 * 48.0 {
                        let t = if bot.roster.option(b"t") == Some(b"2") { 2 } else { 1 };
                        toucher_team = Some(t);
                        break;
                    }
                }
            }
            if let Some(team) = toucher_team && pt.owner_team != team {
                pt.owner_team = team;
                pt.score_timer = 0.0;
                captured_now = true;
            }
            if matches!(pt.owner_team, 1 | 2) {
                pt.score_timer += dt;
                while pt.score_timer >= 2.0 {
                    pt.score_timer -= 2.0;
                    self.dom_scores[(pt.owner_team - 1) as usize] += 1;
                }
            }
        }
        captured_now
    }

    /// Raycast against living bots for `ClientDrawTargetPlayerNames` (`0x10022140`).
    pub fn aimed_bot_index(&self, cam_pos: [f32; 3], cam_forward: [f32; 3]) -> Option<(usize, &[u8], u8, i32)> {
        let max_dist = self.trace_ray(cam_pos, cam_forward, 8192.0)
            .map(|hit| ((hit[0] - cam_pos[0]).powi(2) + (hit[1] - cam_pos[1]).powi(2) + (hit[2] - cam_pos[2]).powi(2)).sqrt())
            .unwrap_or(8192.0);
        let mut best: Option<(f32, usize, &[u8], u8, i32)> = None;
        for (idx, bot) in self.bots.iter().enumerate() {
            if bot.health <= 0 { continue; }
            let bmin = [bot.feet[0] - 16.0, bot.feet[1] - 16.0, bot.feet[2]];
            let bmax = [bot.feet[0] + 16.0, bot.feet[1] + 16.0, bot.feet[2] + PLAYER_HEIGHT];
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                let d = cam_forward[axis];
                if d.abs() < 1e-6 {
                    if cam_pos[axis] < bmin[axis] || cam_pos[axis] > bmax[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / d;
                    let mut t1 = (bmin[axis] - cam_pos[axis]) * inv;
                    let mut t2 = (bmax[axis] - cam_pos[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax { hit = false; break; }
                }
            }
            if hit && tmin > 0.0 && best.is_none_or(|(bt, _, _, _, _)| tmin < bt) {
                let team = if bot.roster.option(b"t") == Some(b"2") { 2 } else { 1 };
                best = Some((tmin, idx, bot.roster.logic.as_slice(), team, bot.health));
            }
        }
        best.map(|(_, idx, name, team, health)| (idx, name, team, health))
    }
}

pub(crate) fn apply_sonic_cloud_impulse_to_bots(
    bots: &mut [BotActor],
    origin: [f32; 3],
    radius: f32,
    rules: &WeaponRulesOverrides,
    dt: f32,
) {
    if !radius.is_finite() || radius <= 0.0 || dt <= 0.0 {
        return;
    }
    let r2 = radius * radius;
    let wavelength = rules.sonic_quake_wavelength.max(1.0);
    for bot in bots {
        if bot.health <= 0 {
            continue;
        }
        let dx = origin[0] - bot.feet[0];
        let dy = origin[1] - bot.feet[1];
        let dz = origin[2] - (bot.feet[2] + PLAYER_HEIGHT * 0.5);
        let dist_sq = dx * dx + dy * dy + dz * dz;
        if dist_sq < r2 {
            let dist = dist_sq.sqrt();
            let impulse_z = ((r2 - dist_sq) * rules.sonic_max_wind_speed / r2)
                .min(rules.sonic_max_quake_amplitude);
            let horiz_wave = rules.sonic_quake_h_wave_amplitude
                * impulse_z
                * (dist * std::f32::consts::TAU / wavelength).sin();
            let h_dist = dx.hypot(dy);
            let (hx, hy) = if h_dist > 1e-4 { (dx / h_dist, dy / h_dist) } else { (0.0, 0.0) };
            bot.velocity[0] += hx * horiz_wave * dt;
            bot.velocity[1] += hy * horiz_wave * dt;
            bot.velocity[2] += impulse_z * dt;
            if impulse_z * dt > 50.0 {
                bot.on_ground = false;
            }
        }
    }
}

impl LoadedMap {

    /// Apply the same approximate trigger rules used by the local player.
    fn step_bot_triggers(&self, bot: &mut BotActor, dt: f32) {
        bot.teleport_cooldown = (bot.teleport_cooldown - dt).max(0.0);
        bot.jumppad_cooldown = (bot.jumppad_cooldown - dt).max(0.0);
        bot.hurt_cooldown = (bot.hurt_cooldown - dt).max(0.0);
        if bot.teleport_cooldown <= 0.0 {
            if let Some(tp) = self.check_teleport(bot.feet) {
                bot.feet = tp.dest_origin;
                bot.yaw = tp.dest_yaw;
                bot.on_ground = false;
                bot.velocity = if let Some(max_speed) = tp.max_speed.filter(|&s| s > 0.0) {
                    let speed = bot.velocity.iter().map(|v| v * v).sum::<f32>().sqrt().min(max_speed);
                    let yaw = tp.dest_yaw.to_radians();
                    [yaw.cos() * speed, yaw.sin() * speed, 0.0]
                } else { [0.0; 3] };
                bot.teleport_cooldown = 0.25;
                bot.patrol_target = None;
                bot.patrol_previous = None;
            }
        }
        if let Some(jp) = self.check_jumppad(bot.feet) {
            if jp.continuous_push {
                let blend = (dt * 6.0).min(1.0);
                for i in 0..3 {
                    bot.velocity[i] += (jp.velocity[i] - bot.velocity[i]) * blend;
                }
                bot.on_ground = false;
            } else if bot.jumppad_cooldown <= 0.0 {
                bot.velocity = jp.velocity;
                bot.on_ground = false;
                bot.jumppad_cooldown = 0.15;
            }
        }
        if bot.hurt_cooldown <= 0.0 {
            if let Some((damage, interval)) = self.check_hurt(bot.feet) {
                let previous = bot.health;
                bot.health = (bot.health - damage).max(0);
                bot.queue_damage_voice(previous);
                bot.hurt_cooldown = interval;
                if bot.health == 0 {
                    bot.respawn_timer = BOT_RESPAWN_DELAY;
                    bot.deaths = bot.deaths.saturating_add(1);
                    bot.frags = bot.frags.saturating_sub(1);
                }
            }
        }
    }

    /// Basic fallback behavior, not an interpreter for the loaded AI records.
    /// Team mode currently assumes the local player belongs to team 1.
    pub fn step_bots(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>) -> BotStepResult {
        self.step_bots_with_rules(player_feet, team_game, impossible, dt, ctf, &WeaponRulesOverrides::default())
    }

    pub fn step_bots_with_rules(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>, rules: &WeaponRulesOverrides) -> BotStepResult {
        self.step_bots_with_rules_and_projectiles(player_feet, team_game, impossible, dt, ctf, rules, &[])
    }

    /// Check `CheckBotEvasionStrafePosClear` (`0x100bda90`): 64-unit horizontal clearance + floor within 80 units.
    fn bot_strafe_clear(&self, feet: [f32; 3], dir_xy: [f32; 2]) -> bool {
        let len = dir_xy[0].hypot(dir_xy[1]);
        if len < 1e-4 {
            return false;
        }
        let dx = dir_xy[0] / len;
        let dy = dir_xy[1] / len;
        let probe = [feet[0] + dx * 64.0, feet[1] + dy * 64.0, feet[2] + 18.0];
        if self.box_solid(probe, PLAYER_RADIUS, PLAYER_HEIGHT) {
            return false;
        }
        let floor_probe = [probe[0], probe[1], probe[2] - 80.0];
        self.trace_ray(probe, [0.0, 0.0, -1.0], 80.0).is_some() || self.box_solid(floor_probe, PLAYER_RADIUS, 4.0)
    }

    pub fn step_bots_with_rules_and_projectiles(
        &mut self,
        player_feet: [f32; 3],
        team_game: bool,
        impossible: bool,
        dt: f32,
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        rules: &WeaponRulesOverrides,
        active_projectiles: &[Projectile],
    ) -> BotStepResult {
        if !dt.is_finite() || dt <= 0.0 { return BotStepResult::default(); }
        let mut bots = std::mem::take(&mut self.bots);
        let team_of = |bot: &BotActor| bot.roster.option(b"t").map(|v| v.to_vec());
        let mut snapshot: Vec<_> = bots.iter().map(|b| (b.feet, b.health > 0, team_of(b))).collect();
        let mut bot_damage = Vec::new();
        let mut player_damage = Vec::new();
        let mut shots = Vec::new();
        let mut shot_yaws = Vec::new();
        let mut spawns = Vec::new();
        let mut projectiles = Vec::new();
        let mut surface_sounds = Vec::new();
        let mut dropped_weapons = Vec::new();
        for (index, bot) in bots.iter_mut().enumerate() {
            bot.pain_voice_cooldown = (bot.pain_voice_cooldown - dt).max(0.0);
            if bot.drop_weapon_pending {
                bot.drop_weapon_pending = false;
                dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
            }
            if bot.health <= 0 {
                // Fallback until objective/event execution is ported: treat the
                // S_Respawn attack request as held while dead. Button encoding
                // and the server deadline check are based on the original.
                crate::engine::bot_logic::update_command_button(&mut bot.respawn_button_state, true);
                let command = crate::engine::bot_logic::consume_attack_command(&mut bot.respawn_button_state);
                bot.respawn_timer -= dt;
                if bot.respawn_timer < 0.0 && command & 1 != 0 {
                    let mut occupied = vec![player_feet];
                    occupied.extend(snapshot.iter().filter(|(_, alive, _)| *alive).map(|(feet, _, _)| *feet));
                    (bot.feet, bot.yaw) = self.choose_spawn(team_game, bot.roster.option(b"t"), &occupied);
                    spawns.push(bot.feet);
                    snapshot[index].0 = bot.feet;
                    snapshot[index].1 = true;
                    bot.health = 100;
                    bot.armor = 0;
                    bot.owned_weapons = [true, false, false, false, false, false, false, false, false];
                    bot.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
                    bot.velocity = [0.0; 3];
                    bot.on_ground = false;
                    bot.fire_cooldown = 1.0;
                    bot.fire_animation_remaining = 0.0;
                    bot.active_weapon = 0;
                    bot.pain_animation_remaining = 0.0;
                    bot.pain_voice_cooldown = 0.0;
                    bot.stuck_time = 0.0;
                    bot.patrol_target = None;
                    bot.patrol_previous = None;
                    bot.strafe_timer = 0.0;
                    bot.teleport_cooldown = 0.0;
                    bot.jumppad_cooldown = 0.0;
                    bot.hurt_cooldown = 0.0;
                    bot.respawn_button_state = 0;
                    bot.hit_location_damage = [0; 4];
                    bot.hit_location_bleed = [0; 4];
                    bot.bleed_drop_timer = 0.0;
                    bot.bleed_accum = 0.0;
                    bot.boomer_timer = 0.0;
                    bot.protector_timer = 0.0;
                    bot.protector_regen_timer = 0.0;
                    bot.fatality_timer = 0.0;
                    bot.medipacks = 0;
                    bot.gibbed = false;
                    bot.water_level = 0;
                    bot.air_timer = 20.0;
                    bot.drown_tick_timer = 0.0;
                    bot.underwater_sound_timer = 0.0;
                    bot.step_sound_cooldown = 0.0;
                    bot.bob_cycle = 0.0;
                }
                continue;
            }
            bot.boomer_timer = (bot.boomer_timer - dt).max(0.0);
            bot.fatality_timer = (bot.fatality_timer - dt).max(0.0);
            if bot.protector_timer > 0.0 {
                bot.protector_timer = (bot.protector_timer - dt).max(0.0);
                bot.protector_regen_timer += dt;
                if bot.protector_regen_timer >= 1.0 {
                    bot.protector_regen_timer -= 1.0;
                    bot.health = (bot.health + 5).min(200);
                    bot.armor = (bot.armor + 5).min(200);
                }
            }
            if bot.medipacks > 0 && ((rules.tactical_mode && bot.hit_location_bleed.iter().any(|&b| b > 0)) || bot.health < 70) {
                bot.medipacks -= 1;
                apply_medipack_tactical_healing(
                    &mut bot.health,
                    100,
                    &mut bot.hit_location_damage,
                    &mut bot.hit_location_bleed,
                    rules,
                );
            }
            if rules.tactical_mode && !bot.is_robotic() {
                let bleed_dmg = tactical_bleed_dps(&bot.hit_location_bleed, rules) * dt;
                if bleed_dmg > 0.0 {
                    bot.bleed_drop_timer = (bot.bleed_drop_timer + bleed_dmg).min(rules.tct_drop_of_blood);
                    if bot.on_ground && bot.bleed_drop_timer >= rules.tct_drop_of_blood {
                        self.project_surface_mark(
                            [bot.feet[0], bot.feet[1], bot.feet[2] + 4.0],
                            [0.0, 0.0, 1.0],
                            8.0,
                            SurfaceMarkKind::Blood,
                            [1.0; 4],
                        );
                        bot.bleed_drop_timer = 0.0;
                    }
                    bot.bleed_accum += bleed_dmg;
                    let whole = bot.bleed_accum.floor() as i32;
                    if whole > 0 {
                        bot.bleed_accum -= whole as f32;
                        bot.apply_combat_damage(whole);
                        if bot.health == 0 {
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                            continue;
                        }
                    }
                }
            }
            bot.fire_cooldown = (bot.fire_cooldown - dt).max(0.0);
            bot.fire_animation_remaining = (bot.fire_animation_remaining - dt).max(0.0);
            bot.pain_animation_remaining = (bot.pain_animation_remaining - dt).max(0.0);
            let start = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_EYE_HEIGHT];
            let own_team = snapshot[index].2.as_deref();
            // None target means the player; Some(i) selects another bot.
            let mut candidates = Vec::new();
            if !team_game || own_team != Some(&b"1"[..]) {
                candidates.push((None, player_feet));
            }
            for (other, (feet, alive, team)) in snapshot.iter().enumerate() {
                if other == index || !alive { continue; }
                if team_game && own_team.is_some() && own_team == team.as_deref() { continue; }
                candidates.push((Some(other), *feet));
            }
            let selected = candidates.into_iter().filter_map(|(id, feet)| {
                let target = [feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT];
                let delta: [f32; 3] = std::array::from_fn(|i| target[i] - start[i]);
                let dist = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                if dist <= 1.0 || dist >= 1600.0
                    || self.trace_ray(start, delta.map(|v| v / dist), dist).is_some() { return None; }
                Some((id, delta, dist))
            }).min_by(|a, b| a.2.total_cmp(&b.2));
            let mut wish = [0.0; 2];
            // Dodge incoming enemy projectiles within 320 units (`CheckBotEvasionStrafePosClear`).
            let mut dodging_projectile = false;
            for proj in active_projectiles {
                if proj.owner_bot == Some(index) {
                    continue;
                }
                let to_bot = [
                    start[0] - proj.pos[0],
                    start[1] - proj.pos[1],
                    start[2] - proj.pos[2],
                ];
                let dist = (to_bot[0] * to_bot[0] + to_bot[1] * to_bot[1] + to_bot[2] * to_bot[2]).sqrt();
                let speed = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2]).sqrt();
                if dist > 1.0 && dist < 320.0 && speed > 10.0 {
                    let approach = (to_bot[0] * proj.vel[0] + to_bot[1] * proj.vel[1] + to_bot[2] * proj.vel[2]) / (dist * speed);
                    if approach > 0.55 {
                        let perp = [-proj.vel[1] / speed, proj.vel[0] / speed];
                        let side = if bot.strafe_side { 1.0 } else { -1.0 };
                        let cand = [perp[0] * side, perp[1] * side];
                        if self.bot_strafe_clear(bot.feet, cand) {
                            wish = cand;
                            dodging_projectile = true;
                        } else if self.bot_strafe_clear(bot.feet, [-cand[0], -cand[1]]) {
                            bot.strafe_side = !bot.strafe_side;
                            wish = [-cand[0], -cand[1]];
                            dodging_projectile = true;
                        }
                        break;
                    }
                }
            }
            if let Some((target_id, delta, target_dist)) = selected {
                let horizontal = delta[0].hypot(delta[1]);
                if horizontal > 1.0 {
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                    if !dodging_projectile {
                        if horizontal > 240.0 {
                            wish = [delta[0] / horizontal, delta[1] / horizontal];
                        } else if horizontal < 512.0 {
                            // Combat evasion strafing (`AICallback_FightingEvas_Think`).
                            bot.strafe_timer += dt;
                            if bot.strafe_timer > 0.65 {
                                bot.strafe_timer = 0.0;
                                bot.strafe_side = !bot.strafe_side;
                            }
                            let side = if bot.strafe_side { 1.0 } else { -1.0 };
                            let strafe = [-(delta[1] / horizontal) * side, (delta[0] / horizontal) * side];
                            if self.bot_strafe_clear(bot.feet, strafe) {
                                wish = strafe;
                            } else {
                                bot.strafe_side = !bot.strafe_side;
                            }
                        }
                    }
                }
                if bot.fire_cooldown <= 0.0 {
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    let mut weapon_idx = bot.select_combat_weapon(target_dist);
                    if matches!(weapon_idx, 3 | 5) && target_dist > 1e-4 {
                        let aim_dir = delta.map(|v| v / target_dist);
                        let min_clear = if weapon_idx == 3 { rules.grenade_radius } else { rules.missile_radius };
                        if self.trace_ray(start, aim_dir, min_clear).is_some() {
                            weapon_idx = 0;
                        }
                    }
                    bot.active_weapon = weapon_idx;
                    let wdef = WEAPONS[weapon_idx];
                    let ammo_slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                    let ammo_cost = if weapon_idx == 8 { rules.sonic_shot_size } else { wdef.ammo_per_shot };
                    if ammo_cost > 0 {
                        bot.ammo[ammo_slot] = (bot.ammo[ammo_slot] - ammo_cost).max(0);
                    }
                    let base_damage = 6 + i32::from(skill) / 3;
                    let weapon_damage = if weapon_idx == 0 {
                        base_damage
                    } else {
                        (rules.damages[weapon_idx] / 3).max(base_damage)
                    };
                    let base_dmg = if impossible { weapon_damage * 3 / 2 } else { weapon_damage };
                    let damage = if bot.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
                    if wdef.is_projectile && target_dist > 1e-4 {
                        let dir = delta.map(|v| v / target_dist);
                        let now_sec = self.last_time.get();
                        projectiles.push(Projectile {
                            weapon_idx,
                            pos: start,
                            vel: [
                                dir[0] * wdef.projectile_speed,
                                dir[1] * wdef.projectile_speed,
                                dir[2] * wdef.projectile_speed + if weapon_idx == 3 { 140.0 } else { 0.0 },
                            ],
                            gravity: wdef.projectile_gravity,
                            bounce: weapon_idx == 3,
                            color: wdef.color,
                            ttl: Projectile::initial_lifetime(weapon_idx),
                            in_water: false,
                            spawn_time: now_sec,
                            next_trail_time: now_sec + 0.05,
                            owner_bot: Some(index),
                        });
                    } else if let Some(target) = target_id {
                        bot_damage.push((index, target, damage));
                    } else {
                        player_damage.push((index, damage));
                    }
                    shots.push((start, weapon_idx));
                    shot_yaws.push(bot.yaw);
                    bot.fire_cooldown = if weapon_idx == 0 {
                        1.5 - f32::from(skill) * 0.08
                    } else if weapon_idx == 4 {
                        rules.rifle_delay.max(0.35) * (1.8 - f32::from(skill) * 0.08).max(1.0)
                    } else if weapon_idx == 7 {
                        0.1
                    } else {
                        wdef.fire_interval.max(0.35) * (1.8 - f32::from(skill) * 0.08).max(1.0)
                    };
                    bot.fire_animation_remaining = 0.132;
                }
            } else if let Some(goal) = ctf.and_then(|ctf| {
                let team = match own_team { Some(b"1") => crate::engine::ctf::Team::Blue, Some(b"2") => crate::engine::ctf::Team::Red, _ => return None };
                Some(ctf.goal(crate::engine::ctf::Actor { id: index + 1, team, position: bot.feet, alive: true, deaths: bot.deaths }))
            }) {
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 20.0 {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            } else if team_game && !self.dom_points.is_empty() && let Some(goal) = {
                let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                self.dom_points.iter()
                    .filter(|pt| pt.owner_team != bot_team)
                    .min_by(|a, b| {
                        let da = (a.origin[0] - bot.feet[0]).powi(2)
                            + (a.origin[1] - bot.feet[1]).powi(2)
                            + (a.origin[2] - bot.feet[2]).powi(2);
                        let db = (b.origin[0] - bot.feet[0]).powi(2)
                            + (b.origin[1] - bot.feet[1]).powi(2)
                            + (b.origin[2] - bot.feet[2]).powi(2);
                        da.total_cmp(&db)
                    })
                    .map(|pt| pt.origin)
            } {
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 20.0 {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            } else if !self.bot_patrol_graph.is_empty() {
                let graph = &self.bot_patrol_graph;
                let target = *bot.patrol_target.get_or_insert_with(|| {
                    graph.iter().enumerate().min_by(|(_, a), (_, b)| {
                        let distance = |p: [f32; 3]| (0..3).map(|i| (p[i] - bot.feet[i]).powi(2)).sum::<f32>();
                        distance(a.origin).total_cmp(&distance(b.origin))
                    }).unwrap().0
                });
                let goal = graph[target].origin;
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance < 32.0 && (goal[2] - bot.feet[2]).abs() < 80.0 {
                    let options: Vec<_> = graph[target].neighbors.iter().copied()
                        .filter(|&n| Some(n) != bot.patrol_previous).collect();
                    let options = if options.is_empty() { &graph[target].neighbors } else { &options };
                    if !options.is_empty() {
                        bot.patrol_previous = Some(target);
                        bot.patrol_target = Some(options[bot.patrol_turn % options.len()]);
                        bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    }
                } else if distance > 1.0 {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                    // Bot rocket jump (`CheckBotCanRocketJump` `0x100e1a30` + `StepBotNavigationPath` case 9).
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    if goal[2] - bot.feet[2] > 48.0
                        && distance < 256.0
                        && bot.fire_cooldown <= 0.0
                        && bot.can_rocket_jump(skill, rules)
                    {
                        bot.active_weapon = 5;
                        bot.ammo[5] = (bot.ammo[5] - 1).max(0);
                        bot.velocity[2] = 270.0;
                        bot.on_ground = false;
                        let now_sec = self.last_time.get();
                        let wdef = WEAPONS[5];
                        projectiles.push(Projectile {
                            weapon_idx: 5,
                            pos: [bot.feet[0], bot.feet[1], bot.feet[2] + 16.0],
                            vel: [0.0, 0.0, -wdef.projectile_speed],
                            gravity: wdef.projectile_gravity,
                            bounce: false,
                            color: wdef.color,
                            ttl: Projectile::initial_lifetime(5),
                            in_water: false,
                            spawn_time: now_sec,
                            next_trail_time: now_sec + 0.05,
                            owner_bot: Some(index),
                        });
                        shots.push((start, 5));
                        shot_yaws.push(bot.yaw);
                        bot.fire_cooldown = wdef.fire_interval.max(0.35);
                        bot.fire_animation_remaining = 0.132;
                    }
                }
            } else if !self.bot_spawns.is_empty() {
                // Fallback patrol, not the original navigation graph.
                bot.patrol_index %= self.bot_spawns.len();
                let goal = self.bot_spawns[bot.patrol_index].0;
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance < 48.0 {
                    bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                } else {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            }
            let previous = bot.feet;
            let mut solid_actors = vec![player_feet];
            solid_actors.extend(snapshot.iter().enumerate()
                .filter(|(other, (_, alive, _))| *other != index && *alive)
                .map(|(_, (feet, _, _))| *feet));
            self.step_player_with_actors(&mut bot.feet, &mut bot.velocity, &mut bot.on_ground,
                wish, false, false, 0.0, dt, &solid_actors);
            self.step_bot_triggers(bot, dt);
            let new_wl = self.player_water_level(bot.feet);
            let old_wl = bot.water_level;
            if (old_wl == 0 && new_wl > 0) || (old_wl < 3 && new_wl == 3) {
                surface_sounds.push(("player/water_in.wav", bot.feet));
            } else if (old_wl > 0 && new_wl == 0) || (old_wl == 3 && new_wl < 3) {
                surface_sounds.push(("player/water_out.wav", bot.feet));
            }
            bot.water_level = new_wl;
            if self.player_eyes_in_water(bot.feet) {
                bot.underwater_sound_timer -= dt;
                if bot.underwater_sound_timer <= 0.0 {
                    surface_sounds.push(("player/player_underwater.wav", bot.feet));
                    bot.underwater_sound_timer = 12.0;
                }
                bot.air_timer -= dt;
                if bot.air_timer <= 0.0 {
                    bot.drown_tick_timer -= dt;
                    if bot.drown_tick_timer <= 0.0 {
                        bot.drown_tick_timer = 1.0;
                        bot.apply_raw_health_damage(2);
                        if bot.health == 0 {
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                        }
                    }
                }
            } else {
                bot.air_timer = 20.0;
                bot.drown_tick_timer = 0.0;
                bot.underwater_sound_timer = 0.0;
            }
            bot.step_sound_cooldown = (bot.step_sound_cooldown - dt).max(0.0);
            if self.player_on_ladder(bot.feet) {
                if bot.step_sound_cooldown <= 0.0 && (wish != [0.0, 0.0] || bot.velocity[2].abs() > 40.0) {
                    surface_sounds.push(("Player/StepLadder.wav", bot.feet));
                    bot.step_sound_cooldown = 0.35;
                }
            } else if bot.on_ground {
                let speed = (bot.velocity[0] * bot.velocity[0] + bot.velocity[1] * bot.velocity[1] + bot.velocity[2] * bot.velocity[2]).sqrt();
                if speed < 5.0 {
                    bot.bob_cycle = 0.0;
                } else {
                    let prev_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    bot.bob_cycle = (bot.bob_cycle + speed * dt * 0.0055).fract();
                    let new_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    if prev_half != new_half && speed >= 120.0 {
                        if new_wl >= 1 {
                            surface_sounds.push(("player/stepwade.wav", bot.feet));
                        } else {
                            let mat = if bot.is_robotic() { Some(SurfaceMaterial::Metal) } else { self.ground_surface_material(bot.feet) };
                            if let Some(mat) = mat {
                                let sounds = mat.footstep_sounds();
                                surface_sounds.push((sounds[(new_half as usize) & 1], bot.feet));
                            }
                        }
                    }
                }
            } else {
                bot.bob_cycle = 0.0;
            }
            snapshot[index].0 = bot.feet;
            snapshot[index].1 = bot.health > 0;
            let moved = (bot.feet[0] - previous[0]).hypot(bot.feet[1] - previous[1]);
            if wish != [0.0, 0.0] && moved < dt * 5.0 {
                bot.stuck_time += dt;
                if bot.stuck_time >= 1.0 {
                    if !self.bot_spawns.is_empty() {
                        bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                    }
                    bot.patrol_target = None;
                    bot.patrol_previous = None;
                    bot.stuck_time = 0.0;
                }
            } else { bot.stuck_time = 0.0; }
        }
        for (attacker, target, damage) in bot_damage {
            let mut died = false;
            {
                let bot = &mut bots[target];
                if bot.health > 0 && damage > 0 {
                    bot.apply_combat_damage(damage);
                    if bot.health == 0 {
                        bot.respawn_timer = BOT_RESPAWN_DELAY;
                        bot.deaths = bot.deaths.saturating_add(1);
                        if bot.drop_weapon_pending {
                            bot.drop_weapon_pending = false;
                            dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
                        }
                        died = true;
                    }
                }
            }
            if died {
                bots[attacker].frags = bots[attacker].frags.saturating_add(1);
            }
        }
        self.bots = bots;
        for (feet, weapon_idx, ammo) in dropped_weapons {
            self.drop_weapon_at(feet, weapon_idx, ammo);
        }
        BotStepResult { player_damage, shots, shot_yaws, spawns, projectiles, surface_sounds }
    }

    pub fn point_contents(&self, point: [f32; 3]) -> u32 {
        let contents_at = |p, node| self.collision.find_point_leaf(p, node).ok()
            .and_then(|leaf| self.collision.point_contents_in_leaf(leaf, p).ok()).unwrap_or(0);
        let mut contents = contents_at(point, self.first_node);
        for lift in &self.lifts {
            let local = std::array::from_fn(|i| point[i] - lift.direction[i] * lift.offset);
            if (0..3).all(|i| local[i] >= lift.bounds_min[i] && local[i] <= lift.bounds_max[i]) {
                contents |= contents_at(local, lift.first_node);
            }
        }
        for rot in &self.rotators {
            let local = rot.local_point(point, self.rotator_time);
            if (0..3).all(|i| local[i] >= rot.bounds_min[i] && local[i] <= rot.bounds_max[i]) {
                contents |= contents_at(local, rot.first_node);
            }
        }
        contents
    }

    pub fn point_in_liquid(&self, point: [f32; 3]) -> bool {
        (self.point_contents(point) & CONTENTS_LIQUID_MASK) != 0
    }

    /// Liquid immersion level matching `EntityUpdateWaterContentsAndTransitionSound` (`0x1004b6b0`):
    /// `0` = dry, `1` = feet, `2` = waist, `3` = eyes submerged.
    pub fn player_water_level(&self, feet: [f32; 3]) -> u8 {
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + 1.0]) {
            return 0;
        }
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5]) {
            return 1;
        }
        if !self.point_in_liquid([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT]) {
            return 2;
        }
        3
    }

    pub fn player_eyes_in_water(&self, feet: [f32; 3]) -> bool {
        (self.point_contents([feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT]) & CONTENTS_WATER) != 0
    }

    pub fn player_on_ladder(&self, feet: [f32; 3]) -> bool {
        (self.box_contents(feet, PLAYER_RADIUS + 4.0, PLAYER_HEIGHT) & CONTENTS_LADDER) != 0
    }

    pub fn take_last_break_sound(&mut self) -> Option<String> {
        self.last_break_sound.take()
    }

    pub fn take_powerup_respawned(&mut self) -> bool {
        std::mem::take(&mut self.powerup_respawned)
    }

    pub fn take_due_thunder(&self, time: f32) -> Option<f32> {
        let lightning = self.sky.as_ref()?.lightning.as_ref()?;
        let mut rt = lightning.borrow_mut();
        let idx = rt.pending_thunder.iter().position(|&(t, _)| t <= time)?;
        Some(rt.pending_thunder.remove(idx).1)
    }

    /// Step `target_speaker` (`CSSoundEmitter`) entities matching `SoundEmitterInitOnSpawn`
    /// (`0x1014b500`), `SoundEmitterThink` (`0x1014b6b0`), and `SoundEmitterSelectWeightedSound` (`0x1014b720`).
    pub fn step_target_speakers(&mut self, listener: [f32; 3], dt: f32) -> (Vec<(String, f32, Option<[f32; 3]>)>, Vec<(String, f32, Option<[f32; 3]>)>) {
        let (one_shots, mut active_loops) = step_target_speaker_list(&mut self.target_speakers, listener, dt);
        for (noise, gain, pos_opt) in &mut active_loops {
            let Some(pos) = *pos_opt else { continue; };
            let is_pvs_gated = self.target_speakers.iter().any(|s| {
                s.pvs_gated && s.origin == pos && s.noises.first().is_some_and(|n| n.eq_ignore_ascii_case(noise))
            });
            if !is_pvs_gated {
                continue;
            }
            if !self.clusters_visible(listener, pos) {
                *gain = 0.0;
                continue;
            }
            let d = [pos[0] - listener[0], pos[1] - listener[1], pos[2] - listener[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist > 128.0 {
                let dir = [d[0] / dist, d[1] / dist, d[2] / dist];
                if self.trace_ray(listener, dir, dist - 8.0).is_some() {
                    *gain = if dist > 384.0 { 0.0 } else { *gain * 0.25 };
                }
            }
        }
        active_loops.retain(|(_, g, _)| *g > 0.01);
        (one_shots, active_loops)
    }

    /// True BSP cluster + area portal visibility check (`SVisibility` PVS bitset + `WorldAreAreasConnected`).
    pub fn clusters_visible(&self, from_pos: [f32; 3], to_pos: [f32; 3]) -> bool {
        self.clusters_visible_with_portals(from_pos, to_pos, true)
    }

    pub fn clusters_visible_with_portals(&self, from_pos: [f32; 3], to_pos: [f32; 3], use_portals: bool) -> bool {
        let Some(vis) = &self.visibility else { return true; };
        let Ok(leaf1) = self.collision.find_point_leaf(from_pos, self.first_node) else { return true; };
        let Ok(leaf2) = self.collision.find_point_leaf(to_pos, self.first_node) else { return true; };
        let (Some(l1), Some(l2)) = (self.collision.leaves.get(leaf1), self.collision.leaves.get(leaf2)) else {
            return true;
        };
        vis.is_visible(l1.cluster, l2.cluster) && (!use_portals || self.area_portals.areas_connected(l1.area, l2.area))
    }

    pub fn trigger_sonic_preshot(&self, time_sec: f32) {
        self.sonic_preshot_start.set(Some(time_sec));
    }

    /// Toggle `client_effect` / `map_effect` instances matching `targetname` (`TriggerTargetEntitiesUse` `0x10112500`).
    pub fn trigger_targets(&mut self, target: &str) {
        self.trigger_targets_depth(target, 0);
    }

    fn trigger_targets_depth(&mut self, target: &str, depth: u8) {
        if depth >= 8 {
            return;
        }
        let key = target.to_ascii_lowercase();
        for pb in &mut self.poly_blends {
            if pb.targetname.as_deref() == Some(key.as_str()) {
                pb.enabled = !pb.enabled;
            }
        }
        for flare in &mut self.map_effect_flares {
            if flare.targetname.as_deref() == Some(key.as_str()) {
                flare.enabled = !flare.enabled;
            }
        }
        for spray in self.particle_sprays.borrow_mut().iter_mut() {
            if spray.targetname.as_deref() == Some(key.as_str()) {
                spray.enabled = !spray.enabled;
            }
        }
        let mut toggled_light = false;
        for style in &mut self.light_styles {
            if style.targetname.as_deref() == Some(key.as_str()) {
                style.on = !style.on;
                toggled_light = true;
            }
        }
        for hurt in &mut self.hurts {
            if hurt.targetname.as_deref() == Some(key.as_str()) {
                hurt.active = !hurt.active;
                if !hurt.toggleable {
                    hurt.targetname = None;
                }
            }
        }
        if toggled_light {
            self.lightmaps_dirty.set(true);
        }
        let mut relay_targets = Vec::new();
        for relay in &self.trigger_relays {
            if relay.targetname == key {
                if relay.delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target: relay.target.clone(),
                        fire_time: self.rotator_time + relay.delay,
                    });
                } else {
                    relay_targets.push(relay.target.clone());
                }
            }
        }
        for next in relay_targets {
            self.trigger_targets_depth(&next, depth + 1);
        }
    }

    /// Spawn `ParticleSpray` detonation bursts (`partExplRocket*` / `partExplGren*`).
    pub fn spawn_explosion_sprays(&self, pos: [f32; 3], normal: [f32; 3], weapon_idx: usize, time_sec: f32) {
        let list = match weapon_idx {
            5 => &self.impact_anims.rocket_sprays,
            3 => &self.impact_anims.grenade_sprays,
            _ => return,
        };
        if list.is_empty() {
            return;
        }
        let mut sprays = self.particle_sprays.borrow_mut();
        let seed_base = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ time_sec.to_bits();
        let yaw = normal[1].atan2(normal[0]).to_degrees();
        for (i, (cfg, tex_id)) in list.iter().enumerate() {
            let mut inst = ParticleSprayInstance::new(pos, yaw, cfg.clone(), seed_base.wrapping_add(i as u32 + 1));
            inst.texture_id = *tex_id;
            inst.emit_remaining = Some(0.15);
            inst.dlight_start_time = (i == 0).then_some(time_sec);
            sprays.push(inst);
        }
    }

    /// Emit a `SmokeGrey0_sp` / `smtrail1_sp` trail puff (`ClientSpawnProjectileSmokeTrail` `0x10007ce0`).
    pub fn spawn_smoke_puff(&self, pos: [f32; 3], radius: f32, start_time: f32, lifetime: f32) {
        let mut puffs = self.smoke_puffs.borrow_mut();
        if puffs.len() >= 256 {
            puffs.remove(0);
        }
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let angle_rad = ((seed & 0xfff) as f32 / 4096.0) * std::f32::consts::TAU;
        puffs.push(SmokeTrailPuff {
            pos,
            radius,
            angle_rad,
            start_time,
            end_time: start_time + lifetime,
            alpha: 0.55,
            is_bubble: false,
        });
    }

    /// Emit an underwater `waterBubble0.ses` (`0x27`) trail puff (`ClientSpawnSpriteTrailAlongSegment` `0x10017a00`).
    pub fn spawn_bubble_puff(&self, pos: [f32; 3], start_time: f32) {
        let mut puffs = self.smoke_puffs.borrow_mut();
        if puffs.len() >= 256 {
            puffs.remove(0);
        }
        let seed = pos[0].to_bits() ^ pos[1].to_bits() ^ pos[2].to_bits() ^ start_time.to_bits();
        let unit = ((seed & 0x7fff) as f32) * (1.0 / 32767.0);
        puffs.push(SmokeTrailPuff {
            pos,
            radius: (unit + 0.2) * 4.0,
            angle_rad: 0.0,
            start_time,
            end_time: start_time + 3.0,
            alpha: 0.85,
            is_bubble: true,
        });
    }

    /// Eject a `Cartridge.smd` (`0x42`) shell casing (`ClientMuzzleFlashShotgun` `0x100163d0`,
    /// `ClientMuzzleFlashBulletWeapon` `0x10016810`).
    pub fn spawn_shell_casing(
        &self,
        origin: [f32; 3],
        forward: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        is_shotgun: bool,
    ) {
        if self.cartridge_model.is_none() {
            return;
        }
        let mut seed = self.break_seed.get().wrapping_add(1);
        let mut next_signed = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 16383.5) - 1.0
        };
        let pos = [
            origin[0] + forward[0] * 8.0 + up[0] * -4.0 + right[0] * if is_shotgun { 0.0 } else { 4.0 },
            origin[1] + forward[1] * 8.0 + up[1] * -4.0 + right[1] * if is_shotgun { 0.0 } else { 4.0 },
            origin[2] + forward[2] * 8.0 + up[2] * -4.0 + right[2] * if is_shotgun { 0.0 } else { 4.0 },
        ];
        let water_scale = if (self.point_contents(pos) & CONTENTS_WATER) != 0 { 0.1 } else { 1.0 };
        let fwd_spd = if is_shotgun { (next_signed() + 1.0) * 60.0 } else { 0.0 };
        let right_spd = if is_shotgun { next_signed() * 10.0 + 40.0 } else { next_signed() * 40.0 + 50.0 };
        let up_spd = next_signed() * 50.0 + 100.0;
        let vel = [
            (forward[0] * fwd_spd + right[0] * right_spd + up[0] * up_spd) * water_scale,
            (forward[1] * fwd_spd + right[1] * right_spd + up[1] * up_spd) * water_scale,
            (forward[2] * fwd_spd + right[2] * right_spd + up[2] * up_spd) * water_scale,
        ];
        let mut frags = self.debris_fragments.borrow_mut();
        if frags.len() >= 128 {
            frags.remove(0);
        }
        frags.push(DebrisFragment {
            kind: DebrisKind::Cartridge,
            pos,
            vel,
            angles: [next_signed() * 30.0, next_signed() * 30.0, next_signed() * 30.0],
            avel: [
                next_signed() * 180.0 + 40.0,
                next_signed() * 180.0 + 20.0,
                next_signed() * 180.0 + 150.0,
            ],
            ttl: 2.5 + (next_signed() + 1.0) * 0.5,
            trail_accum: 0.0,
            bounced_once: false,
        });
        self.break_seed.set(seed);
    }

    pub fn take_brass_sounds(&self) -> Vec<[f32; 3]> {
        std::mem::take(&mut *self.pending_brass_sounds.borrow_mut())
    }

    fn spawn_randomized_fragments(&self, origin: [f32; 3], count: usize, mut kind_fn: impl FnMut(usize) -> DebrisKind) {
        let mut frags = self.debris_fragments.borrow_mut();
        let mut seed = self.break_seed.get();
        let mut next_unit = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 16) & 0x7fff) as f32 / 32767.0) - 0.5
        };
        for i in 0..count {
            if frags.len() >= 128 {
                frags.remove(0);
            }
            let z_off = (next_unit() * 4.0) + 3.0;
            let vx = (next_unit() * 2.0) * 400.0;
            let vy = (next_unit() * 2.0) * 400.0;
            let vz = (next_unit() * 2.0) * 400.0 + 300.0;
            let ttl = (next_unit() + 0.5) * 3.0 + 5.0;
            frags.push(DebrisFragment {
                kind: kind_fn(i),
                pos: [origin[0], origin[1], origin[2] + z_off],
                vel: [vx, vy, vz],
                angles: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                avel: [next_unit() * 360.0, next_unit() * 360.0, next_unit() * 360.0],
                ttl,
                trail_accum: 0.06,
                bounced_once: false,
            });
        }
        self.break_seed.set(seed);
    }

    /// Spawn player gib fragments (`PlayerDie` `0x10116d40`, `ClientSpawnRandomizedModelFragments` `0x100178f0`).
    pub fn spawn_player_gibs(&self, feet: [f32; 3]) {
        let n = self.gib_models.len();
        if n == 0 {
            return;
        }
        let origin = [feet[0], feet[1], feet[2] + 24.0];
        self.spawn_randomized_fragments(origin, 6, |i| DebrisKind::Gib(i % n));
    }

    /// Spawn `PulserRibbon` curved sprite and project media `0x14` surface mark (`radius = 16.0`)
    /// when `frame % 3 != 0`, matching `ClientSpawnRandomCurvedSpriteAndMark` (`0x10017ef0`).
    pub fn spawn_pulser_ribbon_and_mark(
        &mut self,
        start: [f32; 3],
        end: [f32; 3],
        normal: [f32; 3],
        time_sec: f32,
    ) {
        self.spawn_world_effect(WorldEffectKind::PulserRibbon, start, Some(end), time_sec);
        let counter = self.break_seed.get().wrapping_add(1);
        self.break_seed.set(counter);
        if counter % 3 != 0 {
            self.project_surface_mark(end, normal, 16.0, SurfaceMarkKind::Bullet, [1.0; 4]);
        }
    }

    /// Spawn a precached world effector (`tele_out`, `player_spawn`, `ShockWave`, `PulserRibbon`, `BloodTrail0/1`).
    pub fn spawn_world_effect(
        &self,
        kind: WorldEffectKind,
        pos: [f32; 3],
        end_pos: Option<[f32; 3]>,
        time_sec: f32,
    ) {
        if kind == WorldEffectKind::PulserRibbon {
            let Some(end) = end_pos else { return; };
            let Some((spec, frames)) = self.impact_anims.pulser_ribbon.as_ref() else { return; };
            let dx = end[0] - pos[0];
            let dy = end[1] - pos[1];
            let dz = end[2] - pos[2];
            let len = (dx * dx + dy * dy + dz * dz).sqrt();
            if len <= 1e-4 {
                return;
            }
            let dir = [dx / len, dy / len, dz / len];
            let p1 = [pos[0] + dir[0] * (len * 0.5), pos[1] + dir[1] * (len * 0.5), pos[2] + dir[2] * (len * 0.5)];
            let p2 = [pos[0] + dir[0] * (len * 0.25), pos[1] + dir[1] * (len * 0.25), pos[2] + dir[2] * (len * 0.25)];
            let ref_up = if dir[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            let rx = dir[1] * ref_up[2] - dir[2] * ref_up[1];
            let ry = dir[2] * ref_up[0] - dir[0] * ref_up[2];
            let rz = dir[0] * ref_up[1] - dir[1] * ref_up[0];
            let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
            let right = [rx / rlen, ry / rlen, rz / rlen];
            let up = [
                right[1] * dir[2] - right[2] * dir[1],
                right[2] * dir[0] - right[0] * dir[2],
                right[0] * dir[1] - right[1] * dir[0],
            ];
            let mut seed = self.break_seed.get();
            let mut next_u01 = || -> f32 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 16) & 0x7fff) as f32 / 32767.0
            };
            let a1 = (next_u01() * 2.0 - 1.0) * std::f32::consts::TAU;
            let a2 = (next_u01() * 2.0 - 1.0) * std::f32::consts::TAU;
            let (s1, c1) = a1.sin_cos();
            let (s2, c2) = a2.sin_cos();
            let n1 = [right[0] * c1 + up[0] * s1, right[1] * c1 + up[1] * s1, right[2] * c1 + up[2] * s1];
            let n2 = [right[0] * c2 + up[0] * s2, right[1] * c2 + up[1] * s2, right[2] * c2 + up[2] * s2];
            let v1 = std::array::from_fn(|i| n1[i] * (next_u01() * 140.0 + 12.0));
            let v2 = std::array::from_fn(|i| n2[i] * (12.0 - next_u01() * 140.0));
            self.break_seed.set(seed);
            let mut curved = self.curved_effects.borrow_mut();
            if curved.len() >= 128 {
                curved.remove(0);
            }
            curved.push(CurvedSpriteEffect {
                p0: pos,
                p3: end,
                p1,
                p2,
                v1,
                v2,
                start_time: time_sec,
                duration: 0.15,
                radius: 1.5,
                radius_rate: 1.5,
                color: [0.988_235, 0.988_235, 0.988_235, 1.0],
                frames: frames.clone(),
                blend_src: spec.blend_src,
                blend_dst: spec.blend_dst,
                flags: 8,
                u_scale: 1.0,
            });
            return;
        }
        if kind == WorldEffectKind::ShockWave {
            let Some((spec, frames)) = self.impact_anims.shock_wave.as_ref() else { return; };
            let mut effects = self.world_effects.borrow_mut();
            for dir in SHOCKWAVE_DIRS {
                let dlen = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
                if dlen < 1e-4 {
                    continue;
                }
                let vel = [dir[0] / dlen * 1250.0, dir[1] / dlen * 1250.0, dir[2] / dlen * 1250.0];
                if effects.len() >= 256 {
                    effects.remove(0);
                }
                effects.push(MovingWorldEffect {
                    inst: PolyBlendInstance {
                        origin: pos,
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: time_sec,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                    },
                    vel: Some(vel),
                });
            }
            return;
        }
        let anim = match kind {
            WorldEffectKind::TeleOut => self.impact_anims.tele_out.as_ref(),
            WorldEffectKind::PlayerSpawn => self.impact_anims.player_spawn.as_ref(),
            WorldEffectKind::ShockWave | WorldEffectKind::PulserRibbon => unreachable!(),
            WorldEffectKind::BloodTrail => {
                if self.impact_anims.blood_trail.is_empty() {
                    None
                } else {
                    let idx = (pos[0].to_bits() as usize) % self.impact_anims.blood_trail.len();
                    Some(&self.impact_anims.blood_trail[idx])
                }
            }
        };
        let Some((spec, frames)) = anim else { return; };
        let mut effects = self.world_effects.borrow_mut();
        if effects.len() >= 256 {
            effects.remove(0);
        }
        effects.push(MovingWorldEffect {
            inst: PolyBlendInstance {
                origin: pos,
                end_origin: end_pos,
                spec: spec.clone(),
                frames: frames.clone(),
                start_time: time_sec,
                is_sky: false,
                sky_sun_dir: false,
                attached_lift: None,
                attached_rotator: None,
                targetname: None,
                enabled: true,
            },
            vel: None,
        });
    }

    /// Trigger the `ScreenBlood0.ses` (`0x16`) fullscreen hit overlay.
    pub fn trigger_screen_blood(&self, time_sec: f32) {
        if self.impact_anims.screen_blood.is_some() {
            self.screen_blood_until.set(time_sec + 0.45);
        }
    }

    /// Project a surface decal onto world BSP faces (`ClientProjectSurfaceMark` `0x1000ad30`,
    /// `ProjectClippedDecalOntoWorld` `0x10128cd0`).
    pub fn project_surface_mark(
        &self,
        origin: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        kind: SurfaceMarkKind,
        color: [f32; 4],
    ) {
        if radius <= 0.0 {
            return;
        }
        let tex_id = match kind {
            SurfaceMarkKind::Bullet => self.impact_anims.mark_bullet,
            SurfaceMarkKind::Burn => self.impact_anims.mark_burn,
            SurfaceMarkKind::Blood => self.impact_anims.mark_blood,
            SurfaceMarkKind::Oil => self.impact_anims.mark_oil,
            SurfaceMarkKind::HyperBlaster => self.impact_anims.mark_hb,
        };
        if tex_id == 0 {
            return;
        }
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let n = if len > 1e-4 {
            [normal[0] / len, normal[1] / len, normal[2] / len]
        } else {
            [0.0, 0.0, 1.0]
        };
        let ref_up = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let rx = ref_up[1] * n[2] - ref_up[2] * n[1];
        let ry = ref_up[2] * n[0] - ref_up[0] * n[2];
        let rz = ref_up[0] * n[1] - ref_up[1] * n[0];
        let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
        let right = [rx / rlen, ry / rlen, rz / rlen];
        let up = [
            n[1] * right[2] - n[2] * right[1],
            n[2] * right[0] - n[0] * right[2],
            n[0] * right[1] - n[1] * right[0],
        ];
        let extent = [
            right[0].abs() * radius + up[0].abs() * radius + n[0].abs() * 20.0,
            right[1].abs() * radius + up[1].abs() * radius + n[1].abs() * 20.0,
            right[2].abs() * radius + up[2].abs() * radius + n[2].abs() * 20.0,
        ];
        let box_min = [origin[0] - extent[0], origin[1] - extent[1], origin[2] - extent[2]];
        let box_max = [origin[0] + extent[0], origin[1] + extent[1], origin[2] + extent[2]];
        let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let planes: [([f32; 3], f32); 6] = [
            (right, dot3(right, origin) - radius),
            ([-right[0], -right[1], -right[2]], -dot3(right, origin) - radius),
            (up, dot3(up, origin) - radius),
            ([-up[0], -up[1], -up[2]], -dot3(up, origin) - radius),
            (n, dot3(n, origin) - 32.0),
            ([-n[0], -n[1], -n[2]], -dot3(n, origin) - 20.0),
        ];
        let clip_poly = |poly: Vec<[f32; 3]>, pn: [f32; 3], pd: f32| -> Vec<[f32; 3]> {
            let mut out = Vec::new();
            let count = poly.len();
            if count < 3 { return out; }
            for i in 0..count {
                let a = poly[i];
                let b = poly[(i + 1) % count];
                let da = dot3(pn, a) - pd;
                let db = dot3(pn, b) - pd;
                if da >= 0.0 {
                    out.push(a);
                }
                if (da >= 0.0) != (db >= 0.0) {
                    let t = (da / (da - db)).clamp(0.0, 1.0);
                    out.push([
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                    ]);
                }
            }
            out
        };
        let inv_2r = 0.5 / radius;
        let mut polygons: Vec<SurfaceMarkPoly> = Vec::new();
        let time_now = self.last_time.get();
        for surf in &self.surfaces {
            if surf.blend != SurfaceBlend::Opaque {
                continue;
            }
            if let Some(bidx) = surf.breakable
                && self.breakables.get(bidx).is_none_or(|b| b.broken)
            {
                continue;
            }
            let lift_shift = surf.mover.and_then(|midx| self.lifts.get(midx))
                .map_or([0.0; 3], Lift::translation);
            if surf.rotator.is_none() {
                let smin = [surf.bounds_min[0] + lift_shift[0], surf.bounds_min[1] + lift_shift[1], surf.bounds_min[2] + lift_shift[2]];
                let smax = [surf.bounds_max[0] + lift_shift[0], surf.bounds_max[1] + lift_shift[1], surf.bounds_max[2] + lift_shift[2]];
                if smax[0] < box_min[0] || smin[0] > box_max[0]
                    || smax[1] < box_min[1] || smin[1] > box_max[1]
                    || smax[2] < box_min[2] || smin[2] > box_max[2]
                {
                    continue;
                }
            }
            let xform_pos = |p: [f32; 3]| -> [f32; 3] {
                let mut v = [p[0] + lift_shift[0], p[1] + lift_shift[1], p[2] + lift_shift[2]];
                if let Some(rot) = surf.rotator.and_then(|ridx| self.rotators.get(ridx)) {
                    let rel = [v[0] - rot.origin[0], v[1] - rot.origin[1], v[2] - rot.origin[2]];
                    let r = rot.rotate_vector(rel, time_now, false);
                    v = [rot.origin[0] + r[0], rot.origin[1] + r[1], rot.origin[2] + r[2]];
                }
                v
            };
            for tri in surf.indices.chunks_exact(3) {
                let p0 = xform_pos(surf.vertices[tri[0] as usize].position);
                let p1 = xform_pos(surf.vertices[tri[1] as usize].position);
                let p2 = xform_pos(surf.vertices[tri[2] as usize].position);
                let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                let nx = e1[1] * e2[2] - e1[2] * e2[1];
                let ny = e1[2] * e2[0] - e1[0] * e2[2];
                let nz = e1[0] * e2[1] - e1[1] * e2[0];
                let nlen = (nx * nx + ny * ny + nz * nz).sqrt();
                if nlen <= 1e-4 { continue; }
                let fnm = [nx / nlen, ny / nlen, nz / nlen];
                if dot3(fnm, n) < 0.1 { continue; }
                let mut poly = vec![p0, p1, p2];
                for &(pn, pd) in &planes {
                    poly = clip_poly(poly, pn, pd);
                    if poly.len() < 3 { break; }
                }
                if poly.len() >= 3 {
                    poly.truncate(10);
                    let rot_ref = surf.rotator.and_then(|ridx| self.rotators.get(ridx));
                    let verts = poly
                        .into_iter()
                        .map(|p| {
                            let d = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
                            let u = dot3(d, right) * inv_2r + 0.5;
                            let v = dot3(d, up) * inv_2r + 0.5;
                            let mut wp = [p[0] + fnm[0] * 0.25, p[1] + fnm[1] * 0.25, p[2] + fnm[2] * 0.25];
                            if let Some(rot) = rot_ref {
                                let local = rot.local_point(wp, time_now);
                                wp = [rot.origin[0] + local[0], rot.origin[1] + local[1], rot.origin[2] + local[2]];
                            }
                            if surf.mover.is_some() {
                                wp = [wp[0] - lift_shift[0], wp[1] - lift_shift[1], wp[2] - lift_shift[2]];
                            }
                            (wp, [u, v])
                        })
                        .collect();
                    polygons.push(SurfaceMarkPoly {
                        mover: surf.mover,
                        rotator: surf.rotator,
                        verts,
                    });
                }
            }
        }
        if polygons.is_empty() {
            let c = [origin[0] + n[0] * 0.25, origin[1] + n[1] * 0.25, origin[2] + n[2] * 0.25];
            polygons.push(SurfaceMarkPoly {
                mover: None,
                rotator: None,
                verts: vec![
                    ([c[0] - right[0] * radius - up[0] * radius, c[1] - right[1] * radius - up[1] * radius, c[2] - right[2] * radius - up[2] * radius], [0.0, 0.0]),
                    ([c[0] + right[0] * radius - up[0] * radius, c[1] + right[1] * radius - up[1] * radius, c[2] + right[2] * radius - up[2] * radius], [1.0, 0.0]),
                    ([c[0] + right[0] * radius + up[0] * radius, c[1] + right[1] * radius + up[1] * radius, c[2] + right[2] * radius + up[2] * radius], [1.0, 1.0]),
                    ([c[0] - right[0] * radius + up[0] * radius, c[1] - right[1] * radius + up[1] * radius, c[2] - right[2] * radius + up[2] * radius], [0.0, 1.0]),
                ],
            });
        }
        let mut marks = self.surface_marks.borrow_mut();
        if marks.len() >= 128 {
            marks.remove(0);
        }
        marks.push(SurfaceMark {
            origin,
            polygons,
            tex_id,
            color,
            spawn_time: self.last_time.get(),
            lifetime: 15.0,
            fade_alpha_only: true,
        });
    }

    /// Sample `SLightGrid` + active `dlights` (`SampleWorldAndDynamicLightingAtPoint` `0x20049420`).
    fn sample_light_grid_and_dlights(
        &self,
        pos: [f32; 3],
        dlights: &[([f32; 3], f32, [f32; 3])],
    ) -> ([f32; 3], [f32; 3], [f32; 3]) {
        self.sample_light_grid_and_dlights_scaled(pos, dlights, 0.5, 1.0)
    }

    fn sample_light_grid_and_dlights_scaled(
        &self,
        pos: [f32; 3],
        dlights: &[([f32; 3], f32, [f32; 3])],
        ambient_scale: f32,
        direct_scale: f32,
    ) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let (mut amb, mut dir_col, mut ldir) = if let Some(grid) = &self.light_grid {
            let mut idx = [0usize; 3];
            let mut step = [1usize; 3];
            let mut frac = [0.0f32; 3];
            for i in 0..3 {
                let v = (pos[i] - grid.origin[i]) * grid.inv_size[i];
                let fl = v.floor() as isize;
                frac[i] = (v - fl as f32).clamp(0.0, 1.0);
                if fl < 0 {
                    idx[i] = 0;
                    step[i] = if grid.dims[i] > 1 { 1 } else { 0 };
                } else if fl as usize >= grid.dims[i].saturating_sub(1) {
                    idx[i] = grid.dims[i].saturating_sub(1);
                    step[i] = 0;
                } else {
                    idx[i] = fl as usize;
                }
            }
            let sy = grid.dims[0];
            let sz = grid.dims[0] * grid.dims[1];
            let mut a = [0.0f32; 3];
            let mut d = [0.0f32; 3];
            let mut dv = [0.0f32; 3];
            let mut total_w = 0.0f32;
            for corner in 0..8usize {
                let mut w = 1.0f32;
                let mut ci = idx[0] + idx[1] * sy + idx[2] * sz;
                for axis in 0..3 {
                    if (corner & (1 << axis)) != 0 {
                        w *= frac[axis];
                        ci += match axis { 0 => step[0], 1 => step[1] * sy, _ => step[2] * sz };
                    } else {
                        w *= 1.0 - frac[axis];
                    }
                }
                if let Some(p) = grid.points.get(ci)
                    && (p[0] as u16 + p[1] as u16 + p[2] as u16) != 0
                {
                    total_w += w;
                    for k in 0..3 {
                        a[k] += (p[k] as f32) * w;
                        d[k] += (p[k + 3] as f32) * w;
                    }
                    let lat = (p[6] as f32 / 255.0) * std::f32::consts::TAU;
                    let lng = (p[7] as f32 / 255.0) * std::f32::consts::TAU;
                    dv[0] += lng.cos() * lat.sin() * w;
                    dv[1] += lng.sin() * lat.sin() * w;
                    dv[2] += lat.cos() * w;
                }
            }
            if total_w > 0.0 && total_w < 0.99 {
                let inv = 1.0 / total_w;
                for k in 0..3 {
                    a[k] *= inv;
                    d[k] *= inv;
                }
            }
            // r_AmbientLightScale, r_DirectLightScale (normalized to 0..1)
            for k in 0..3 {
                a[k] = (a[k] * ambient_scale + 32.0) / 255.0;
                d[k] = (d[k] * direct_scale) / 255.0;
            }
            let dlen = (dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2]).sqrt();
            let dir_n = if dlen > 1e-4 {
                [dv[0] / dlen, dv[1] / dlen, dv[2] / dlen]
            } else {
                self.sun_dir
            };
            (a, d, dir_n)
        } else {
            ([0.35, 0.35, 0.35], [0.65, 0.65, 0.62], self.sun_dir)
        };
        let d_mag = (dir_col[0] * dir_col[0] + dir_col[1] * dir_col[1] + dir_col[2] * dir_col[2]).sqrt();
        let mut weighted_dir = [ldir[0] * d_mag, ldir[1] * d_mag, ldir[2] * d_mag];
        for &(lpos, lrad, lcol) in dlights {
            let d = [lpos[0] - pos[0], lpos[1] - pos[1], lpos[2] - pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let clamped = dist.max(16.0);
            let contrib = (lrad * lrad * 16.0) / (clamped * clamped) / 255.0;
            if dist > 1e-4 {
                for k in 0..3 {
                    dir_col[k] += lcol[k] * contrib;
                    weighted_dir[k] += (d[k] / dist) * contrib;
                }
            }
        }
        let wlen = (weighted_dir[0] * weighted_dir[0] + weighted_dir[1] * weighted_dir[1] + weighted_dir[2] * weighted_dir[2]).sqrt();
        if wlen > 1e-4 {
            ldir = [weighted_dir[0] / wlen, weighted_dir[1] / wlen, weighted_dir[2] / wlen];
        }
        for k in 0..3 {
            amb[k] = amb[k].clamp(0.0, 1.0);
            dir_col[k] = dir_col[k].clamp(0.0, 1.0);
        }
        (amb, dir_col, ldir)
    }

    pub fn ground_surface_material(&self, feet: [f32; 3]) -> Option<SurfaceMaterial> {
        let start = [feet[0], feet[1], feet[2] + 2.0];
        let end = [feet[0], feet[1], feet[2] - 24.0];
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 0.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, 4.0];
        let mut best_frac = 1.0f32;
        let mut best_tex = None;
        if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
            start, end, min, max, self.first_node, CONTENTS_SOLID_MASK,
        ) {
            if hit.fraction < best_frac {
                best_frac = hit.fraction;
                best_tex = tex;
            }
        }
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max)
                && hit.fraction < best_frac
            {
                best_frac = hit.fraction;
                best_tex = None;
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let ls = std::array::from_fn(|i| start[i] - shift[i]);
            let le = std::array::from_fn(|i| end[i] - shift[i]);
            if let Ok((hit, tex)) = self.collision.trace_world_brush_texture_info(
                ls, le, min, max, lift.first_node, CONTENTS_SOLID_MASK,
            ) {
                if hit.fraction < best_frac {
                    best_frac = hit.fraction;
                    best_tex = tex;
                }
            }
        }
        best_tex
            .and_then(|ti| usize::try_from(ti).ok())
            .and_then(|idx| self.surface_materials.get(idx).copied().flatten())
    }

    pub fn take_rotator_sounds(&mut self) -> (Vec<(String, [f32; 3])>, Vec<(String, [f32; 3])>) {
        let one_shots = std::mem::take(&mut self.rotator_one_shots);
        let loops = self.rotators.iter().filter_map(|rot| {
            let path = if rot.active {
                rot.sounds.sound_run.as_ref()
            } else {
                rot.sounds.sound_idle.as_ref()
            }?;
            Some((path.clone(), rot.origin))
        }).collect();
        (one_shots, loops)
    }

    /// Advance each lift once, triggered by and carrying all living actors.
    pub fn step_lifts(&mut self, feet: &mut [f32; 3], velocity: &mut [f32; 3], dt: f32) -> DoorSounds {
        if !dt.is_finite() || dt <= 0.0 { return DoorSounds::default(); }
        let collision = &self.collision;
        let first_node = self.first_node;
        let mut actors: Vec<(&mut [f32; 3], &mut [f32; 3])> = vec![(feet, velocity)];
        actors.extend(self.bots.iter_mut().filter(|bot| bot.health > 0)
            .map(|bot| (&mut bot.feet, &mut bot.velocity)));
        let mut sounds = DoorSounds::default();
        let mut triggered_targets: Vec<String> = Vec::new();
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                let set_leg_from = |lift: &mut Lift| {
                    let after_idx = (lift.waypoint_idx + 1) % lift.waypoints.len();
                    let cur_wp = lift.waypoints[lift.waypoint_idx].pos;
                    let next_wp = lift.waypoints[after_idx].pos;
                    let delta = [next_wp[0] - cur_wp[0], next_wp[1] - cur_wp[1], next_wp[2] - cur_wp[2]];
                    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt().max(1.0);
                    lift.direction = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
                    lift.distance = dist;
                    lift.offset = 0.0;
                };
                let depart_from_current = |lift: &mut Lift| {
                    let prev_idx = lift.waypoint_idx;
                    let next_idx = (prev_idx + 1) % lift.waypoints.len();
                    if lift.waypoints[next_idx].teleport {
                        let tp = lift.waypoints[next_idx].pos;
                        let step_delta = [
                            tp[0] - lift.waypoints[prev_idx].pos[0],
                            tp[1] - lift.waypoints[prev_idx].pos[1],
                            tp[2] - lift.waypoints[prev_idx].pos[2],
                        ];
                        lift.bounds_min = std::array::from_fn(|i| lift.bounds_min[i] + step_delta[i]);
                        lift.bounds_max = std::array::from_fn(|i| lift.bounds_max[i] + step_delta[i]);
                        lift.waypoint_idx = next_idx;
                    }
                    set_leg_from(lift);
                };
                let center = [
                    (lift.bounds_min[0] + lift.bounds_max[0]) * 0.5 + lift.direction[0] * lift.offset,
                    (lift.bounds_min[1] + lift.bounds_max[1]) * 0.5 + lift.direction[1] * lift.offset,
                    (lift.bounds_min[2] + lift.bounds_max[2]) * 0.5 + lift.direction[2] * lift.offset,
                ];
                if lift.waypoint_wait > 0.0 {
                    lift.waypoint_wait = (lift.waypoint_wait - dt).max(0.0);
                    if lift.waypoint_wait == 0.0 {
                        depart_from_current(lift);
                        if let Some(path) = &lift.sounds.sound_start {
                            sounds.one_shots.push((path.clone(), center));
                        }
                    } else if let Some(path) = &lift.sounds.sound_idle {
                        sounds.active_loops.push((path.clone(), center));
                    }
                } else {
                    let old = lift.offset;
                    lift.offset = (old + lift.speed * dt).min(lift.distance);
                    if lift.offset >= lift.distance {
                        let prev_idx = lift.waypoint_idx;
                        let dest_idx = (prev_idx + 1) % lift.waypoints.len();
                        let step_delta = [
                            lift.waypoints[dest_idx].pos[0] - lift.waypoints[prev_idx].pos[0],
                            lift.waypoints[dest_idx].pos[1] - lift.waypoints[prev_idx].pos[1],
                            lift.waypoints[dest_idx].pos[2] - lift.waypoints[prev_idx].pos[2],
                        ];
                        lift.bounds_min = std::array::from_fn(|i| lift.bounds_min[i] + step_delta[i]);
                        lift.bounds_max = std::array::from_fn(|i| lift.bounds_max[i] + step_delta[i]);
                        lift.waypoint_idx = dest_idx;
                        let wait = lift.waypoints[dest_idx].wait;
                        if wait > 0.0 {
                            lift.offset = 0.0;
                            lift.waypoint_wait = wait;
                            if let Some(path) = &lift.sounds.sound_stop {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        } else {
                            depart_from_current(lift);
                            if let Some(path) = &lift.sounds.sound_start {
                                sounds.one_shots.push((path.clone(), center));
                            }
                        }
                    } else if let Some(path) = &lift.sounds.sound_run {
                        sounds.active_loops.push((path.clone(), center));
                    }
                }
                continue;
            }
            let top = lift.bounds_max[2] - 1.0 + lift.offset;
            let trigger = actors.iter().any(|(feet, _)| feet[0] + PLAYER_RADIUS >= lift.trigger_min[0]
                && feet[0] - PLAYER_RADIUS <= lift.trigger_max[0]
                && feet[1] + PLAYER_RADIUS >= lift.trigger_min[1]
                && feet[1] - PLAYER_RADIUS <= lift.trigger_max[1]
                && feet[2] <= lift.trigger_max[2]
                && feet[2] + PLAYER_HEIGHT >= lift.trigger_min[2]);
            let waiting = matches!(lift.phase, LiftPhase::Waiting(_));
            let previous_phase = lift.phase;
            match lift.phase {
                LiftPhase::Bottom if trigger => lift.phase = LiftPhase::Up,
                LiftPhase::Down if trigger && lift.automatic => lift.phase = LiftPhase::Up,
                LiftPhase::Waiting(_) if trigger && lift.automatic => lift.phase = LiftPhase::Waiting(3.0),
                LiftPhase::Waiting(t) if t <= dt => lift.phase = LiftPhase::Down,
                LiftPhase::Waiting(t) => lift.phase = LiftPhase::Waiting(t - dt),
                _ => {}
            }
            let old = lift.offset;
            match lift.phase {
                LiftPhase::Up => {
                    lift.offset = (old + lift.speed * dt).min(lift.distance);
                    if lift.offset >= lift.distance { lift.phase = LiftPhase::Waiting(3.0); }
                }
                LiftPhase::Down if !waiting => {
                    lift.offset = (old - lift.speed * dt).max(0.0);
                    if lift.offset <= 0.0 { lift.phase = LiftPhase::Bottom; }
                }
                _ => {}
            }
            let (bounds_min, bounds_max, direction) = (lift.bounds_min, lift.bounds_max, lift.direction);
            let motion = |feet: &[f32; 3], velocity: &[f32; 3], offset: f32| {
                let overlaps = feet[0] + PLAYER_RADIUS >= bounds_min[0]
                    && feet[0] - PLAYER_RADIUS <= bounds_max[0]
                    && feet[1] + PLAYER_RADIUS >= bounds_min[1]
                    && feet[1] - PLAYER_RADIUS <= bounds_max[1];
                let riding = direction == [0.0, 0.0, 1.0] && overlaps && velocity[2] <= 0.0
                    && feet[2] >= top - 2.0 && feet[2] <= top - 0.7;
                let caught = direction == [0.0, 0.0, 1.0] && overlaps && offset > old
                    && feet[2] >= top - 2.0 && feet[2] <= top + offset - old;
                let z = if riding { feet[2] + offset - old } else { feet[2].max(top - 0.95 + offset - old) };
                (riding || caught, z)
            };
            // Do not carry a rider into static world geometry. The preview
            // reverses instead of modeling the original crush/damage behavior.
            if lift.offset > old {
                let blocked = actors.iter().any(|(feet, velocity)| {
                    let (carried, carried_z) = motion(feet, velocity, lift.offset);
                    carried && [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dx|
                    [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS].into_iter().any(|dy| {
                        let point = [feet[0] + dx, feet[1] + dy, carried_z + PLAYER_HEIGHT - 1.0];
                        collision.find_point_leaf(point, first_node).ok()
                            .and_then(|leaf| collision.point_contents_in_leaf(leaf, point).ok())
                            .is_some_and(|contents| contents & CONTENTS_SOLID_MASK != 0)
                    }))
                });
                if blocked {
                    lift.offset = old;
                    lift.phase = LiftPhase::Down;
                }
            }
            for (feet, velocity) in &mut actors {
                let (carried, carried_z) = motion(feet, velocity, lift.offset);
                if carried {
                    feet[2] = carried_z;
                    velocity[2] = 0.0;
                }
            }
            let center = std::array::from_fn(|i| {
                (lift.bounds_min[i] + lift.bounds_max[i]) * 0.5 + lift.direction[i] * lift.offset
            });
            let was_moving = matches!(previous_phase, LiftPhase::Up | LiftPhase::Down);
            let moving = matches!(lift.phase, LiftPhase::Up | LiftPhase::Down);
            let moved = lift.offset != old;
            // Automatic sliding doors dispatch start on opening from Bottom and stop on closing to Bottom.
            // Triggered elevators/platforms (!lift.automatic) also dispatch start/stop at the top endpoint.
            let started_now = (previous_phase == LiftPhase::Bottom && (moving || moved))
                || (!lift.automatic && waiting && matches!(lift.phase, LiftPhase::Down));
            let stopped_now = (lift.phase == LiftPhase::Bottom && (was_moving || moved))
                || (!lift.automatic && previous_phase == LiftPhase::Up && matches!(lift.phase, LiftPhase::Waiting(_)));
            sounds.started |= started_now;
            sounds.moving |= moving;
            sounds.stopped |= stopped_now;
            if started_now {
                if let Some(path) = &lift.sounds.sound_start {
                    sounds.one_shots.push((path.clone(), center));
                }
            }
            if stopped_now {
                if let Some(path) = &lift.sounds.sound_stop {
                    sounds.one_shots.push((path.clone(), center));
                }
            }
            let loop_sound = if moving {
                lift.sounds.sound_run.as_ref()
            } else {
                lift.sounds.sound_idle.as_ref()
            };
            if let Some(path) = loop_sound {
                sounds.active_loops.push((path.clone(), center));
            }
            let door_open = match lift.phase {
                LiftPhase::Bottom => (lift.spawnflags & 1) != 0,
                _ => true,
            };
            if door_open != lift.portal_open {
                lift.portal_open = door_open;
                if let Some((a1, a2)) = lift.portal_areas {
                    self.area_portals.set_portal(a1, a2, door_open);
                }
            }
            if let Some(target) = &lift.target {
                let sf = lift.spawnflags;
                let fire_open_start = started_now && lift.phase == LiftPhase::Up && ((sf & 0x8000 != 0) || (sf & 0xf000 == 0));
                let fire_close_start = started_now && lift.phase == LiftPhase::Down && (sf & 0x4000 != 0);
                let fire_open_end = stopped_now && matches!(lift.phase, LiftPhase::Waiting(_)) && (sf & 0x2000 != 0);
                let fire_close_end = stopped_now && lift.phase == LiftPhase::Bottom && (sf & 0x1000 != 0);
                if fire_open_start || fire_close_start || fire_open_end || fire_close_end {
                    triggered_targets.push(target.clone());
                }
            }
        }
        for target in triggered_targets {
            self.trigger_targets(&target);
        }
        sounds
    }

    pub fn point_solid(&self, point: [f32; 3]) -> bool {
        (self.point_contents(point) & CONTENTS_SOLID_MASK) != 0
    }

    /// Damage an unbroken `func_breakable` along a ray, toggling any targeted `light` styles on break.
    pub fn damage_breakable_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<([f32; 3], bool)> {
        if damage <= 0 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let mut best: Option<(usize, f32)> = None;
        for (idx, brk) in self.breakables.iter().enumerate() {
            if brk.broken { continue; }
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                if dir[axis].abs() < 1e-6 {
                    if start[axis] < brk.bounds_min[axis] || start[axis] > brk.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / dir[axis];
                    let mut t1 = (brk.bounds_min[axis] - start[axis]) * inv;
                    let mut t2 = (brk.bounds_max[axis] - start[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && best.is_none_or(|(_, bt)| tmin < bt) {
                best = Some((idx, tmin));
            }
        }
        let (idx, t) = best?;
        if self.trace_ray(start, dir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + dir[0] * t, start[1] + dir[1] * t, start[2] + dir[2] * t];
        let brk = &mut self.breakables[idx];
        brk.health -= damage as f32;
        let broke_now = brk.health <= 0.0;
        let center = [
            (brk.bounds_min[0] + brk.bounds_max[0]) * 0.5,
            (brk.bounds_min[1] + brk.bounds_max[1]) * 0.5,
            (brk.bounds_min[2] + brk.bounds_max[2]) * 0.5,
        ];
        let debris_count = brk.debris_count.min(16);
        let mut break_target: Option<String> = None;
        if broke_now {
            brk.broken = true;
            brk.respawn_timer = brk.respawn_time;
            self.last_break_sound = brk.sound_start.clone();
            break_target = brk.target.clone();
        }
        if broke_now && debris_count > 0 {
            let spawn_origin = if self.point_solid(center) {
                [hit_pos[0] - dir[0] * 4.0, hit_pos[1] - dir[1] * 4.0, hit_pos[2] - dir[2] * 4.0]
            } else {
                center
            };
            // ClientSpawnRandomizedModelFragments (0x100178f0) + ClientSpawnType6ModelFragment (0x100176b0).
            self.spawn_randomized_fragments(spawn_origin, debris_count, |_| DebrisKind::Debris);
        }
        if let Some(target) = break_target {
            self.trigger_targets(&target);
        }
        Some((hit_pos, broke_now))
    }

    /// Damage a shootable `func_button` (`health > 0`) along a ray (`ButtonKilledCallback` `0x1006d190`).
    pub fn damage_button_ray(
        &mut self,
        start: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        damage: i32,
    ) -> Option<[f32; 3]> {
        if damage <= 0 || !max_dist.is_finite() || max_dist <= 0.0 {
            return None;
        }
        let mut best: Option<(usize, f32)> = None;
        for (idx, trig) in self.effect_triggers.iter().enumerate() {
            if !trig.is_button || trig.max_health <= 0.0 {
                continue;
            }
            if trig.once && trig.fired {
                continue;
            }
            let mut tmin = 0.0f32;
            let mut tmax = max_dist;
            let mut hit = true;
            for axis in 0..3 {
                if dir[axis].abs() < 1e-6 {
                    if start[axis] < trig.bounds_min[axis] || start[axis] > trig.bounds_max[axis] {
                        hit = false;
                        break;
                    }
                } else {
                    let inv = 1.0 / dir[axis];
                    let mut t1 = (trig.bounds_min[axis] - start[axis]) * inv;
                    let mut t2 = (trig.bounds_max[axis] - start[axis]) * inv;
                    if t1 > t2 { std::mem::swap(&mut t1, &mut t2); }
                    tmin = tmin.max(t1);
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        hit = false;
                        break;
                    }
                }
            }
            if hit && best.is_none_or(|(_, bt)| tmin < bt) {
                best = Some((idx, tmin));
            }
        }
        let (idx, t) = best?;
        if self.trace_ray(start, dir, t).is_some() {
            return None;
        }
        let hit_pos = [start[0] + dir[0] * t, start[1] + dir[1] * t, start[2] + dir[2] * t];
        let now = self.rotator_time;
        let trig = &mut self.effect_triggers[idx];
        trig.health -= damage as f32;
        if trig.health <= 0.0 {
            trig.health = trig.max_health;
            if now >= trig.next_fire_time {
                if trig.once {
                    trig.fired = true;
                } else {
                    trig.next_fire_time = now + trig.wait;
                }
                let target = trig.target.clone();
                let delay = trig.delay;
                if delay > 0.0 {
                    self.pending_triggers.push(PendingTrigger {
                        target,
                        fire_time: now + delay,
                    });
                } else {
                    self.trigger_targets(&target);
                }
            }
        }
        Some(hit_pos)
    }

    /// World-space `BarrelEnd` tag origin on the active first-person viewmodel (`0x26`/`0x53`),
    /// falling back to the standard forward-and-down muzzle offset if no `BarrelEnd` bone exists.
    pub fn view_weapon_barrel_world_pos(
        &self,
        active_weapon: usize,
        eye_pos: [f32; 3],
        cam_fwd: [f32; 3],
        cam_right: [f32; 3],
        cam_up: [f32; 3],
        fov: f32,
        aspect: f32,
        fire_elapsed: Option<f32>,
        release_elapsed: Option<f32>,
        shotgun_reload: bool,
    ) -> [f32; 3] {
        if let Some(Some(hand)) = self.hand_models.get(active_weapon)
            && let Some(view) = &hand.view
            && let Some(skel) = &view.mesh.skeleton
            && let Some(idx) = skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"BarrelEnd"))
        {
            let posed_local = view_weapon_posed_matrices(view, active_weapon, fire_elapsed, release_elapsed, shotgun_reload)
                .and_then(|matrices| matrices.get(idx).map(|m| [m[12], m[13], m[14]]));
            if let Some(local) = posed_local.or_else(|| skel.positions.get(idx).copied()) {
                let vx = -local[1];
                let vy = local[0];
                let vz = local[2] + view_weapon_fov_drop(fov, aspect);
                return [
                    eye_pos[0] + cam_right[0] * vx + cam_fwd[0] * vy + cam_up[0] * vz,
                    eye_pos[1] + cam_right[1] * vx + cam_fwd[1] * vy + cam_up[1] * vz,
                    eye_pos[2] + cam_right[2] * vx + cam_fwd[2] * vy + cam_up[2] * vz,
                ];
            }
        }
        [
            eye_pos[0] + cam_fwd[0] * 14.0 - cam_up[0] * 4.0,
            eye_pos[1] + cam_fwd[1] * 14.0 - cam_up[1] * 4.0,
            eye_pos[2] + cam_fwd[2] * 14.0 - cam_up[2] * 4.0,
        ]
    }

    pub fn step_breakables(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        for brk in &mut self.breakables {
            if brk.broken && brk.respawn_time > 0.0 {
                brk.respawn_timer -= dt;
                if brk.respawn_timer <= 0.0 {
                    brk.broken = false;
                    brk.health = brk.max_health;
                    brk.respawn_timer = 0.0;
                }
            }
        }
    }

    /// Break a shootable flare surface near `hit_pos` for 20 seconds, matching
    /// `ClientTriggerSurfaceEffectAtPoint` (`0x1000ab60`).
    pub fn trigger_surface_flare_at_point(&mut self, hit_pos: [f32; 3], radius: f32, time_sec: f32) -> bool {
        if !radius.is_finite() || radius <= 0.0 || !time_sec.is_finite() {
            return false;
        }
        let max_dist_sq = (radius * 2.0) * (radius * 2.0);
        let mut hit_any = false;
        for (surf_idx, surf) in self.surfaces.iter_mut().enumerate() {
            let _ = surf_idx;
            if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                continue;
            }
            let Some(flare) = &mut surf.flare else { continue };
            if flare.no_break {
                continue;
            }
            if flare.fade_start_time > 0.0 && time_sec >= flare.fade_start_time && time_sec < flare.fade_end_time {
                continue;
            }
            let dx = flare.center[0] - hit_pos[0];
            let dy = flare.center[1] - hit_pos[1];
            let dz = flare.center[2] - hit_pos[2];
            if dx * dx + dy * dy + dz * dz < max_dist_sq {
                flare.fade_start_time = time_sec;
                flare.fade_end_time = time_sec + 20.0;
                self.lightmaps_dirty.set(true);
                hit_any = true;

                let mut pos = flare.center;
                for i in 0..3 { pos[i] += flare.normal[i] * flare.offset; }
                self.break_flashes.borrow_mut().push(BreakFlash {
                    texture_id: flare.texture_id,
                    center: pos,
                    color: flare.color,
                    scale: flare.scale,
                    start_time: time_sec,
                });
                if let Some((cfg, tex)) = &self.break_spray {
                    let seed = self.break_seed.get().wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    self.break_seed.set(seed);
                    let n = flare.normal;
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                    let f = [n[0] / len, n[1] / len, n[2] / len];
                    let mut r = [-f[1], f[0], 0.0];
                    let rl = (r[0] * r[0] + r[1] * r[1]).sqrt();
                    r = if rl < 1e-4 { [0.0, 1.0, 0.0] } else { [r[0] / rl, r[1] / rl, 0.0] };
                    let u = [f[1] * r[2] - f[2] * r[1], f[2] * r[0] - f[0] * r[2], f[0] * r[1] - f[1] * r[0]];
                    let mut spray = ParticleSprayInstance::new(pos, 0.0, cfg.clone(), seed);
                    spray.texture_id = *tex;
                    spray.basis = Some([f, r, u]);
                    spray.dlight_start_time = Some(time_sec);
                    self.particle_sprays.borrow_mut().push(spray);
                }
            }
        }
        hit_any
    }

    /// Advance 20-second flare break/recovery fades and mark lightmaps dirty while transitioning.
    pub fn step_surface_flares(&mut self, time_sec: f32) {
        if !time_sec.is_finite() {
            return;
        }
        for surf in &mut self.surfaces {
            let Some(flare) = &mut surf.flare else { continue };
            if flare.fade_start_time <= 0.0 {
                continue;
            }
            if time_sec >= flare.fade_end_time {
                flare.fade_start_time = 0.0;
                flare.fade_end_time = 0.0;
                self.lightmaps_dirty.set(true);
            }
        }
    }

    /// Raycast against solid BSP geometry, returning the first impact point if hit.
    pub fn trace_ray(&self, start: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<[f32; 3]> {
        let step = 8.0f32;
        let steps = (max_dist / step).ceil().max(1.0) as usize;
        let mut prev = start;
        for i in 1..=steps {
            let d = (i as f32 * step).min(max_dist);
            let cur = [start[0] + dir[0] * d, start[1] + dir[1] * d, start[2] + dir[2] * d];
            if self.point_solid(cur) {
                let mut lo = prev;
                let mut hi = cur;
                for _ in 0..5 {
                    let mid = [
                        (lo[0] + hi[0]) * 0.5,
                        (lo[1] + hi[1]) * 0.5,
                        (lo[2] + hi[2]) * 0.5,
                    ];
                    if self.point_solid(mid) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                return Some(lo);
            }
            prev = cur;
        }
        None
    }

    fn resolve_spawn_feet(&self, raw: [f32; 3]) -> [f32; 3] {
        let mut feet = raw;
        for _ in 0..16 {
            if !self.box_solid(feet, PLAYER_RADIUS, PLAYER_HEIGHT) {
                break;
            }
            feet[2] += 8.0;
        }
        feet
    }

    pub fn box_contents(&self, feet: [f32; 3], radius: f32, height: f32) -> u32 {
        self.box_contents_except_rotator(feet, radius, height, None)
    }

    fn box_contents_except_rotator(&self, feet: [f32; 3], radius: f32, height: f32, excluded: Option<usize>) -> u32 {
        let min = [feet[0] - radius, feet[1] - radius, feet[2] + 1.0];
        let max = [feet[0] + radius, feet[1] + radius, feet[2] + height - 1.0];
        let mut contents = self.collision.box_contents(min, max, self.first_node).unwrap_or(0);
        if self.patch_collision.iter().any(|patch| patch.overlaps(min, max)) {
            contents |= 1;
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let local_min = std::array::from_fn(|i| min[i] - shift[i]);
            let local_max = std::array::from_fn(|i| max[i] - shift[i]);
            if (0..3).all(|i| local_max[i] > lift.bounds_min[i] && local_min[i] < lift.bounds_max[i]) {
                contents |= self.collision.box_contents(local_min, local_max, lift.first_node).unwrap_or(0);
            }
        }
        for (index, rot) in self.rotators.iter().enumerate() {
            if excluded == Some(index) { continue; }
            contents |= rotator_box_contents(&self.collision, rot, min, max, self.rotator_time);
        }
        contents
    }

    pub fn box_solid(&self, feet: [f32; 3], radius: f32, height: f32) -> bool {
        (self.box_contents(feet, radius, height) & CONTENTS_SOLID_MASK) != 0
    }

    /// Combined preview trace; rotating boxes are conservatively enclosed in
    /// local space and generated patch facet bevels are approximate.
    fn trace_player_box(&self, start: [f32; 3], end: [f32; 3], actors: &[[f32; 3]])
        -> Result<crate::renderer::formats::slv::BrushTrace, crate::renderer::formats::slv::SlvError>
    {
        let min = [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0];
        let max = [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0];
        let mut result = self.trace_world_box(start, end, min, max)?;
        for &feet in actors {
            if let Some(hit) = trace_actor_box(start, end, feet) {
                result.start_solid |= hit.start_solid;
                result.all_solid |= hit.all_solid;
                if hit.fraction < result.fraction {
                    result.fraction = hit.fraction;
                    result.normal = hit.normal;
                }
            }
        }
        Ok(result)
    }

    /// Sweep an axis-aligned box through the same approximate world geometry as players.
    pub fn trace_world_box(&self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3])
        -> Result<crate::renderer::formats::slv::BrushTrace, crate::renderer::formats::slv::SlvError>
    {
        let mut result = self.collision.trace_world_brushes(start, end, min, max, self.first_node, CONTENTS_SOLID_MASK)?;
        let mut merge = |hit: crate::renderer::formats::slv::BrushTrace| {
            result.start_solid |= hit.start_solid;
            result.all_solid |= hit.all_solid;
            if hit.fraction < result.fraction {
                result.fraction = hit.fraction;
                result.normal = hit.normal;
            }
        };
        for patch in &self.patch_collision {
            if let Some(hit) = patch.trace_box(start, end, min, max) {
                merge(crate::renderer::formats::slv::BrushTrace {
                    fraction: hit.fraction, normal: hit.normal, start_solid: false, all_solid: false,
                });
            }
        }
        for lift in &self.lifts {
            let shift = lift.translation();
            let local_start = std::array::from_fn(|i| start[i] - shift[i]);
            let local_end = std::array::from_fn(|i| end[i] - shift[i]);
            merge(self.collision.trace_world_brushes(local_start, local_end, min, max, lift.first_node, CONTENTS_SOLID_MASK)?);
        }
        for rot in &self.rotators {
            let mut local_min = [f32::INFINITY; 3];
            let mut local_max = [f32::NEG_INFINITY; 3];
            for corner in 0..8 {
                let offset = std::array::from_fn(|i| if corner & (1 << i) == 0 { min[i] } else { max[i] });
                let rotated = rot.rotate_vector(offset, self.rotator_time, true);
                for i in 0..3 {
                    local_min[i] = local_min[i].min(rotated[i]);
                    local_max[i] = local_max[i].max(rotated[i]);
                }
            }
            let local_start = rot.local_point(start, self.rotator_time);
            let local_end = rot.local_point(end, self.rotator_time);
            let mut hit = self.collision.trace_world_brushes(local_start, local_end, local_min, local_max,
                rot.first_node, CONTENTS_SOLID_MASK)?;
            hit.normal = rot.rotate_vector(hit.normal, self.rotator_time, false);
            merge(hit);
        }
        Ok(result)
    }

    /// Step player physics with gravity, jumping, ladder climbing, step-up, and BSP collision (SLV Z-up).
    pub fn step_player(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        _sprint: bool,
        pitch_deg: f32,
        dt: f32,
    ) {
        let actors: Vec<_> = self.bots.iter().filter(|bot| bot.health > 0).map(|bot| bot.feet).collect();
        self.step_player_with_actors(feet, velocity, on_ground, wish_xy, jump, _sprint, pitch_deg, dt, &actors);
    }

    fn step_player_with_actors(
        &self,
        feet: &mut [f32; 3],
        velocity: &mut [f32; 3],
        on_ground: &mut bool,
        wish_xy: [f32; 2],
        jump: bool,
        _sprint: bool,
        pitch_deg: f32,
        dt: f32,
        actors: &[[f32; 3]],
    ) {
        let on_ladder = (self.box_contents(*feet, PLAYER_RADIUS + 4.0, PLAYER_HEIGHT) & CONTENTS_LADDER) != 0;
        if on_ladder {
            velocity[0] = wish_xy[0] * 200.0;
            velocity[1] = wish_xy[1] * 200.0;
        } else {
            if jump && *on_ground {
                velocity[2] += self.movement.jump_speed;
                *on_ground = false;
            }
            if *on_ground {
                let below = [feet[0], feet[1], feet[2] - 0.25];
                let normal = self.trace_player_box(*feet, below, actors).ok()
                    .filter(|hit| !hit.all_solid && hit.fraction < 1.0 && hit.normal[2] >= 0.7)
                    .map_or([0.0, 0.0, 1.0], |hit| hit.normal);
                apply_ground_friction(velocity, normal, self.movement, dt);
            }
            let (speed, acceleration) = if *on_ground {
                (self.movement.player_speed.min(self.movement.max_speed), self.movement.acceleration)
            } else {
                (self.movement.player_speed.min(self.movement.max_air_speed), self.movement.air_acceleration)
            };
            if wish_xy[0] != 0.0 || wish_xy[1] != 0.0 {
                accelerate_horizontal(velocity, wish_xy, speed, acceleration, dt);
            }
        }

        if on_ladder {
            let moving = wish_xy[0].abs() > 0.05 || wish_xy[1].abs() > 0.05;
            if jump || (moving && pitch_deg >= -25.0) {
                velocity[2] = 220.0;
            } else if moving && pitch_deg < -25.0 {
                velocity[2] = -220.0;
            } else {
                velocity[2] = 0.0;
            }
            *on_ground = false;
        }

        // Sweep as a single vector, allowing the candidate slide solver to
        // preserve tangential velocity rather than blocking each axis in turn.
        // Keep the sampled fallback for invalid/unavailable collision data.
        let mut swept_feet = *feet;
        let mut swept_velocity = *velocity;
        let mut trace_failed = false;
        let mut trace = |start, end| match self.trace_player_box(start, end, actors) {
            Ok(hit) => hit,
            Err(_) => {
                trace_failed = true;
                crate::renderer::formats::slv::BrushTrace {
                    fraction: 0.0, normal: [0.0; 3], start_solid: true, all_solid: true,
                }
            }
        };
        let probe = [feet[0], feet[1], feet[2] - 0.25];
        let ground = trace(*feet, probe);
        let ground_plane = (ground.fraction < 1.0 && !ground.all_solid).then_some(ground.normal);
        if *on_ground && !on_ladder {
            if let Some(normal) = ground_plane.filter(|n| n[2] >= 0.7) {
                project_ground_velocity(&mut swept_velocity, normal);
                // Collision overbounce can leave a tiny separating velocity.
                // A grounded actor must not accumulate it into recurring hops.
                // Real jumps cleared on_ground above and are not affected.
                let separating = (0..3).map(|i| swept_velocity[i] * normal[i]).sum::<f32>();
                if separating > 0.0 && separating <= 10.0 {
                    for i in 0..3 { swept_velocity[i] -= separating * normal[i]; }
                }
            }
        }
        let gravity = if on_ladder || *on_ground { 0.0 } else { self.gravity };
        step_slide_candidate(&mut swept_feet, &mut swept_velocity, dt, gravity, ground_plane, &mut trace);
        let probe = [swept_feet[0], swept_feet[1], swept_feet[2] - 0.25];
        let ground = trace(swept_feet, probe);
        if !trace_failed && !ground.all_solid {
            if !jump
                && !on_ladder
                && (*on_ground || velocity[2] <= 0.0)
                && swept_velocity[2] > 0.0
            {
                if ground.fraction < 1.0 && ground.normal[2] >= 0.7 && ground.normal[2] < 0.99 {
                    project_ground_velocity(&mut swept_velocity, ground.normal);
                    if swept_velocity[2] > 0.0 {
                        swept_velocity[2] = 0.0;
                    }
                } else if ground.fraction >= 1.0 || ground.normal[2] >= 0.99 {
                    swept_velocity[2] = 0.0;
                }
            }
            *feet = swept_feet;
            *velocity = swept_velocity;
            let separating = swept_velocity[2] > 0.0 &&
                (0..3).map(|i| swept_velocity[i] * ground.normal[i]).sum::<f32>() > 10.0;
            *on_ground = !on_ladder && ground.fraction < 1.0 && ground.normal[2] >= 0.7 && !separating;
            velocity[2] += gravity_trigger_velocity_delta(&self.gravity_triggers, *feet, self.gravity, dt);
            return;
        }

        const STEP_HEIGHT: f32 = 18.0;
        let solid = |pos| self.box_solid(pos, PLAYER_RADIUS, PLAYER_HEIGHT)
            || actors.iter().any(|&actor| trace_actor_box(pos, pos, actor).is_some_and(|hit| hit.all_solid));
        // Horizontal X/Y movement with step-up for stairs/ramps
        for axis in [0usize, 1usize] {
            let delta = velocity[axis] * dt;
            if delta.abs() < 1e-5 {
                continue;
            }
            // Substep horizontal movement too: a long frame must not skip
            // completely past a narrow rail or post.
            let steps = (delta.abs() / 4.0).ceil().max(1.0) as usize;
            for _ in 0..steps {
                let mut candidate = *feet;
                candidate[axis] += delta / steps as f32;
                if !solid(candidate) {
                    *feet = candidate;
                } else if *on_ground {
                    if let Some(stepped) = try_sampled_step(*feet, axis, delta / steps as f32, STEP_HEIGHT,
                        solid) {
                        *feet = stepped;
                    } else {
                        velocity[axis] = 0.0;
                        break;
                    }
                } else {
                    velocity[axis] = 0.0;
                    break;
                }
            }
        }

        // Vertical Z movement (sub-stepped so fast falls cannot tunnel or half-sink into thin bridges)
        // The airborne slide path uses average vertical velocity for displacement.
        let end_z_velocity = if on_ladder || *on_ground { velocity[2] } else { velocity[2] - self.gravity * dt };
        let dz = (velocity[2] + end_z_velocity) * 0.5 * dt;
        velocity[2] = end_z_velocity;
        let steps = (dz.abs() / 4.0).ceil().max(1.0) as usize;
        let step_dz = dz / (steps as f32);
        let mut hit_vertical = false;
        for _ in 0..steps {
            let mut vert = *feet;
            vert[2] += step_dz;
            if !solid(vert) {
                *feet = vert;
            } else {
                hit_vertical = true;
                break;
            }
        }
        if !hit_vertical {
            let ground_probe = [feet[0], feet[1], feet[2] - 2.0];
            *on_ground = velocity[2] <= 0.0 && solid(ground_probe);
        } else if velocity[2] < 0.0 {
            *on_ground = true;
            velocity[2] = 0.0;
        } else {
            velocity[2] = 0.0;
        }
        velocity[2] += gravity_trigger_velocity_delta(&self.gravity_triggers, *feet, self.gravity, dt);
    }

    /// Drops an active non-pistol weapon pickup on death (`DropPlayerActiveWeaponOnDeath` `0x10116b90`,
    /// `SpawnDroppedItemEntity` `0x10118d00`) with a 45.0s despawn timer.
    pub fn drop_weapon_at(&mut self, feet: [f32; 3], weapon_idx: usize, ammo_amount: i32) {
        if weapon_idx == 0 || weapon_idx >= 9 || ammo_amount <= 0 {
            return;
        }
        let model_index = self.pickups.iter()
            .find(|p| matches!(p.kind, PickupKind::Weapon { weapon_idx: w, .. } if w == weapon_idx))
            .map(|p| p.model_index)
            .unwrap_or(usize::MAX);
        let origin = drop_pickup_to_world(
            &self.collision,
            self.first_node,
            [feet[0], feet[1], feet[2] + 40.0],
            [-15.0, -15.0, -15.0],
            [15.0, 15.0, 15.0],
        );
        self.pickups.push(PickupItem {
            origin,
            yaw: 0.0,
            kind: PickupKind::Weapon { weapon_idx, ammo_amount },
            model_index,
            respawn_timer: 0.0,
            despawn_timer: Some(45.0),
            drop_to_floor: false,
        });
    }

    pub fn step_pickups(
        &mut self,
        feet: [f32; 3],
        health: i32,
        armor: i32,
        dt: f32,
    ) -> Vec<PickupKind> {
        let mut collected = Vec::new();
        let (mut player_health, mut player_armor) = (health, armor);
        for p in &mut self.pickups {
            if let Some(ref mut despawn) = p.despawn_timer {
                *despawn = (*despawn - dt).max(0.0);
                if *despawn <= 0.0 {
                    continue;
                }
            }
            if p.respawn_timer > 0.0 {
                p.respawn_timer = (p.respawn_timer - dt).max(0.0);
                if p.respawn_timer == 0.0 && matches!(p.kind, PickupKind::Powerup(_)) {
                    self.powerup_respawned = true;
                }
                continue;
            }
            let overlaps = |feet: [f32; 3]| {
                let dx = p.origin[0] - feet[0];
                let dy = p.origin[1] - feet[1];
                dx * dx + dy * dy <= 34.0 * 34.0
                    && p.origin[2] >= feet[2] - 16.0
                    && p.origin[2] <= feet[2] + PLAYER_HEIGHT + 16.0
            };
            let can_take = |health: i32, armor: i32| match p.kind {
                    PickupKind::Health { overheal, .. } => {
                        let cap = if overheal { 200 } else { 100 };
                        health < cap
                    }
                    PickupKind::Armor { max_armor, .. } => armor < max_armor,
                    PickupKind::Weapon { .. } | PickupKind::Ammo { .. } | PickupKind::Powerup(_) | PickupKind::Medipack => true,
                };
            if overlaps(feet) && can_take(player_health, player_armor) {
                match p.kind {
                    PickupKind::Health { amount, overheal } => player_health = (player_health + amount).min(if overheal { 200 } else { 100 }),
                    PickupKind::Armor { amount, max_armor } => player_armor = (player_armor + amount).min(max_armor),
                    _ => {}
                }
                if p.despawn_timer.is_some() {
                    p.despawn_timer = Some(0.0);
                } else {
                    p.respawn_timer = 20.0;
                }
                collected.push(p.kind);
            } else if let Some(bot) = self.bots.iter_mut().find(|bot|
                bot.health > 0 && overlaps(bot.feet) && can_take(bot.health, bot.armor)) {
                bot.take_pickup(p.kind);
                if p.despawn_timer.is_some() {
                    p.despawn_timer = Some(0.0);
                } else {
                    p.respawn_timer = 20.0;
                }
            }
        }
        self.pickups.retain(|p| !matches!(p.despawn_timer, Some(t) if t <= 0.0));
        collected
    }

    pub fn player_overlaps(&self, feet: [f32; 3], b_min: [f32; 3], b_max: [f32; 3]) -> bool {
        let p_min = [feet[0] - PLAYER_RADIUS, feet[1] - PLAYER_RADIUS, feet[2]];
        let p_max = [feet[0] + PLAYER_RADIUS, feet[1] + PLAYER_RADIUS, feet[2] + PLAYER_HEIGHT];
        p_min[0] <= b_max[0]
            && p_max[0] >= b_min[0]
            && p_min[1] <= b_max[1]
            && p_max[1] >= b_min[1]
            && p_min[2] <= b_max[2]
            && p_max[2] >= b_min[2]
    }

    pub fn check_teleport(&self, feet: [f32; 3]) -> Option<&TeleportTrigger> {
        self.teleports
            .iter()
            .find(|tp| self.player_overlaps(feet, tp.bounds_min, tp.bounds_max))
    }

    pub fn check_jumppad(&self, feet: [f32; 3]) -> Option<&JumpPadTrigger> {
        self.jumppads
            .iter()
            .find(|jp| self.player_overlaps(feet, jp.bounds_min, jp.bounds_max))
    }

    pub fn check_hurt(&self, feet: [f32; 3]) -> Option<(i32, f32)> {
        if let Some(hurt) = self
            .hurts
            .iter()
            .find(|h| h.active && self.player_overlaps(feet, h.bounds_min, h.bounds_max))
        {
            return Some((hurt.damage, hurt.interval));
        }
        let contents = self.box_contents(feet, PLAYER_RADIUS, PLAYER_HEIGHT);
        if (contents & CONTENTS_LAVA) != 0 {
            return Some((30, 0.5));
        }
        if (contents & CONTENTS_SLIME) != 0 {
            return Some((10, 0.5));
        }
        None
    }

    /// Computes CTF flag placement, rotation, first-person visibility, and dynamic light
    /// matching `CSFlagObject::InitializeFlagOnSpawn` (0x10064df0),
    /// `ClientEmitPlayerFlagTrailEffects` (0x1000efe0), and
    /// `CCObject::QueueClientFrameMediaObject` (0x1000f210).
    pub fn ctf_flag_visuals(&self, ctf: &crate::engine::ctf::CtfMatch, time_sec: f32) -> [CtfFlagVisual; 2] {
        use crate::engine::ctf::{FlagState, Team};
        [Team::Blue, Team::Red].map(|team| {
            let idx = team.index();
            let dlight_color = if team == Team::Blue { [0.2, 0.2, 1.0] } else { [1.0, 0.2, 0.2] };
            let dlight_radius = 200.0 + ((time_sec * 60.0).max(0.0) as u32 & 0x1f) as f32;
            match ctf.flags[idx] {
                FlagState::Home => CtfFlagVisual {
                    origin: ctf.bases[idx],
                    yaw: (time_sec * -130.0).rem_euclid(360.0),
                    visible_in_first_person: true,
                    dlight: None,
                },
                FlagState::Dropped { position, .. } => CtfFlagVisual {
                    origin: position,
                    yaw: (time_sec * -130.0).rem_euclid(360.0),
                    visible_in_first_person: true,
                    dlight: None,
                },
                FlagState::Carried { actor, last_position, .. } => {
                    if actor == 0 {
                        CtfFlagVisual {
                            origin: last_position,
                            yaw: 0.0,
                            visible_in_first_person: false,
                            dlight: Some((
                                [last_position[0], last_position[1], last_position[2] + 25.0],
                                dlight_radius,
                                dlight_color,
                            )),
                        }
                    } else if let Some(bot) = self.bots.get(actor - 1) {
                        let rad = bot.yaw.to_radians();
                        CtfFlagVisual {
                            origin: [
                                bot.feet[0] - rad.cos() * 10.0,
                                bot.feet[1] - rad.sin() * 10.0,
                                bot.feet[2] + 16.0,
                            ],
                            yaw: (bot.yaw + 45.0).rem_euclid(360.0),
                            visible_in_first_person: true,
                            dlight: Some((
                                [bot.feet[0], bot.feet[1], bot.feet[2] + 25.0],
                                dlight_radius,
                                dlight_color,
                            )),
                        }
                    } else {
                        CtfFlagVisual {
                            origin: last_position,
                            yaw: 0.0,
                            visible_in_first_person: true,
                            dlight: Some((
                                [last_position[0], last_position[1], last_position[2] + 25.0],
                                dlight_radius,
                                dlight_color,
                            )),
                        }
                    }
                }
            }
        })
    }

    unsafe fn draw_additive_env_layers(&self, surf: &LoadedSurface, cam_pos: [f32; 3], time_sec: f32) {
        let mut eye = cam_pos;
        if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
            let t = lift.translation();
            for i in 0..3 { eye[i] -= t[i]; }
        }
        if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
            eye = rot.local_point(eye, time_sec);
        }
        glEnable(GL_TEXTURE_2D);
        glBlendFunc(GL_ONE, GL_ONE);
        for layer in &surf.additive_env_layers {
            let su = layer.scroll[0] * time_sec;
            let sv = layer.scroll[1] * time_sec;
            let du = su - su.ceil();
            let dv = sv - sv.ceil();
            glBindTexture(GL_TEXTURE_2D, layer.texture_id);
            glColor4f(layer.alpha, layer.alpha, layer.alpha, 1.0);
            glBegin(GL_TRIANGLES);
            for triangle in surf.indices.chunks_exact(3) {
                let vertices = [
                    &surf.vertices[triangle[0] as usize],
                    &surf.vertices[triangle[1] as usize],
                    &surf.vertices[triangle[2] as usize],
                ];
                let coords = vertices.map(|v| {
                    let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                        v.position, v.normal, eye, layer.scale)?;
                    let uv = crate::renderer::formats::slv_geometry::rotate_uv(
                        uv, layer.rotate_deg_per_sec, time_sec);
                    Some([uv[0] + du, uv[1] + dv])
                });
                if let [Some(a), Some(b), Some(c)] = coords {
                    for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v.position[0], v.position[1], v.position[2]);
                    }
                }
            }
            glEnd();
        }
    }

    /// Trace-backed third-person chase camera (`ClientCalculateThirdPersonCamera` `0x10014cf0`).
    /// `yaw_deg` / `pitch_deg` use `Sdl3Window`'s camera convention (`cam_yaw = entity_yaw - 90`).
    pub fn calculate_third_person_camera(
        &self,
        eye_pos: [f32; 3],
        yaw_deg: f32,
        pitch_deg: f32,
        range: f32,
        angle_deg: f32,
    ) -> ([f32; 3], f32, f32) {
        let clamped_pitch = pitch_deg.min(45.0);
        let dir_from_angles = |p_deg: f32, y_deg: f32| -> ([f32; 3], [f32; 3]) {
            let (sp, cp) = p_deg.to_radians().sin_cos();
            let (sy, cy) = y_deg.to_radians().sin_cos();
            // Sdl3Window forward = [-sin(yaw)*cos(pitch), cos(yaw)*cos(pitch), -sin(pitch)]
            let fwd = [-sy * cp, cy * cp, -sp];
            let right = [cy, sy, 0.0];
            (fwd, right)
        };
        let (focus_fwd, _) = dir_from_angles(clamped_pitch, yaw_deg);
        let focus = [
            eye_pos[0] + focus_fwd[0] * 512.0,
            eye_pos[1] + focus_fwd[1] * 512.0,
            eye_pos[2] + focus_fwd[2] * 512.0,
        ];
        let (half_fwd, half_right) = dir_from_angles(pitch_deg * 0.5, yaw_deg);
        let (sa, ca) = angle_deg.to_radians().sin_cos();
        let raw_cam = [
            eye_pos[0] - half_fwd[0] * (range * ca) - half_right[0] * (range * sa),
            eye_pos[1] - half_fwd[1] * (range * ca) - half_right[1] * (range * sa),
            eye_pos[2] + 8.0 - half_fwd[2] * (range * ca) - half_right[2] * (range * sa),
        ];
        let cam = match self.trace_world_box(eye_pos, raw_cam, [-4.0; 3], [4.0; 3]) {
            Ok(tr) if tr.fraction < 1.0 => {
                let hit = [
                    eye_pos[0] + (raw_cam[0] - eye_pos[0]) * tr.fraction,
                    eye_pos[1] + (raw_cam[1] - eye_pos[1]) * tr.fraction,
                    eye_pos[2] + (raw_cam[2] - eye_pos[2]) * tr.fraction,
                ];
                let lifted = [hit[0], hit[1], hit[2] + (1.0 - tr.fraction) * 32.0];
                match self.trace_world_box(eye_pos, lifted, [-4.0; 3], [4.0; 3]) {
                    Ok(tr2) => [
                        eye_pos[0] + (lifted[0] - eye_pos[0]) * tr2.fraction,
                        eye_pos[1] + (lifted[1] - eye_pos[1]) * tr2.fraction,
                        eye_pos[2] + (lifted[2] - eye_pos[2]) * tr2.fraction,
                    ],
                    Err(_) => hit,
                }
            }
            _ => raw_cam,
        };
        let horiz = (focus[0] - cam[0]).hypot(focus[1] - cam[1]).max(1.0);
        let out_pitch = -(focus[2] - cam[2]).atan2(horiz).to_degrees().clamp(-89.0, 89.0);
        (cam, yaw_deg - angle_deg, out_pitch)
    }

    pub fn render(
        &self,
        cam_pos: [f32; 3],
        yaw_deg: f32,
        pitch_deg: f32,
        win_w: i32,
        win_h: i32,
        time_sec: f32,
        active_weapon: usize,
        recoil_kick: f32,
        weapon_fire_elapsed: Option<f32>,
        weapon_release_elapsed: Option<f32>,
        weapon_switch: Option<(bool, f32)>,
        weapon_hand: u8,
        v_gun_offset: [f32; 3],
        shotgun_reload: bool,
        horizontal_speed: f32,
        on_ground: bool,
        muzzle_flash: bool,
        projectiles: &[Projectile],
        impacts: &[ImpactEffect],
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        fov: f32,
        opts: RenderOptions,
    ) {
        self.last_time.set(time_sec);
        let pvs_cam_pos = if opts.lock_pvs {
            if let Some(pos) = self.locked_pvs_pos.get() {
                pos
            } else {
                self.locked_pvs_pos.set(Some(cam_pos));
                cam_pos
            }
        } else {
            self.locked_pvs_pos.set(None);
            cam_pos
        };
        let lightmaps = opts.lightmaps && !opts.full_bright;
        if opts.light_styles != self.last_light_styles_opt.get() {
            self.last_light_styles_opt.set(opts.light_styles);
            self.lightmaps_dirty.set(true);
        }
        if self.lightmaps_dirty.get() {
            if let Some(ref atlases) = self.style_atlases {
                let mut composited = vec![0u8; lightmap::RGBA_BYTES];
                let mut break_scale: HashMap<i32, f32> = HashMap::new();
                for surf in &self.surfaces {
                    if let Some(flare) = &surf.flare {
                        if let Some(style) = flare.breakable_light_style {
                            let f = flare_fade_factor(flare.fade_start_time, flare.fade_end_time, time_sec);
                            let e = break_scale.entry(style).or_insert(1.0);
                            *e *= f;
                        }
                    }
                }
                for (lm_idx, refs) in self.lightmap_style_refs.iter().enumerate() {
                    if refs.is_empty() { continue; }
                    let Some(&tex_id) = self.lightmap_ids.get(lm_idx) else { continue };
                    let Some(base) = self.base_lightmaps.get(lm_idx) else { continue };
                    if tex_id == 0 { continue; }
                    lightmap::composite_lightmap_styles(
                        base,
                        &mut composited,
                        &atlases.placements,
                        refs,
                        &atlases.images,
                        |style_idx| light_style_rgb(&self.light_styles, &break_scale, style_idx, opts.light_styles),
                    );
                    unsafe {
                        glBindTexture(GL_TEXTURE_2D, tex_id);
                        glTexSubImage2D(
                            GL_TEXTURE_2D,
                            0,
                            0,
                            0,
                            LIGHTMAP_SIDE as c_int,
                            LIGHTMAP_SIDE as c_int,
                            GL_RGBA,
                            GL_UNSIGNED_BYTE,
                            composited.as_ptr().cast(),
                        );
                    }
                }
            }
            self.lightmaps_dirty.set(false);
        }
        let aspect = (win_w.max(1) as f64) / (win_h.max(1) as f64);
        let near = f64::from(opts.z_near.max(0.1));
        let far = f64::from(opts.z_far.max(opts.z_near + 1.0));
        let top = near * (f64::from(fov.clamp(50.0, 120.0)) * 0.5).to_radians().tan();
        let right = top * aspect;
        let frustum_planes = frustum_planes_world(cam_pos, yaw_deg, pitch_deg, fov.clamp(50.0, 120.0), aspect as f32);
        if !opts.draw_world || opts.no_draw {
            unsafe {
                glClearColor(0.0, 0.0, 0.0, 1.0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            }
            return;
        }

        unsafe {
            if opts.tex_procedures {
                if let Some(lava) = &self.lava {
                    let mut lava = lava.borrow_mut();
                    let (id, procedure) = &mut *lava;
                    if let Some(pixels) = procedure.advance(time_sec) {
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    }
                }
                if let Some(fire) = &self.purple_fire {
                    let mut fire = fire.borrow_mut();
                    let (id, procedure) = &mut *fire;
                    if let Some(pixels) = procedure.advance(time_sec) {
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    }
                }
                for (id, procedure) in &mut *self.spark_procedures.borrow_mut() {
                    let w = procedure.width() as c_int;
                    let h = procedure.height() as c_int;
                    if let Some(pixels) = procedure.advance(time_sec) {
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    }
                }
                for (id, procedure) in &mut *self.water_procedures.borrow_mut() {
                    let w = procedure.width() as c_int;
                    let h = procedure.height() as c_int;
                    if let Some(pixels) = procedure.advance(time_sec) {
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                    }
                }
            for fire_cell in [&self.blue_fire, &self.red_fire].into_iter().flatten() {
                let mut fire = fire_cell.borrow_mut();
                let (id, procedure, last_frame) = &mut *fire;
                if time_sec.is_finite() && time_sec >= 0.0 {
                    let frame = (time_sec as f64 * 25.0).floor() as u32;
                    if frame > *last_frame {
                        let pixels = procedure.advance(frame);
                        glBindTexture(GL_TEXTURE_2D, *id);
                        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 128, 128,
                            GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
                        *last_frame = frame;
                    }
                }
            }
            }
            glClearColor(opts.sky_color[0], opts.sky_color[1], opts.sky_color[2], 1.0);
            let curve_lod_bias = crate::renderer::formats::slv_geometry::Geometry::world_detail_curve_lod_bias(self.world_detail);
            let (cam_sp, cam_cp) = pitch_deg.to_radians().sin_cos();
            let (cam_sy, cam_cy) = yaw_deg.to_radians().sin_cos();
            let cam_forward = [-cam_sy * cam_cp, cam_cy * cam_cp, -cam_sp];
            if opts.enhanced_shadows {
                glClearStencil(0);
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT);
            } else {
                glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
            }
            let mut stencil_shadow_volumes: Vec<([f32; 3], f32, [f32; 3], Vec<([f32; 3], [f32; 3])>)> = Vec::new();

            glMatrixMode(GL_PROJECTION);
            glLoadIdentity();
            glFrustum(-right, right, -top, top, near, far);

            glMatrixMode(GL_MODELVIEW);
            glLoadIdentity();
            let (bob_tilt, bob_up) = if opts.third_person_player.is_none() {
                (
                    (
                        opts.view_bob_pitch_roll_up[0] + opts.view_run_pitch_roll[0],
                        opts.view_bob_pitch_roll_up[1] + opts.view_run_pitch_roll[1],
                    ),
                    opts.view_bob_pitch_roll_up[2],
                )
            } else {
                ((0.0, 0.0), 0.0)
            };
            glRotatef(bob_tilt.1 + opts.damage_roll_deg, 0.0, 0.0, 1.0);
            glRotatef(-(pitch_deg + bob_tilt.0), 1.0, 0.0, 0.0);
            glRotatef(-yaw_deg, 0.0, 1.0, 0.0);
            // SLV world coordinates are Z-up; rotate -90 deg around X to map +Z -> +Y and +Y -> -Z.
            glRotatef(-90.0, 1.0, 0.0, 0.0);
            glTranslatef(-cam_pos[0], -cam_pos[1], -(cam_pos[2] + bob_up));

            glEnable(GL_DEPTH_TEST);
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            if opts.sky_texture && let Some(sky) = self.sky.as_ref().filter(|_|
                opts.sky_always || self.surfaces.iter().any(|s| s.blend == SurfaceBlend::Sky)) {
                glDisable(GL_DEPTH_TEST);
                glDepthMask(0);
                glPushMatrix();
                glTranslatef(cam_pos[0], cam_pos[1], cam_pos[2]);
                draw_sky_preview(sky, time_sec, opts.sky_rend_type);
                glPopMatrix();
                if !self.sky_planets.is_empty() {
                    let yr = yaw_deg.to_radians();
                    let pr = pitch_deg.to_radians();
                    let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                    let cam_right = [yr.cos(), yr.sin(), 0.0];
                    let cam_up = [
                        cam_right[1] * forward[2] - cam_right[2] * forward[1],
                        cam_right[2] * forward[0] - cam_right[0] * forward[2],
                        cam_right[0] * forward[1] - cam_right[1] * forward[0],
                    ];
                    glEnable(GL_BLEND);
                    for planet in &self.sky_planets {
                        draw_poly_blend_instance(planet, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                    glDisable(GL_BLEND);
                }
                glEnable(GL_DEPTH_TEST);
                glDepthMask(1);
                // Sky polygons occlude geometry behind them while preserving
                // the camera-centered background already drawn in color.
                glColorMask(0, 0, 0, 0);
                glDisable(GL_TEXTURE_2D);
                for surf in &self.surfaces {
                    if surf.blend != SurfaceBlend::Sky { continue; }
                    glBegin(GL_TRIANGLES);
                    for &index in &surf.indices {
                        let p = surf.vertices[index as usize].position;
                        glVertex3f(p[0], p[1], p[2]);
                    }
                    glEnd();
                }
                glColorMask(1, 1, 1, 1);
            }

            // Live mirror/portal reflection pass (BuildPortalOrMirrorCoordinateFrames 0x2004aa00 +
            // RenderPortalViewAndSurfaces 0x20075380) when opts.portals is enabled.
            if opts.portals {
                const GL_CW: u32 = 0x0900;
                const GL_CCW: u32 = 0x0901;
                const GL_CLIP_PLANE0: u32 = 0x3000;
                const GL_ALWAYS_STENCIL: u32 = 0x0207;
                const GL_EQUAL_STENCIL: u32 = 0x0202;
                const GL_KEEP: u32 = 0x1E00;
                const GL_REPLACE: u32 = 0x1E01;
                for m_idx in 0..self.surfaces.len() {
                    let mirror = &self.surfaces[m_idx];
                    if !mirror.is_mirror
                        || mirror.vertices.is_empty()
                        || mirror.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                    {
                        continue;
                    }
                    let mut p = mirror.vertices[0].position;
                    let mut n = mirror.vertices[0].normal;
                    if let Some(rot) = mirror.rotator.and_then(|i| self.rotators.get(i)) {
                        p = rot.transform_point(p, time_sec);
                        let origin_world = rot.transform_point([0.0, 0.0, 0.0], time_sec);
                        let tip_world = rot.transform_point(n, time_sec);
                        n = [
                            tip_world[0] - origin_world[0],
                            tip_world[1] - origin_world[1],
                            tip_world[2] - origin_world[2],
                        ];
                    }
                    if let Some(lift) = mirror.mover.and_then(|i| self.lifts.get(i)) {
                        let t = lift.translation();
                        p[0] += t[0];
                        p[1] += t[1];
                        p[2] += t[2];
                    }
                    let n_len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    if n_len <= 1e-5 {
                        continue;
                    }
                    n[0] /= n_len;
                    n[1] /= n_len;
                    n[2] /= n_len;
                    let cam_dist = (cam_pos[0] - p[0]) * n[0]
                        + (cam_pos[1] - p[1]) * n[1]
                        + (cam_pos[2] - p[2]) * n[2];
                    if cam_dist <= 0.1 {
                        continue;
                    }

                    glEnable(GL_STENCIL_TEST);
                    glClear(GL_STENCIL_BUFFER_BIT);
                    glColorMask(0, 0, 0, 0);
                    glDepthMask(0);
                    glStencilFunc(GL_ALWAYS_STENCIL, 1, 0xFF);
                    glStencilOp(GL_KEEP, GL_KEEP, GL_REPLACE);
                    apply_cull_mode(mirror.cull_mode);
                    glPushMatrix();
                    if let Some(lift) = mirror.mover.and_then(|i| self.lifts.get(i)) {
                        let t = lift.translation();
                        glTranslatef(t[0], t[1], t[2]);
                    }
                    if let Some(rot) = mirror.rotator.and_then(|i| self.rotators.get(i)) {
                        glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                        glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    }
                    glBegin(GL_TRIANGLES);
                    for &idx in &mirror.indices {
                        let v = &mirror.vertices[idx as usize];
                        glVertex3f(v.position[0], v.position[1], v.position[2]);
                    }
                    glEnd();
                    glPopMatrix();

                    // Clear depth buffer only within the stenciled mirror mask.
                    glStencilFunc(GL_EQUAL_STENCIL, 1, 0xFF);
                    glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
                    glDepthMask(1);
                    glDepthFunc(GL_ALWAYS_STENCIL);
                    glMatrixMode(GL_PROJECTION);
                    glPushMatrix();
                    glLoadIdentity();
                    glMatrixMode(GL_MODELVIEW);
                    glPushMatrix();
                    glLoadIdentity();
                    glBegin(GL_QUADS);
                    glVertex3f(-1.0, -1.0, 1.0);
                    glVertex3f(1.0, -1.0, 1.0);
                    glVertex3f(1.0, 1.0, 1.0);
                    glVertex3f(-1.0, 1.0, 1.0);
                    glEnd();
                    glPopMatrix();
                    glMatrixMode(GL_PROJECTION);
                    glPopMatrix();
                    glMatrixMode(GL_MODELVIEW);
                    glDepthFunc(GL_LEQUAL);
                    glColorMask(1, 1, 1, 1);

                    let d = -(n[0] * p[0] + n[1] * p[1] + n[2] * p[2]);
                    let refl: [f32; 16] = [
                        1.0 - 2.0 * n[0] * n[0], -2.0 * n[0] * n[1],       -2.0 * n[0] * n[2],       0.0,
                        -2.0 * n[0] * n[1],       1.0 - 2.0 * n[1] * n[1], -2.0 * n[1] * n[2],       0.0,
                        -2.0 * n[0] * n[2],       -2.0 * n[1] * n[2],       1.0 - 2.0 * n[2] * n[2], 0.0,
                        -2.0 * d * n[0],          -2.0 * d * n[1],          -2.0 * d * n[2],          1.0,
                    ];
                    glPushMatrix();
                    glMultMatrixf(refl.as_ptr());
                    glFrontFace(GL_CW);
                    let clip_eq = [f64::from(n[0]), f64::from(n[1]), f64::from(n[2]), f64::from(d)];
                    glClipPlane(GL_CLIP_PLANE0, clip_eq.as_ptr());
                    glEnable(GL_CLIP_PLANE0);

                    for (s_idx, surf) in self.surfaces.iter().enumerate() {
                        if s_idx == m_idx
                            || surf.is_mirror
                            || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                            || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        {
                            continue;
                        }
                        apply_cull_mode(surf.cull_mode);
                        let texture_id = surf.texture_at(time_sec);
                        if texture_id != 0 && !opts.no_bind_textures {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, texture_id);
                            glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
                        }
                        glPushMatrix();
                        if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                            let t = lift.translation();
                            glTranslatef(t[0], t[1], t[2]);
                        }
                        if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                            glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                            glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                        }
                        let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                        draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                        glPopMatrix();
                    }
                    if lightmaps {
                        glEnable(GL_BLEND);
                        glBlendFunc(GL_DST_COLOR, GL_ZERO);
                        glDepthMask(0);
                        glDepthFunc(GL_EQUAL);
                        glEnable(GL_TEXTURE_2D);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        for (s_idx, surf) in self.surfaces.iter().enumerate() {
                            if s_idx == m_idx
                                || surf.is_mirror
                                || surf.lightmap_id == 0
                                || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                                || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                            {
                                continue;
                            }
                            apply_cull_mode(surf.cull_mode);
                            glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
                            glPushMatrix();
                            if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                                let t = lift.translation();
                                glTranslatef(t[0], t[1], t[2]);
                            }
                            if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                                glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                                glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                            }
                            let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                            glBegin(GL_TRIANGLES);
                            for &idx in lod_indices.as_ref() {
                                let v = &surf.vertices[idx as usize];
                                glTexCoord2f(v.lightmap_uv[0], v.lightmap_uv[1]);
                                glVertex3f(v.position[0], v.position[1], v.position[2]);
                            }
                            glEnd();
                            glPopMatrix();
                        }
                        glDepthFunc(GL_LEQUAL);
                        glDepthMask(1);
                        glDisable(GL_BLEND);
                    }
                    if let Some(ref model) = self.torch_model {
                        for &(origin, pitch, yaw) in &self.torches {
                            if model.texture_id != 0 && !opts.no_bind_textures {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                                glColor4f(1.0, 1.0, 1.0, 1.0);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                                glColor4f(0.85, 0.7, 0.4, 1.0);
                            }
                            glPushMatrix();
                            glTranslatef(origin[0], origin[1], origin[2]);
                            glRotatef(yaw, 0.0, 0.0, 1.0);
                            if pitch != 0.0 {
                                glRotatef(pitch, 0.0, 1.0, 0.0);
                            }
                            glBegin(GL_TRIANGLES);
                            for (verts, uvs) in &model.mesh.faces {
                                for k in 0..3 {
                                    let v = model.mesh.vertices[verts[k] as usize];
                                    let uv = model.mesh.texcoords[uvs[k] as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v[0], v[1], v[2]);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                    }
                    if !opts.no_mesh_model && !opts.simple_items {
                        let spin_yaw = (time_sec * 180.0).rem_euclid(360.0);
                        for p in &self.pickups {
                            if p.respawn_timer > 0.0 {
                                continue;
                            }
                            let Some(model) = self.pickup_models.get(p.model_index) else {
                                continue;
                            };
                            if model.texture_id != 0 && !opts.no_bind_textures {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                                glColor4f(1.0, 1.0, 1.0, 1.0);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                                glColor4f(0.8, 0.8, 0.8, 1.0);
                            }
                            glPushMatrix();
                            glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                            glRotatef(spin_yaw, 0.0, 0.0, 1.0);
                            glBegin(GL_TRIANGLES);
                            for (verts, uvs) in &model.mesh.faces {
                                for k in 0..3 {
                                    let v = model.mesh.vertices[verts[k] as usize];
                                    let uv = model.mesh.texcoords[uvs[k] as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v[0], v[1], v[2]);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                    }
                    if !opts.no_mesh_model {
                        if let Some((pfeet, pyaw, pvel, pweapon)) = opts.third_person_player
                            && !opts.third_person_player_death.is_some_and(|(_, _, gibbed)| gibbed)
                            && let Some(model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next())
                        {
                            let slots = if let Some((death_age, death_variant, _)) = opts.third_person_player_death {
                                bot_death_slot(&model.actions, death_age, death_variant).map(|s| vec![s])
                            } else {
                                bot_animation_slots(&model.actions, pvel, time_sec, None, pweapon, 0.0)
                            };
                            let pose = slots.and_then(|slots| {
                                let skeleton = model.model.mesh.skeleton.as_ref()?;
                                let source = model.model.mesh.rigid_source_vertices.as_deref()?;
                                let matrices = skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots, true, &[]).ok()
                                    .or_else(|| skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots[..1], true, &[]).ok())?;
                                skeleton.rigid_vertices_from_matrices(source, &matrices).ok()
                            });
                            let model = &model.model;
                            let vertices = pose.as_deref().unwrap_or(&model.mesh.vertices);
                            if model.texture_id != 0 && !opts.no_bind_textures {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                                glColor4f(1.0, 1.0, 1.0, 1.0);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                                glColor4f(0.55, 0.58, 0.62, 1.0);
                            }
                            glPushMatrix();
                            glTranslatef(pfeet[0], pfeet[1], pfeet[2]);
                            glRotatef(pyaw + 90.0, 0.0, 0.0, 1.0);
                            glBegin(GL_TRIANGLES);
                            for (verts, uvs) in &model.mesh.faces {
                                for k in 0..3 {
                                    let [x, y, z] = vertices[verts[k] as usize];
                                    let uv = model.mesh.texcoords[uvs[k] as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(x, y, z);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                        for (bot, model) in self.bots.iter().zip(&self.bot_models) {
                            if (bot.health <= 0 && bot.gibbed)
                                || !self.clusters_visible_with_portals(pvs_cam_pos, bot.feet, opts.portals)
                            {
                                continue;
                            }
                            let Some(model) = model.as_ref() else {
                                continue;
                            };
                            let fire_age = (bot.fire_animation_remaining > 0.0)
                                .then_some(0.132 - bot.fire_animation_remaining);
                            let slots = if bot.health <= 0 {
                                bot_death_slot(&model.actions, (BOT_RESPAWN_DELAY - bot.respawn_timer).max(0.0), bot.death_variant)
                                    .map(|s| vec![s])
                            } else {
                                bot_animation_slots(
                                    &model.actions,
                                    bot.velocity,
                                    time_sec,
                                    fire_age,
                                    bot.active_weapon,
                                    bot.pain_animation_remaining,
                                )
                            };
                            let pose = slots.and_then(|slots| {
                                let skeleton = model.model.mesh.skeleton.as_ref()?;
                                let source = model.model.mesh.rigid_source_vertices.as_deref()?;
                                let matrices = skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots, true, &[]).ok()
                                    .or_else(|| skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots[..1], true, &[]).ok())?;
                                skeleton.rigid_vertices_from_matrices(source, &matrices).ok()
                            });
                            if bot.health <= 0 && pose.is_none() {
                                continue;
                            }
                            let model = &model.model;
                            let vertices = pose.as_deref().unwrap_or(&model.mesh.vertices);
                            if model.texture_id != 0 && !opts.no_bind_textures {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                                glColor4f(1.0, 1.0, 1.0, 1.0);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                                glColor4f(0.75, 0.75, 0.75, 1.0);
                            }
                            glPushMatrix();
                            glTranslatef(bot.feet[0], bot.feet[1], bot.feet[2]);
                            glRotatef(bot.yaw, 0.0, 0.0, 1.0);
                            glBegin(GL_TRIANGLES);
                            for (verts, uvs) in &model.mesh.faces {
                                for k in 0..3 {
                                    let [x, y, z] = vertices[verts[k] as usize];
                                    let uv = model.mesh.texcoords[uvs[k] as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(x, y, z);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                    }

                    glDisable(GL_CLIP_PLANE0);
                    glFrontFace(GL_CCW);
                    glPopMatrix();
                    glDisable(GL_STENCIL_TEST);
                    glDisable(GL_CULL_FACE);
                }
            }

            // Pass 1: Opaque surfaces (base texture)
            for surf in &self.surfaces {
                if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                    continue;
                }
                if !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) {
                    continue;
                }
                if !opts.no_cull
                    && surf.mover.is_none()
                    && surf.rotator.is_none()
                    && aabb_outside_frustum(&frustum_planes, surf.bounds_min, surf.bounds_max)
                {
                    continue;
                }
                apply_cull_mode(surf.cull_mode);
                let texture_id = surf.texture_at(time_sec);
                if matches!(surf.blend, SurfaceBlend::Cutout) && texture_id != 0 {
                    glEnable(GL_ALPHA_TEST);
                    glAlphaFunc(GL_GEQUAL, 128.0 / 255.0);
                } else {
                    glDisable(GL_ALPHA_TEST);
                }
                if texture_id != 0 && !opts.no_bind_textures {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, texture_id);
                    glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
                } else {
                    glDisable(GL_TEXTURE_2D);
                    glColor4f(0.45, 0.45, 0.50, 1.0);
                }
                glPushMatrix();
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                glPopMatrix();
            }
            glDisable(GL_CULL_FACE);
            glDisable(GL_ALPHA_TEST);

            // Pass 1a: Pre-decal additive environment layers on opaque/cutout surfaces
            // (e.g., Landa/wreck.ses Layer 1 T98/LASR02GB scrolling under Layer 2 Ship/shipbrd4).
            glEnable(GL_BLEND);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            for surf in &self.surfaces {
                if (surf.additive_env_layers.is_empty() && surf.extra_wall_layers.is_empty())
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                    || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                {
                    continue;
                }
                glPushMatrix();
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                if !surf.additive_env_layers.is_empty() {
                    self.draw_additive_env_layers(surf, cam_pos, time_sec);
                }
                if !surf.extra_wall_layers.is_empty() {
                    draw_extra_wall_layers(
                        surf,
                        cam_pos,
                        surf.rotator.and_then(|i| self.rotators.get(i)),
                        time_sec,
                        opts.wave_scale,
                    );
                }
                glPopMatrix();
            }
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // Pass 1b: Alpha-blended regular-UV decal overlays (e.g., Landa/wreck.ses Layer 2 Ship/shipbrd4)
            // drawn over opaque base + additive environment layers before lightmap modulation.
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            glEnable(GL_TEXTURE_2D);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            for surf in &self.surfaces {
                if surf.decal_texture_id == 0
                    || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                    || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                {
                    continue;
                }
                glBindTexture(GL_TEXTURE_2D, surf.decal_texture_id);
                glPushMatrix();
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                glPopMatrix();
            }
            glDepthFunc(GL_LEQUAL);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // Pass 2: Static lightmaps modulated over opaque surfaces
            glEnable(GL_BLEND);
            glBlendFunc(GL_DST_COLOR, GL_ZERO);
            glDepthMask(0);
            glDepthFunc(GL_EQUAL);
            glEnable(GL_TEXTURE_2D);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            for surf in &self.surfaces {
                if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                    continue;
                }
                if !lightmaps || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) || surf.lightmap_id == 0 {
                    continue;
                }
                apply_cull_mode(surf.cull_mode);
                glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
                glPushMatrix();
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                glBegin(GL_TRIANGLES);
                for &idx in lod_indices.as_ref() {
                    let v = &surf.vertices[idx as usize];
                    glTexCoord2f(v.lightmap_uv[0], v.lightmap_uv[1]);
                    glVertex3f(v.position[0], v.position[1], v.position[2]);
                }
                glEnd();
                glPopMatrix();
            }
            glDisable(GL_CULL_FACE);
            glDepthFunc(GL_LEQUAL);

            // Debug render overlays: r_ShowLines (DrawMeshUntexturedWhite 0x200723b0) and
            // r_ShowNormals (DrawMeshNormalLines 0x20072510).
            if opts.show_lines || opts.show_normals {
                glDisable(GL_BLEND);
                glDisable(GL_TEXTURE_2D);
                glDepthMask(0);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                for surf in &self.surfaces {
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                    {
                        continue;
                    }
                    glPushMatrix();
                    if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                        let t = lift.translation();
                        glTranslatef(t[0], t[1], t[2]);
                    }
                    if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                        glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                        glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    }
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    if opts.show_lines {
                        glBegin(GL_LINES);
                        for tri in lod_indices.as_ref().chunks_exact(3) {
                            let p0 = surf.vertices[tri[0] as usize].position;
                            let p1 = surf.vertices[tri[1] as usize].position;
                            let p2 = surf.vertices[tri[2] as usize].position;
                            glVertex3f(p0[0], p0[1], p0[2]); glVertex3f(p1[0], p1[1], p1[2]);
                            glVertex3f(p1[0], p1[1], p1[2]); glVertex3f(p2[0], p2[1], p2[2]);
                            glVertex3f(p2[0], p2[1], p2[2]); glVertex3f(p0[0], p0[1], p0[2]);
                        }
                        glEnd();
                    }
                    if opts.show_normals {
                        glBegin(GL_LINES);
                        for v in &surf.vertices {
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                            glVertex3f(
                                v.position[0] + v.normal[0],
                                v.position[1] + v.normal[1],
                                v.position[2] + v.normal[2],
                            );
                        }
                        glEnd();
                    }
                    glPopMatrix();
                }
                glEnable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
            }

            // Camera-dependent environment layers are drawn after the base
            // lightmap. Equal depth keeps them on their opaque base surfaces.
            glDepthFunc(GL_EQUAL);
            for surf in &self.surfaces {
                if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                    continue;
                }
                let Some(overlay) = surf.overlay else { continue };
                let lift = surf.mover.and_then(|i| self.lifts.get(i));
                let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                let mut eye = cam_pos;
                if let Some(lift) = lift {
                    for i in 0..3 {
                        eye[i] -= lift.direction[i] * lift.offset;
                    }
                }
                if let Some(rot) = rot {
                    eye = rot.local_point(eye, time_sec);
                }
                glBlendFunc(if overlay.additive { GL_ONE } else { GL_SRC_ALPHA },
                    if overlay.additive { GL_ONE } else { GL_ONE_MINUS_SRC_ALPHA });
                glBindTexture(GL_TEXTURE_2D, overlay.texture_id);
                glColor4f(1.0, 1.0, 1.0, overlay.alpha);
                glPushMatrix();
                if let Some(lift) = lift {
                    glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
                }
                if let Some(rot) = rot {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                glBegin(GL_TRIANGLES);
                for triangle in surf.indices.chunks_exact(3) {
                    let vertices = [ &surf.vertices[triangle[0] as usize],
                        &surf.vertices[triangle[1] as usize], &surf.vertices[triangle[2] as usize] ];
                    let coords = vertices.map(|v| {
                        let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, opts.wave_scale);
                        let uv = crate::renderer::formats::slv_geometry::environment_texture_uv(
                            pos, v.normal, eye, overlay.scale)?;
                        Some(if overlay.turbulence {
                            crate::renderer::formats::slv_geometry::lighting_n04_turbulence(
                                uv, pos, time_sec).unwrap_or(uv)
                        } else { uv })
                    });
                    if let [Some(a), Some(b), Some(c)] = coords {
                        for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                            let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, opts.wave_scale);
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(pos[0], pos[1], pos[2]);
                        }
                    }
                }
                glEnd();
                glPopMatrix();
            }
            glDisable(GL_CULL_FACE);
            glDepthFunc(GL_LEQUAL);

            // Debug render overlays: r_ShowLines (DrawMeshUntexturedWhite 0x200723b0) and
            // r_ShowNormals (DrawMeshNormalLines 0x20072510).
            if opts.show_lines || opts.show_normals {
                glDisable(GL_BLEND);
                glDisable(GL_TEXTURE_2D);
                glDepthMask(0);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                for surf in &self.surfaces {
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                    {
                        continue;
                    }
                    glPushMatrix();
                    if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                        let t = lift.translation();
                        glTranslatef(t[0], t[1], t[2]);
                    }
                    if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                        glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                        glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    }
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    if opts.show_lines {
                        glBegin(GL_LINES);
                        for tri in lod_indices.as_ref().chunks_exact(3) {
                            let p0 = surf.vertices[tri[0] as usize].position;
                            let p1 = surf.vertices[tri[1] as usize].position;
                            let p2 = surf.vertices[tri[2] as usize].position;
                            glVertex3f(p0[0], p0[1], p0[2]); glVertex3f(p1[0], p1[1], p1[2]);
                            glVertex3f(p1[0], p1[1], p1[2]); glVertex3f(p2[0], p2[1], p2[2]);
                            glVertex3f(p2[0], p2[1], p2[2]); glVertex3f(p0[0], p0[1], p0[2]);
                        }
                        glEnd();
                    }
                    if opts.show_normals {
                        glBegin(GL_LINES);
                        for v in &surf.vertices {
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                            glVertex3f(
                                v.position[0] + v.normal[0],
                                v.position[1] + v.normal[1],
                                v.position[2] + v.normal[2],
                            );
                        }
                        glEnd();
                    }
                    glPopMatrix();
                }
                glEnable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
            }
            glDepthMask(1);
            glDisable(GL_BLEND);

            // FogN52's static world geometry receives a white fog overlay.
            // Detail microtextures (r_DetailScale, r_DetailDistance, r_DetailNums,
            // 2x modulate via GL_DST_COLOR, GL_SRC_COLOR; each layer scales distance by 0.25x and UV scale by 4.0x).
            if opts.detail_textures && opts.detail_nums > 0 && opts.detail_distance > 0.0 {
                glEnable(GL_BLEND);
                glBlendFunc(GL_DST_COLOR, GL_SRC_COLOR);
                glDepthFunc(GL_EQUAL);
                glDepthMask(0);
                #[cfg(not(target_os = "emscripten"))]
                {
                    let neutral = [0.5f32, 0.5, 0.5, 1.0];
                    glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_COMBINE);
                    glTexEnvi(GL_TEXTURE_ENV, GL_COMBINE_RGB, GL_INTERPOLATE);
                    glTexEnvfv(GL_TEXTURE_ENV, GL_TEXTURE_ENV_COLOR, neutral.as_ptr());
                    glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE0_RGB, GL_TEXTURE);
                    glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND0_RGB, GL_SRC_COLOR as i32);
                    glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE1_RGB, GL_CONSTANT);
                    glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND1_RGB, GL_SRC_COLOR as i32);
                    glTexEnvi(GL_TEXTURE_ENV, GL_SOURCE2_RGB, GL_PRIMARY_COLOR);
                    glTexEnvi(GL_TEXTURE_ENV, GL_OPERAND2_RGB, GL_SRC_ALPHA as i32);
                }
                glColor4f(1.0, 1.0, 1.0, 1.0);
                let mut layer_dist = opts.detail_distance;
                let mut layer_scale = opts.detail_scale;
                for _layer in 0..opts.detail_nums.min(8) {
                    let layer_dist_sq = layer_dist * layer_dist;
                    for surf in &self.surfaces {
                        if surf.detail_texture_id == 0
                            || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                            || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                        {
                            continue;
                        }
                        let lift = surf.mover.and_then(|i| self.lifts.get(i));
                        let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                        let mut local_cam = cam_pos;
                        if let Some(lift) = lift {
                            for i in 0..3 { local_cam[i] -= lift.direction[i] * lift.offset; }
                        }
                        if let Some(rot) = rot {
                            local_cam = rot.local_point(local_cam, time_sec);
                        }
                        let mut any_visible = false;
                        for &idx in &surf.indices {
                            let p = surf.vertices[idx as usize].position;
                            let dx = p[0] - local_cam[0];
                            let dy = p[1] - local_cam[1];
                            let dz = p[2] - local_cam[2];
                            if dx * dx + dy * dy + dz * dz < layer_dist_sq {
                                any_visible = true;
                                break;
                            }
                        }
                        if !any_visible {
                            continue;
                        }
                        glBindTexture(GL_TEXTURE_2D, surf.detail_texture_id);
                        glPushMatrix();
                        if let Some(lift) = lift {
                            glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
                        }
                        if let Some(rot) = rot {
                            glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                            glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                        }
                        let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                        glBegin(GL_TRIANGLES);
                        for tri in lod_indices.chunks_exact(3) {
                            let verts = [
                                &surf.vertices[tri[0] as usize],
                                &surf.vertices[tri[1] as usize],
                                &surf.vertices[tri[2] as usize],
                            ];
                            let fades = verts.map(|v| {
                                let p = v.position;
                                let dx = p[0] - local_cam[0];
                                let dy = p[1] - local_cam[1];
                                let dz = p[2] - local_cam[2];
                                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                                (1.0 - dist / layer_dist).clamp(0.0, 1.0)
                            });
                            if fades[0] <= 0.0 && fades[1] <= 0.0 && fades[2] <= 0.0 {
                                continue;
                            }
                            for (v, fade) in verts.into_iter().zip(fades) {
                                let pos = wave_deformed_position_scaled(v, surf.wave_deform, time_sec, opts.wave_scale);
                                glColor4f(1.0, 1.0, 1.0, fade);
                                glTexCoord2f(v.texture_uv[0] * layer_scale, v.texture_uv[1] * layer_scale);
                                glVertex3f(pos[0], pos[1], pos[2]);
                            }
                        }
                        glEnd();
                        glPopMatrix();
                    }
                    layer_dist *= 0.25;
                    layer_scale *= 4.0;
                }
                #[cfg(not(target_os = "emscripten"))]
                {
                    glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
                }
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
                glColor4f(1.0, 1.0, 1.0, 1.0);
            }

            // Moving models and exact original fog coordinates remain separate.
            glDisable(GL_TEXTURE_2D);
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            // BSP SFog volume overlay pass (FogN52, FogN02, FogLavaGreen01, etc.).
            if opts.show_fog {
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glDepthFunc(GL_EQUAL);
                glDepthMask(0);
                for surf in &self.surfaces {
                    if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                        continue;
                    }
                    let Some(fog) = surf.fog else { continue };
                    if surf.mover.is_some() || surf.rotator.is_some()
                        || !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) { continue; }
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                    if opts.two_part_fog {
                        // BeginEffectorRenderBuffersWithLightmap (0x2006fbc0):
                        // r_TwoPartFog != 0 splits into 0x13 (GL_DST_COLOR, GL_ZERO) + 0x22 (GL_ONE, GL_ONE).
                        glBlendFunc(GL_DST_COLOR, GL_ZERO);
                        glBegin(GL_TRIANGLES);
                        for &idx in lod_indices.as_ref() {
                            let p = surf.vertices[idx as usize].position;
                            let inv_a = 1.0 - fog.alpha(cam_pos, p, opts.fog_quality_high, time_sec);
                            glColor4f(inv_a, inv_a, inv_a, 1.0);
                            glVertex3f(p[0], p[1], p[2]);
                        }
                        glEnd();
                        glBlendFunc(GL_ONE, GL_ONE);
                        glBegin(GL_TRIANGLES);
                        for &idx in lod_indices.as_ref() {
                            let p = surf.vertices[idx as usize].position;
                            let a = fog.alpha(cam_pos, p, opts.fog_quality_high, time_sec);
                            glColor4f(fog.color[0] * a, fog.color[1] * a, fog.color[2] * a, 1.0);
                            glVertex3f(p[0], p[1], p[2]);
                        }
                        glEnd();
                    } else {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        glBegin(GL_TRIANGLES);
                        for &idx in lod_indices.as_ref() {
                            let p = surf.vertices[idx as usize].position;
                            glColor4f(
                                fog.color[0],
                                fog.color[1],
                                fog.color[2],
                                fog.alpha(cam_pos, p, opts.fog_quality_high, time_sec),
                            );
                            glVertex3f(p[0], p[1], p[2]);
                        }
                        glEnd();
                    }
                }
                glEnable(GL_TEXTURE_2D);
                glDepthFunc(GL_LEQUAL);
                glDepthMask(1);
                glDisable(GL_BLEND);
            }

            let ctf_visuals = ctf.map(|c| self.ctf_flag_visuals(c, time_sec));
            let dlights: Vec<([f32; 3], f32, [f32; 3])> = if opts.dynamic_lights {
                let mut list: Vec<([f32; 3], f32, [f32; 3])> = {
                    let sprays = self.particle_sprays.borrow();
                    sprays.iter().filter_map(|s| {
                        let start = s.dlight_start_time?;
                        if s.finished() { return None; }
                        let radius = (1.0 - (time_sec - start).max(0.0) * 0.25) * 200.0;
                        (radius > 0.0).then_some((s.emitter_origin, radius, [1.0, 1.0, 1.0]))
                    }).collect()
                };
                if let Some(visuals) = &ctf_visuals {
                    for visual in visuals {
                        if let Some(dl) = visual.dlight {
                            list.push(dl);
                        }
                    }
                }
                if opts.domination_active {
                    for pt in &self.dom_points {
                        if pt.owner_team == 1 {
                            list.push((pt.origin, 300.0, [16.0 / 255.0, 16.0 / 255.0, 1.0]));
                        } else if pt.owner_team == 2 {
                            list.push((pt.origin, 300.0, [1.0, 16.0 / 255.0, 16.0 / 255.0]));
                        }
                    }
                }
                for proj in projectiles {
                    let dl = match proj.weapon_idx {
                        3 => Some((proj.pos, 300.0, [1.0, 0.498, 0.0])),
                        5 => Some((proj.pos, 200.0, [1.0, 0.75, 0.0])),
                        6 => Some((proj.pos, 160.0, [0.3, 0.9, 1.0])),
                        8 => Some((proj.pos, 500.0, [0.0, 0.4, 1.0])),
                        _ => None,
                    };
                    if let Some(dl) = dl {
                        list.push(dl);
                    }
                }
                if opts.show_weapon && (muzzle_flash || weapon_fire_elapsed.is_some_and(|e| e <= 0.02)) {
                    let muzzle_col = match active_weapon {
                        0 | 1 | 2 | 4 => [0.988_235, 0.988_235, 0.988_235],
                        3 => [1.0, 0.498_039, 0.0],
                        5 | 6 | 7 | 8 => [1.0, 0.75, 0.0],
                        _ => [1.0, 0.9, 0.7],
                    };
                    let yaw_r = yaw_deg.to_radians();
                    let pitch_r = pitch_deg.to_radians();
                    let fwd = [-yaw_r.sin() * pitch_r.cos(), yaw_r.cos() * pitch_r.cos(), pitch_r.sin()];
                    let right = [yaw_r.cos(), yaw_r.sin(), 0.0];
                    let up = [yaw_r.sin() * pitch_r.sin(), -yaw_r.cos() * pitch_r.sin(), pitch_r.cos()];
                    let hand_sign = match weapon_hand { 1 => -1.0, 2 => 0.0, _ => 1.0 };
                    let mpos = [
                        cam_pos[0] + fwd[0] * 16.0 + right[0] * (6.0 * hand_sign) + up[0] * -4.0,
                        cam_pos[1] + fwd[1] * 16.0 + right[1] * (6.0 * hand_sign) + up[1] * -4.0,
                        cam_pos[2] + fwd[2] * 16.0 + right[2] * (6.0 * hand_sign) + up[2] * -4.0,
                    ];
                    let pulse = ((time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
                    list.push((mpos, pulse, muzzle_col));
                }
                for bot in &self.bots {
                    if bot.health > 0 && bot.fire_animation_remaining > 0.0 && (0.132 - bot.fire_animation_remaining) <= 0.02 {
                        let muzzle_col = match bot.active_weapon {
                            0 | 1 | 2 | 4 => [0.988_235, 0.988_235, 0.988_235],
                            3 => [1.0, 0.498_039, 0.0],
                            5 | 6 | 7 | 8 => [1.0, 0.75, 0.0],
                            _ => [1.0, 0.9, 0.7],
                        };
                        let pulse = ((time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
                        list.push(([bot.feet[0], bot.feet[1], bot.feet[2] + 36.0], pulse, muzzle_col));
                    }
                }
                if (opts.player_powerup_bits & (0x40 | 0x80 | 0x100)) != 0 {
                    // `ClientEmitPlayerFlagTrailEffects` (0x1000efe0): priority 0x40 Fatality > 0x80 Boomer > 0x100 Protector.
                    let col = if (opts.player_powerup_bits & 0x40) != 0 {
                        [0.4, 0.93, 0.91]
                    } else if (opts.player_powerup_bits & 0x80) != 0 {
                        [0.95, 0.82, 0.35]
                    } else {
                        [0.3, 0.92, 0.45]
                    };
                    let radius = 200.0 + ((time_sec * 1000.0) as u32 & 0x1f) as f32;
                    let origin = [cam_pos[0], cam_pos[1], cam_pos[2] - PLAYER_EYE_HEIGHT + 25.0];
                    list.push((origin, radius, col));
                }
                for bot in &self.bots {
                    if bot.health > 0 && bot.fire_animation_remaining > 0.112 {
                        let muzzle_col = match bot.active_weapon {
                            0 | 1 | 2 | 4 => [0.988_235, 0.988_235, 0.988_235],
                            3 => [1.0, 0.498_039, 0.0],
                            5 | 6 | 7 | 8 => [1.0, 0.75, 0.0],
                            _ => [1.0, 0.9, 0.7],
                        };
                        let (sy, cy) = bot.yaw.to_radians().sin_cos();
                        let fwd = [cy, sy, 0.0];
                        let right = [sy, -cy, 0.0];
                        let mpos = [
                            bot.feet[0] + fwd[0] * 20.0 + right[0] * 6.0,
                            bot.feet[1] + fwd[1] * 20.0 + right[1] * 6.0,
                            bot.feet[2] + PLAYER_EYE_HEIGHT - 8.0,
                        ];
                        let pulse = ((time_sec * 1000.0) as u32 & 0x31) as f32 + 200.0;
                        list.push((mpos, pulse, muzzle_col));
                    }
                }
                list
            } else {
                Vec::new()
            };
            let draw_loaded_flag = |model: &LoadedFlagModel, origin: [f32; 3], yaw: f32| {
                let (amb, dir_col, _) = self.sample_light_grid_and_dlights_scaled(origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                let shade = [
                    (amb[0] + dir_col[0] * 0.5).clamp(0.15, 1.0),
                    (amb[1] + dir_col[1] * 0.5).clamp(0.15, 1.0),
                    (amb[2] + dir_col[2] * 0.5).clamp(0.15, 1.0),
                ];
                glPushMatrix();
                glTranslatef(origin[0], origin[1], origin[2]);
                glRotatef(yaw, 0.0, 0.0, 1.0);
                // Layer 0 (`EQU.ses`): Map = $whiteimage, RGBGen 'Fixed', AlphaGen 'Fixed' = 1
                glDisable(GL_TEXTURE_2D);
                glColor4f(model.color[0] * shade[0], model.color[1] * shade[1], model.color[2] * shade[2], model.color[3]);
                glBegin(GL_TRIANGLES);
                for (verts, _) in &model.mesh.faces {
                    for k in 0..3 {
                        let v = model.mesh.vertices[verts[k] as usize];
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                // Layer 1 (`EQU.ses`): Map = env/chrome, TexGen = SphereMapEnvironment, Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA', AlphaGen 'Fixed' (0.2)
                #[cfg(not(target_os = "emscripten"))]
                if model.chrome_texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.chrome_texture_id);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthFunc(GL_EQUAL);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_GEN_S);
                    glEnable(GL_TEXTURE_GEN_T);
                    glTexGeni(GL_S, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                    glTexGeni(GL_T, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                    glColor4f(1.0, 1.0, 1.0, model.chrome_alpha);
                    glBegin(GL_TRIANGLES);
                    for (verts, _) in &model.mesh.faces {
                        let p0 = model.mesh.vertices[verts[0] as usize];
                        let p1 = model.mesh.vertices[verts[1] as usize];
                        let p2 = model.mesh.vertices[verts[2] as usize];
                        let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                        let w = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        if len > 1e-8 {
                            glNormal3f(n[0] / len, n[1] / len, n[2] / len);
                        }
                        for k in 0..3 {
                            let v = model.mesh.vertices[verts[k] as usize];
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    glDisable(GL_TEXTURE_GEN_S);
                    glDisable(GL_TEXTURE_GEN_T);
                    glDepthMask(1);
                    glDepthFunc(GL_LEQUAL);
                    glDisable(GL_BLEND);
                }
                glPopMatrix();
            };
            // CTF flags (`CSFlagObject::InitializeFlagOnSpawn` 0x10064df0,
            // `ClientEmitPlayerFlagTrailEffects` 0x1000efe0,
            // `CCObject::QueueClientFrameMediaObject` 0x1000f210).
            if let Some(visuals) = &ctf_visuals {
                for (team_idx, visual) in visuals.iter().enumerate() {
                    if !visual.visible_in_first_person {
                        continue;
                    }
                    if let Some(model) = self.ctf_flag_models[team_idx].as_ref() {
                        draw_loaded_flag(model, visual.origin, visual.yaw);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        let c = if team_idx == 0 { [0.2, 0.4, 1.0] } else { [1.0, 0.2, 0.2] };
                        let p = visual.origin;
                        glColor4f(c[0], c[1], c[2], 1.0);
                        glBegin(GL_TRIANGLES);
                        glVertex3f(p[0], p[1], p[2]);
                        glVertex3f(p[0], p[1], p[2] + 70.0);
                        glVertex3f(p[0] + 28.0, p[1], p[2] + 55.0);
                        glEnd();
                    }
                }
            }
            // Domination 3D control-point markers (`TeamControlPointSpawn` 0x1006bb30,
            // `TeamControlPointHandleTouch` 0x1006bc80).
            if opts.domination_active {
                let mark_yaw = (time_sec * 180.0).rem_euclid(360.0);
                for pt in &self.dom_points {
                    let model_idx = match pt.owner_team {
                        1 => 1,
                        2 => 2,
                        _ => 0,
                    };
                    if let Some(model) = self.dom_mark_models[model_idx].as_ref() {
                        draw_loaded_flag(model, pt.origin, mark_yaw);
                    }
                }
            }
            if let Some(ref model) = self.torch_model {
                for &(origin, pitch, yaw) in &self.torches {
                    let (amb, dir_col, _) = self.sample_light_grid_and_dlights_scaled(origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                    let shade = [
                        (amb[0] + dir_col[0] * 0.5).clamp(0.15, 1.0),
                        (amb[1] + dir_col[1] * 0.5).clamp(0.15, 1.0),
                        (amb[2] + dir_col[2] * 0.5).clamp(0.15, 1.0),
                    ];
                    if model.texture_id != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                        glColor4f(shade[0], shade[1], shade[2], 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        glColor4f(0.85 * shade[0], 0.7 * shade[1], 0.4 * shade[2], 1.0);
                    }
                    glPushMatrix();
                    glTranslatef(origin[0], origin[1], origin[2]);
                    glRotatef(yaw, 0.0, 0.0, 1.0);
                    if pitch != 0.0 {
                        glRotatef(pitch, 0.0, 1.0, 0.0);
                    }
                    glBegin(GL_TRIANGLES);
                    for (verts, uvs) in &model.mesh.faces {
                        for k in 0..3 {
                            let v = model.mesh.vertices[verts[k] as usize];
                            let uv = model.mesh.texcoords[uvs[k] as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    glPopMatrix();
                }
            }
            if opts.trees {
            for tree in &self.trees {
                glPushMatrix();
                if let Some(lift) = tree.attached_lift.and_then(|i| self.lifts.get(i)) {
                    glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
                }
                if let Some(rot) = tree.attached_rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                    glTranslatef(-rot.origin[0], -rot.origin[1], -rot.origin[2]);
                }
                let (ambient, direct, light_dir) = self.sample_light_grid_and_dlights_scaled(tree.origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                let shade_tri = |p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], tint: [f32; 3]| -> [f32; 3] {
                    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                    let nx = e1[1] * e2[2] - e1[2] * e2[1];
                    let ny = e1[2] * e2[0] - e1[0] * e2[2];
                    let nz = e1[0] * e2[1] - e1[1] * e2[0];
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    let dot = if len > 1e-6 {
                        ((nx * light_dir[0] + ny * light_dir[1] + nz * light_dir[2]) / len).max(0.0)
                    } else {
                        0.0
                    };
                    [
                        ((ambient[0] + dot * direct[0]) * tint[0]).clamp(0.0, 1.0),
                        ((ambient[1] + dot * direct[1]) * tint[1]).clamp(0.0, 1.0),
                        ((ambient[2] + dot * direct[2]) * tint[2]).clamp(0.0, 1.0),
                    ]
                };
                if !tree.bark_tris.is_empty() {
                    let tint = if tree.bark_tex != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, tree.bark_tex);
                        [1.0, 1.0, 1.0]
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        [0.45, 0.30, 0.18]
                    };
                    glBegin(GL_TRIANGLES);
                    for tri in tree.bark_tris.chunks_exact(3) {
                        let rgb = shade_tri(tri[0].0, tri[1].0, tri[2].0, tint);
                        glColor4f(rgb[0], rgb[1], rgb[2], 1.0);
                        for &(pos, uv) in tri {
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(pos[0], pos[1], pos[2]);
                        }
                    }
                    glEnd();
                }
                if !tree.leaf_tris.is_empty() {
                    let tint = if tree.leaf_tex != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, tree.leaf_tex);
                        glEnable(GL_ALPHA_TEST);
                        glAlphaFunc(GL_GEQUAL, 0.5);
                        [1.0, 1.0, 1.0]
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        [0.22, 0.55, 0.20]
                    };
                    glBegin(GL_TRIANGLES);
                    for tri in tree.leaf_tris.chunks_exact(3) {
                        let rgb = shade_tri(tri[0].0, tri[1].0, tri[2].0, tint);
                        glColor4f(rgb[0], rgb[1], rgb[2], 1.0);
                        for &(pos, uv) in tri {
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(pos[0], pos[1], pos[2]);
                        }
                    }
                    glEnd();
                    if tree.leaf_tex != 0 {
                        glDisable(GL_ALPHA_TEST);
                    }
                }
                glPopMatrix();
            }
            }
            // Pass 3: Active pickup SMD models write depth before translucent walls.
            for p in &self.pickups {
                if p.respawn_timer > 0.0 || opts.no_mesh_model {
                    continue;
                }
                let Some(model) = self.pickup_models.get(p.model_index) else {
                    continue;
                };
                if opts.simple_items {
                    let dx = p.origin[0] - cam_pos[0];
                    let dy = p.origin[1] - cam_pos[1];
                    let len = dx.hypot(dy).max(1e-4);
                    let right = [-dy / len, dx / len, 0.0];
                    let up = [0.0, 0.0, 1.0];
                    let tint = match p.kind {
                        PickupKind::Health { .. } => [0.25f32, 0.95, 0.35],
                        PickupKind::Armor { .. } => [0.30, 0.65, 1.0],
                        PickupKind::Weapon { .. } => [1.0, 0.82, 0.25],
                        PickupKind::Ammo { .. } => [1.0, 0.55, 0.20],
                        PickupKind::Powerup(_) => [0.85, 0.35, 1.0],
                        PickupKind::Medipack => [0.95, 0.95, 0.95],
                    };
                    let c = [p.origin[0], p.origin[1], p.origin[2] + 12.0];
                    let half = 11.0f32;
                    if model.texture_id != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                    }
                    glColor4f(tint[0], tint[1], tint[2], 1.0);
                    glBegin(GL_QUADS);
                    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                        let lx = (u * 2.0 - 1.0) * half;
                        let ly = (v * 2.0 - 1.0) * half;
                        glTexCoord2f(u, v);
                        glVertex3f(
                            c[0] + right[0] * lx + up[0] * ly,
                            c[1] + right[1] * lx + up[1] * ly,
                            c[2] + right[2] * lx + up[2] * ly,
                        );
                    }
                    glEnd();
                    continue;
                }
                let base_tint = if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    [1.0f32, 1.0, 1.0]
                } else {
                    glDisable(GL_TEXTURE_2D);
                    [0.85, 0.85, 0.35]
                };
                // Approximate rotation; original timing remains unknown.
                let spin = pickup_visual_yaw(p.kind, p.yaw, time_sec);
                let (amb, dir_col, ldir) = if opts.model_lighting {
                    self.sample_light_grid_and_dlights_scaled(p.origin, &dlights, opts.ambient_light_scale, opts.direct_light_scale)
                } else {
                    ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                };
                let (sy, cy) = spin.to_radians().sin_cos();
                let local_ldir = [
                    ldir[0] * cy + ldir[1] * sy,
                    -ldir[0] * sy + ldir[1] * cy,
                    ldir[2],
                ];
                glPushMatrix();
                glTranslatef(p.origin[0], p.origin[1], p.origin[2]);
                glRotatef(spin, 0.0, 0.0, 1.0);
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &model.mesh.faces {
                    let p0 = model.mesh.vertices[verts[0] as usize];
                    let p1 = model.mesh.vertices[verts[1] as usize];
                    let p2 = model.mesh.vertices[verts[2] as usize];
                    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                    let nx = e1[1] * e2[2] - e1[2] * e2[1];
                    let ny = e1[2] * e2[0] - e1[0] * e2[2];
                    let nz = e1[0] * e2[1] - e1[1] * e2[0];
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    let dot = if len > 1e-6 {
                        ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                    } else {
                        0.0
                    };
                    glColor4f(
                        ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                        ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                        ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                        1.0,
                    );
                    for k in 0..3 {
                        let v = model.mesh.vertices[verts[k] as usize];
                        let uv = model.mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                glPopMatrix();
            }
            if let Some((pfeet, pyaw, pvel, pweapon)) = opts.third_person_player
                && !opts.third_person_player_death.is_some_and(|(_, _, gibbed)| gibbed)
                && let Some(model) = self.local_player_model.as_ref().or_else(|| self.bot_models.iter().flatten().next())
            {
                let slots = if let Some((death_age, death_variant, _)) = opts.third_person_player_death {
                    bot_death_slot(&model.actions, death_age, death_variant).map(|s| vec![s])
                } else {
                    bot_animation_slots(&model.actions, pvel, time_sec, None, pweapon, 0.0)
                };
                let pose = slots.and_then(|slots| {
                    let skeleton = model.model.mesh.skeleton.as_ref()?;
                    let source = model.model.mesh.rigid_source_vertices.as_deref()?;
                    let matrices = skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots, true, &[]).ok()
                        .or_else(|| skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots[..1], true, &[]).ok())?;
                    let vertices = skeleton.rigid_vertices_from_matrices(source, &matrices).ok()?;
                    Some((vertices, matrices))
                });
                let weapon_matrix = pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)));
                let model = &model.model;
                let vertices = pose.as_ref().map(|(v, _)| v.as_slice()).unwrap_or(&model.mesh.vertices);
                let (amb, dir_col, dir_vec) = self.sample_light_grid_and_dlights_scaled(
                    [pfeet[0], pfeet[1], pfeet[2] + PLAYER_EYE_HEIGHT * 0.5],
                    &dlights,
                    opts.ambient_light_scale,
                    opts.direct_light_scale,
                );
                let light = [
                    (amb[0] + dir_col[0] * (0.5 + 0.5 * dir_vec[2].abs())).clamp(0.15, 1.0),
                    (amb[1] + dir_col[1] * (0.5 + 0.5 * dir_vec[2].abs())).clamp(0.15, 1.0),
                    (amb[2] + dir_col[2] * (0.5 + 0.5 * dir_vec[2].abs())).clamp(0.15, 1.0),
                ];
                glPushMatrix();
                glTranslatef(pfeet[0], pfeet[1], pfeet[2]);
                glRotatef(pyaw + 90.0, 0.0, 0.0, 1.0);
                if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    glColor4f(light[0], light[1], light[2], 1.0);
                } else {
                    glDisable(GL_TEXTURE_2D);
                    glColor4f(0.55 * light[0], 0.58 * light[1], 0.62 * light[2], 1.0);
                }
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &model.mesh.faces {
                    for k in 0..3 {
                        let [x, y, z] = vertices[verts[k] as usize];
                        let uv = model.mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(x, y, z);
                    }
                }
                glEnd();
                if let (Some(matrix), Some(weapon)) = (
                    weapon_matrix,
                    self.hand_models.get(pweapon).and_then(|w| w.as_ref()).or(self.hand_models[0].as_ref()),
                ) {
                    let weapon_name = WEAPONS.get(pweapon).map_or(WEAPONS[0].hand_smd, |w| w.hand_smd);
                    if let Some((mesh, hidden)) = weapon.attachment.as_ref().and_then(|mesh|
                        mesh.skeleton.as_ref()
                            .and_then(|s| s.shipped_hand_flash_range(weapon_name.as_bytes()))
                            .map(|hidden| (mesh, hidden))) {
                        if weapon.texture_id != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, weapon.texture_id);
                            glColor4f(1.0, 1.0, 1.0, 1.0);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            glColor4f(0.75, 0.75, 0.75, 1.0);
                        }
                        glPushMatrix();
                        glMultMatrixf(matrix.as_ptr());
                        glBegin(GL_TRIANGLES);
                        for (verts, uvs) in &mesh.faces {
                            if crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden) {
                                continue;
                            }
                            for k in 0..3 {
                                let v = mesh.vertices[verts[k] as usize];
                                let uv = mesh.texcoords[uvs[k] as usize];
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(v[0], v[1], v[2]);
                            }
                        }
                        glEnd();
                        glPopMatrix();
                    }
                }
                glPopMatrix();
            }
            // Approximate locomotion; fall back to the static pose when the
            // animation or skeleton is missing or unsupported.
            for (bot, model) in self.bots.iter().zip(&self.bot_models) {
                let Some(model) = model else { continue };
                let fire_age = (bot.fire_animation_remaining > 0.0)
                    .then_some(0.132 - bot.fire_animation_remaining);
                let slots = if bot.health <= 0 {
                    bot_death_slot(&model.actions, (BOT_RESPAWN_DELAY - bot.respawn_timer).max(0.0), bot.death_variant)
                        .map(|slot| vec![slot])
                } else {
                    bot_animation_slots(&model.actions, bot.velocity, time_sec, fire_age, bot.active_weapon, bot.pain_animation_remaining)
                };
                // Avoid showing an upright static corpse when no death action exists or when gibbed.
                if bot.health <= 0 && (bot.gibbed || slots.is_none()) { continue; }
                let pose = slots
                    .and_then(|slots| {
                        let skeleton = model.model.mesh.skeleton.as_ref()?;
                        let source = model.model.mesh.rigid_source_vertices.as_deref()?;
                        let waist_override = bot.health > 0
                            && (bot.fire_animation_remaining > 0.0
                                || (bot.crouching && bot.velocity[0].hypot(bot.velocity[1]) >= 10.0));
                        let rotations: Vec<(usize, [f32; 3])> = if waist_override {
                            skeleton.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist"))
                                .map(|waist_idx| vec![(waist_idx, [32.76, 0.0, 0.0])])
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        };
                        let matrices = skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots, true, &rotations).ok()
                            .or_else(|| skeleton.layered_pose_matrices_with_rotations(&model.actions, &slots[..1], true, &rotations).ok())?;
                        let vertices = skeleton.rigid_vertices_from_matrices(source, &matrices).ok()?;
                        Some((vertices, matrices))
                    });
                if bot.health <= 0 && pose.is_none() { continue; }
                let weapon_matrix = if bot.health > 0 {
                    pose.as_ref().and_then(|(_, matrices)| model.weapon_bone.and_then(|index| matrices.get(index)))
                } else { None };
                let model = &model.model;
                let vertices = pose.as_ref().map(|(vertices, _)| vertices.as_slice()).unwrap_or(&model.mesh.vertices);
                let (amb, dir_col, ldir) = self.sample_light_grid_and_dlights_scaled(bot.feet, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                let yaw_rad = bot.yaw.to_radians();
                let (sy, cy) = yaw_rad.sin_cos();
                let local_ldir = [
                    ldir[0] * cy + ldir[1] * sy,
                    -ldir[0] * sy + ldir[1] * cy,
                    ldir[2],
                ];
                let base_tint = if model.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    [1.0f32, 1.0, 1.0]
                } else {
                    glDisable(GL_TEXTURE_2D);
                    [0.75, 0.75, 0.75]
                };
                glPushMatrix();
                glTranslatef(bot.feet[0], bot.feet[1], bot.feet[2]);
                glRotatef(bot.yaw, 0.0, 0.0, 1.0);
                glBegin(GL_TRIANGLES);
                for (verts, uvs) in &model.mesh.faces {
                    let p0 = vertices[verts[0] as usize];
                    let p1 = vertices[verts[1] as usize];
                    let p2 = vertices[verts[2] as usize];
                    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                    let nx = e1[1] * e2[2] - e1[2] * e2[1];
                    let ny = e1[2] * e2[0] - e1[0] * e2[2];
                    let nz = e1[0] * e2[1] - e1[1] * e2[0];
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    let raw_dot = if len > 1e-6 {
                        ((nx * local_ldir[0] + ny * local_ldir[1] + nz * local_ldir[2]) / len).max(0.0)
                    } else {
                        0.0
                    };
                    let mut dot = if opts.hw_lights { raw_dot * 1.15 + raw_dot * raw_dot * 0.25 } else { raw_dot };
                    if opts.bump_mapping {
                        dot = (dot * 1.12 - 0.04).max(0.0);
                    }
                    glColor4f(
                        ((amb[0] + dot * dir_col[0]) * base_tint[0]).clamp(0.0, 1.0),
                        ((amb[1] + dot * dir_col[1]) * base_tint[1]).clamp(0.0, 1.0),
                        ((amb[2] + dot * dir_col[2]) * base_tint[2]).clamp(0.0, 1.0),
                        1.0,
                    );
                    for k in 0..3 {
                        let v = vertices[verts[k] as usize];
                        let uv = model.mesh.texcoords[uvs[k] as usize];
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                }
                glEnd();
                if opts.enhanced_shadows
                    && bot.health > 0
                    && (opts.no_vis || self.clusters_visible_with_portals(pvs_cam_pos, bot.feet, opts.portals))
                {
                    let edges = collect_stencil_silhouette_edges(vertices, &model.mesh.faces, local_ldir);
                    if !edges.is_empty() {
                        stencil_shadow_volumes.push((bot.feet, bot.yaw, local_ldir, edges));
                    }
                }
                if let (Some(matrix), Some(weapon)) = (
                    weapon_matrix,
                    self.hand_models.get(bot.active_weapon).and_then(|w| w.as_ref()).or(self.hand_models[0].as_ref()),
                ) {
                    let weapon_name = WEAPONS.get(bot.active_weapon).map_or(WEAPONS[0].hand_smd, |w| w.hand_smd);
                    if let Some((mesh, hidden)) = weapon.attachment.as_ref().and_then(|mesh|
                        mesh.skeleton.as_ref()
                            .and_then(|s| s.shipped_hand_flash_range(weapon_name.as_bytes()))
                            .map(|hidden| (mesh, hidden))) {
                        if weapon.texture_id != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, weapon.texture_id);
                            glColor4f(1.0, 1.0, 1.0, 1.0);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            glColor4f(0.75, 0.75, 0.75, 1.0);
                        }
                        glPushMatrix();
                        glMultMatrixf(matrix.as_ptr());
                        glBegin(GL_TRIANGLES);
                        for (verts, uvs) in &mesh.faces {
                            if crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden) {
                                continue;
                            }
                            for k in 0..3 {
                                let v = mesh.vertices[verts[k] as usize];
                                let uv = mesh.texcoords[uvs[k] as usize];
                                glTexCoord2f(uv[0], uv[1]);
                                glVertex3f(v[0], v[1], v[2]);
                            }
                        }
                        glEnd();
                        if bot.fire_animation_remaining > 0.0 {
                            if weapon.flash_texture_id != 0 {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, weapon.flash_texture_id);
                                glColor4f(1.0, 1.0, 1.0, 1.0);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                                let c = WEAPONS.get(bot.active_weapon).map_or(WEAPONS[0].color, |w| w.color);
                                glColor4f(c[0], c[1], c[2], 0.85);
                            }
                            glEnable(GL_BLEND);
                            glBlendFunc(weapon.flash_blend.0, weapon.flash_blend.1);
                            glDepthMask(0);
                            glBegin(GL_TRIANGLES);
                            for (verts, uvs) in &mesh.faces {
                                if !crate::renderer::formats::smd::face_in_vertex_range(*verts, hidden) {
                                    continue;
                                }
                                for k in 0..3 {
                                    let v = mesh.vertices[verts[k] as usize];
                                    let uv = mesh.texcoords[uvs[k] as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v[0], v[1], v[2]);
                                }
                            }
                            glEnd();
                            glDepthMask(1);
                            glDisable(GL_BLEND);
                        }
                        glPopMatrix();
                    }
                }
                glPopMatrix();
                if bot.health > 0
                    && (opts.team_game || ctf.is_some())
                    && bot.roster.option(b"t") == Some(b"1")
                    && let Some((spec, frames)) = &self.impact_anims.friend_sprite
                {
                    let inst = PolyBlendInstance {
                        origin: [bot.feet[0], bot.feet[1], bot.feet[2] + 70.0],
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: 0.0,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                    };
                    let (yr, pr) = (yaw_deg.to_radians(), pitch_deg.to_radians());
                    let bot_cam_right = [yr.cos(), yr.sin(), 0.0];
                    let bot_cam_up = [yr.sin() * pr.sin(), -yr.cos() * pr.sin(), pr.cos()];
                    glEnable(GL_BLEND);
                    draw_poly_blend_instance(&inst, cam_pos, bot_cam_right, bot_cam_up, self.sun_dir, time_sec);
                    glDisable(GL_BLEND);
                }
            }

            // Dynamic lights attached to active effect objects (`dwEffects & 0x100` in ShineEng 0x1000ec40)
            // and carried CTF flags (`ClientEmitPlayerFlagTrailEffects` 0x1000efe0), matching
            // RenderDynamicLightPassesForCurrentMesh (0x20073200) 0x100023: GL_DST_COLOR, GL_ONE + dlight spot texture.
            if opts.dynamic_lights && !dlights.is_empty() && self.dlight_spot_texture != 0 {
                {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, self.dlight_spot_texture);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_DST_COLOR, GL_ONE);
                    glDepthMask(0);
                    glDepthFunc(GL_EQUAL);
                    for &(lpos, lrad, lcol) in &dlights {
                        if lrad <= 0.0 {
                            continue;
                        }
                        let inv_rad = 1.0 / lrad;
                        for surf in &self.surfaces {
                            if !matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
                                || surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken))
                            {
                                continue;
                            }
                            if lpos[0] + lrad < surf.bounds_min[0] || lpos[0] - lrad > surf.bounds_max[0]
                                || lpos[1] + lrad < surf.bounds_min[1] || lpos[1] - lrad > surf.bounds_max[1]
                                || lpos[2] + lrad < surf.bounds_min[2] || lpos[2] - lrad > surf.bounds_max[2]
                            {
                                continue;
                            }
                            let lift = surf.mover.and_then(|i| self.lifts.get(i));
                            let rot = surf.rotator.and_then(|i| self.rotators.get(i));
                            let mut local_lpos = lpos;
                            if let Some(lift) = lift {
                                for i in 0..3 { local_lpos[i] -= lift.direction[i] * lift.offset; }
                            }
                            if let Some(rot) = rot {
                                local_lpos = rot.local_point(local_lpos, time_sec);
                            }
                            glPushMatrix();
                            if let Some(lift) = lift {
                                glTranslatef(lift.direction[0] * lift.offset, lift.direction[1] * lift.offset, lift.direction[2] * lift.offset);
                            }
                            if let Some(rot) = rot {
                                glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                                glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                            }
                            let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                            glBegin(GL_TRIANGLES);
                            for tri in lod_indices.chunks_exact(3) {
                                let vs = [
                                    &surf.vertices[tri[0] as usize],
                                    &surf.vertices[tri[1] as usize],
                                    &surf.vertices[tri[2] as usize],
                                ];
                                let mut out_mask = 0x0fu8;
                                let mut uvs = [[0.0f32; 2]; 3];
                                let mut z_attens = [0.0f32; 3];
                                for (i, v) in vs.iter().enumerate() {
                                    let u = (local_lpos[0] - v.position[0]) * inv_rad + 0.5;
                                    let vt = (local_lpos[1] - v.position[1]) * inv_rad + 0.5;
                                    uvs[i] = [u, vt];
                                    let mut mask = 0u8;
                                    if u < 0.0 { mask |= 1; } else if u > 1.0 { mask |= 2; }
                                    if vt < 0.0 { mask |= 4; } else if vt > 1.0 { mask |= 8; }
                                    out_mask &= mask;
                                    let dz = (local_lpos[2] - v.position[2]).abs();
                                    z_attens[i] = if dz >= lrad {
                                        0.0
                                    } else if dz >= lrad * 0.5 {
                                        ((lrad - dz) * inv_rad) * 2.0
                                    } else {
                                        1.0
                                    };
                                }
                                if out_mask != 0 || (z_attens[0] <= 0.0 && z_attens[1] <= 0.0 && z_attens[2] <= 0.0) {
                                    continue;
                                }
                                for ((v, uv), a) in vs.into_iter().zip(uvs).zip(z_attens) {
                                    glColor4f(lcol[0] * a, lcol[1] * a, lcol[2] * a, 1.0);
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v.position[0], v.position[1], v.position[2]);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                    }
                    glDepthFunc(GL_LEQUAL);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            if opts.smooth_dlights && opts.dynamic_lights && !dlights.is_empty() {
                // DrawDynamicLightDebugMarker (0x20056280) / RenderViewAndCollectVisibleScene (0x20057135):
                // 16-segment additive GL_TRIANGLE_FAN glow facing camera.
                let yr = yaw_deg.to_radians();
                let pr = pitch_deg.to_radians();
                let fwd = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                let right = [yr.cos(), yr.sin(), 0.0];
                let up = [
                    right[1] * fwd[2] - right[2] * fwd[1],
                    right[2] * fwd[0] - right[0] * fwd[2],
                    right[0] * fwd[1] - right[1] * fwd[0],
                ];
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE, GL_ONE);
                glDepthMask(0);
                for &(lpos, lrad, lcol) in &dlights {
                    if lrad <= 0.0 {
                        continue;
                    }
                    let center = [
                        lpos[0] - fwd[0] * (lrad * 0.35),
                        lpos[1] - fwd[1] * (lrad * 0.35),
                        lpos[2] - fwd[2] * (lrad * 0.35),
                    ];
                    glBegin(0x0006); // GL_TRIANGLE_FAN
                    glColor4f(lcol[0] * 0.2, lcol[1] * 0.2, lcol[2] * 0.2, 1.0);
                    glVertex3f(center[0], center[1], center[2]);
                    glColor4f(0.0, 0.0, 0.0, 1.0);
                    for i in (0..=16).rev() {
                        let angle = (i as f32) * (std::f32::consts::TAU / 16.0);
                        let (s, c) = angle.sin_cos();
                        glVertex3f(
                            lpos[0] + (up[0] * s - right[0] * c) * lrad,
                            lpos[1] + (up[1] * s - right[1] * c) * lrad,
                            lpos[2] + (up[2] * s - right[2] * c) * lrad,
                        );
                    }
                    glEnd();
                }
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glDepthMask(1);
                glDisable(GL_BLEND);
                glEnable(GL_TEXTURE_2D);
            }

            // Pass 4: Sort translucent and additive surfaces by their
            // transformed center in eye space. Intersections remain approximate.
            let mut view = [0.0f32; 16];
            glGetFloatv(GL_MODELVIEW_MATRIX, view.as_mut_ptr());
            let mut translucent = Vec::new();
            for surf in &self.surfaces {
                if surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)) {
                    continue;
                }
                if matches!(surf.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout | SurfaceBlend::Sky) {
                    continue;
                }
                let depth = surface_eye_depth(surf.center,
                    surf.rotator.and_then(|i| self.rotators.get(i)),
                    surf.mover.and_then(|i| self.lifts.get(i)), time_sec, &view);
                translucent.push((depth, surf));
            }
            sort_back_to_front(&mut translucent);
            glEnable(GL_BLEND);
            glDepthMask(0);
            for (_, surf) in translucent {
                let alpha = match surf.blend {
                    SurfaceBlend::Opaque | SurfaceBlend::Cutout | SurfaceBlend::Sky => continue,
                    SurfaceBlend::Alpha(a) => {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        a
                    }
                    SurfaceBlend::VertDecay(_) => {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        1.0
                    }
                    SurfaceBlend::Additive | SurfaceBlend::AdditiveAlpha => {
                        let (src, dst) = additive_blend_factors(surf.blend).unwrap();
                        glBlendFunc(src, dst);
                        1.0
                    }
                };
                apply_cull_mode(surf.cull_mode);
                let texture_id = surf.texture_at(time_sec);
                if texture_id != 0 && !opts.no_bind_textures {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, texture_id);
                } else {
                    glDisable(GL_TEXTURE_2D);
                }
                glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], alpha);
                glPushMatrix();
                if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                    let t = lift.translation();
                    glTranslatef(t[0], t[1], t[2]);
                }
                if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                }
                if let Some(layers) = surf.tesla_layers {
                    glEnable(GL_TEXTURE_2D);
                    if let Some(base_tex) = layers.base_opaque {
                        // tesla4/tesla5 draw an opaque base layer (depth write on,
                        // no blend) before the additive electric and grid1 layers.
                        glDisable(GL_BLEND);
                        glDepthMask(1);
                        glBindTexture(GL_TEXTURE_2D, base_tex);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBegin(GL_TRIANGLES);
                        for &idx in &surf.indices {
                            let v = &surf.vertices[idx as usize];
                            glTexCoord2f(v.texture_uv[0], v.texture_uv[1]);
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                        }
                        glEnd();
                        glEnable(GL_BLEND);
                        glDepthMask(0);
                    } else if layers.use_lightmap_env && lightmaps && surf.lightmap_id != 0 {
                        // tesla0's first layer modulates the scene behind this
                        // additive plane using an environment-mapped lightmap.
                        let mut eye = cam_pos;
                        if let Some(lift) = surf.mover.and_then(|i| self.lifts.get(i)) {
                            for i in 0..3 { eye[i] -= lift.direction[i] * lift.offset; }
                        }
                        if let Some(rot) = surf.rotator.and_then(|i| self.rotators.get(i)) {
                            eye = rot.local_point(eye, time_sec);
                        }
                        glBindTexture(GL_TEXTURE_2D, surf.lightmap_id);
                        glBlendFunc(GL_DST_COLOR, GL_ZERO);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBegin(GL_TRIANGLES);
                        for triangle in surf.indices.chunks_exact(3) {
                            let vertices = [ &surf.vertices[triangle[0] as usize],
                                &surf.vertices[triangle[1] as usize], &surf.vertices[triangle[2] as usize] ];
                            let coords = vertices.map(|v|
                                crate::renderer::formats::slv_geometry::environment_texture_uv(
                                    v.position, v.normal, eye, [1.0, 1.0]));
                            if let [Some(a), Some(b), Some(c)] = coords {
                                for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v.position[0], v.position[1], v.position[2]);
                                }
                            }
                        }
                        glEnd();
                    }
                    glBlendFunc(GL_ONE, GL_ONE);
                    for (layer, texture) in layers.electric.into_iter().enumerate() {
                        if texture == 0 { continue; }
                        glBindTexture(GL_TEXTURE_2D, texture);
                        let brightness = tesla_brightness(layer, time_sec);
                        glColor4f(brightness, brightness, brightness, 1.0);
                        glBegin(GL_TRIANGLES);
                        for &idx in &surf.indices {
                            let v = &surf.vertices[idx as usize];
                            let uv = tesla_uv(v.texture_uv, v.position, layer, time_sec);
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                        }
                        glEnd();
                    }
                    if let Some(grid_tex) = layers.grid {
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                        glBindTexture(GL_TEXTURE_2D, grid_tex);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        glBegin(GL_TRIANGLES);
                        for &idx in &surf.indices {
                            let v = &surf.vertices[idx as usize];
                            glTexCoord2f(v.texture_uv[0], v.texture_uv[1]);
                            glVertex3f(v.position[0], v.position[1], v.position[2]);
                        }
                        glEnd();
                    }
                } else if let SurfaceBlend::VertDecay(decay) = surf.blend {
                    glBegin(GL_TRIANGLES);
                    for &idx in &surf.indices {
                        let v = &surf.vertices[idx as usize];
                        let alpha = vert_decay_alpha(decay, surf.decay_max_z, v.position[2]).unwrap_or(0);
                        let uv = apply_texcoord_mods(v.texture_uv, v.position, time_sec, &surf.tc_mods);
                        glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], f32::from(alpha) / 255.0);
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v.position[0], v.position[1], v.position[2]);
                    }
                    glEnd();
                } else if !surf.additive_env_layers.is_empty() {
                    self.draw_additive_env_layers(surf, cam_pos, time_sec);
                } else {
                    let lod_indices = surface_lod_indices(surf, cam_pos, cam_forward, curve_lod_bias);
                draw_surface_animated_base(surf, &lod_indices, cam_pos, surf.rotator.and_then(|i| self.rotators.get(i)), time_sec, opts.wave_scale);
                }
                if !surf.extra_wall_layers.is_empty() {
                    draw_extra_wall_layers(
                        surf,
                        cam_pos,
                        surf.rotator.and_then(|i| self.rotators.get(i)),
                        time_sec,
                        opts.wave_scale,
                    );
                }
                glPopMatrix();
            }

            // Depth-occluded coronas matching RendOGL ComputeDepthOccludedSpriteColor:
            // project center, sample GL_DEPTH_COMPONENT at (sx, sy), linearize,
            // fade out when occluded by >= 24 units in front of sprite, and fade smoothly.
            glDisable(GL_CULL_FACE);
            let mut proj = [0.0f32; 16];
            let mut viewport = [0 as c_int; 4];
            glGetFloatv(GL_PROJECTION_MATRIX, proj.as_mut_ptr());
            glGetIntegerv(GL_VIEWPORT, viewport.as_mut_ptr());
            let prev_flare_time = self.last_flare_time.get();
            let flare_dt = if time_sec > prev_flare_time {
                (time_sec - prev_flare_time).clamp(0.0, 0.1)
            } else {
                0.016
            };
            self.last_flare_time.set(time_sec);
            let fade_step = (flare_dt * opts.corona_fade.max(0.0)).clamp(0.02, 1.0);
            let right = [view[0], view[4], view[8]];
            let up = [view[1], view[5], view[9]];
            glEnable(GL_BLEND);
            glBlendFunc(GL_ONE, GL_ONE);
            glDepthMask(0);
            glDisable(GL_DEPTH_TEST);
            glEnable(GL_TEXTURE_2D);
            if opts.coronas {
            let surf_flares = self.surfaces.iter()
                .filter(|surf| !surf.breakable.is_some_and(|i| self.breakables.get(i).is_some_and(|b| b.broken)))
                .filter_map(|surf| surf.flare.as_ref().map(|flare| (flare, surf.mover, surf.rotator)));
            let entity_flares = self.map_effect_flares.iter().map(|flare| {
                (flare, flare.attached_lift, flare.attached_rotator)
            });
            for (flare, mover, rotator) in surf_flares.chain(entity_flares) {
                let style_on = !opts.light_styles || flare.light_style.is_none_or(|style_idx| {
                    self.light_styles
                        .iter()
                        .find(|s| s.style_index == style_idx)
                        .is_none_or(|s| s.on)
                });
                let lift = mover.and_then(|i| self.lifts.get(i));
                let mut center = flare.center;
                let mut normal = flare.normal;
                if let Some(rot) = rotator.and_then(|i| self.rotators.get(i)) {
                    center = rot.transform_point(center, time_sec);
                    let origin_xf = rot.transform_point([0.0; 3], time_sec);
                    let tip_xf = rot.transform_point(normal, time_sec);
                    normal = [tip_xf[0] - origin_xf[0], tip_xf[1] - origin_xf[1], tip_xf[2] - origin_xf[2]];
                }
                if let Some(lift) = lift {
                    for i in 0..3 { center[i] += lift.direction[i] * lift.offset; }
                }
                for i in 0..3 { center[i] += normal[i] * flare.offset; }
                let to_camera = std::array::from_fn::<_, 3, _>(|i| cam_pos[i] - center[i]);
                let distance = to_camera.iter().map(|v| v * v).sum::<f32>().sqrt();
                if distance <= 1.0 || !distance.is_finite() { continue; }

                let break_fade = flare_fade_factor(flare.fade_start_time, flare.fade_end_time, time_sec);
                let mut visible = style_on && break_fade > 0.001;
                let mut normal_scale = 1.0f32;
                if visible && !flare.emit_point {
                    let dot = (to_camera[0] * normal[0] + to_camera[1] * normal[1] + to_camera[2] * normal[2]) / distance;
                    if dot <= 0.0 {
                        visible = false;
                    } else {
                        normal_scale = dot;
                    }
                }
                if visible {
                    let ex = view[0] * center[0] + view[4] * center[1] + view[8] * center[2] + view[12];
                    let ey = view[1] * center[0] + view[5] * center[1] + view[9] * center[2] + view[13];
                    let ez = view[2] * center[0] + view[6] * center[1] + view[10] * center[2] + view[14];
                    let ew = view[3] * center[0] + view[7] * center[1] + view[11] * center[2] + view[15];
                    let cx = proj[0] * ex + proj[4] * ey + proj[8] * ez + proj[12] * ew;
                    let cy = proj[1] * ex + proj[5] * ey + proj[9] * ez + proj[13] * ew;
                    let cz = proj[2] * ex + proj[6] * ey + proj[10] * ez + proj[14] * ew;
                    let cw = proj[3] * ex + proj[7] * ey + proj[11] * ez + proj[15] * ew;
                    if cw <= 0.0 {
                        visible = false;
                    } else {
                        let ndc_x = cx / cw;
                        let ndc_y = cy / cw;
                        let ndc_z = cz / cw;
                        if ndc_x.abs() >= 1.0 || ndc_y.abs() >= 1.0 || ndc_z <= -1.0 || ndc_z >= 1.0 {
                            visible = false;
                        } else {
                            let sx = viewport[0] + ((ndc_x * 0.5 + 0.5) * viewport[2] as f32) as c_int;
                            let sy = viewport[1] + ((ndc_y * 0.5 + 0.5) * viewport[3] as f32) as c_int;
                            let mut depth_sample = 1.0f32;
                            glReadPixels(
                                sx,
                                sy,
                                1,
                                1,
                                GL_DEPTH_COMPONENT,
                                GL_FLOAT,
                                (&mut depth_sample as *mut f32).cast(),
                            );
                            if depth_sample < 0.999_999 {
                                let denom = (2.0 * depth_sample - 1.0) * proj[11] - proj[10];
                                if denom.abs() > 1e-6 {
                                    let z_buf = proj[14] / denom;
                                    if z_buf - ez >= 24.0 {
                                        visible = false;
                                    }
                                }
                            }
                        }
                    }
                }
                let target_alpha = if visible { 1.0 } else { 0.0 };
                let prev_alpha = flare.fade_alpha.get();
                let next_alpha = if target_alpha > prev_alpha {
                    (prev_alpha + fade_step).min(1.0)
                } else {
                    (prev_alpha - fade_step).max(0.0)
                };
                flare.fade_alpha.set(next_alpha);
                if next_alpha <= 0.001 { continue; }

                for i in 0..3 { center[i] += to_camera[i] / distance; }
                glBindTexture(GL_TEXTURE_2D, flare.texture_id);
                let r = (flare.color[0] * normal_scale).clamp(0.0, 1.0) * next_alpha * break_fade;
                let g = (flare.color[1] * normal_scale).clamp(0.0, 1.0) * next_alpha * break_fade;
                let b = (flare.color[2] * normal_scale).clamp(0.0, 1.0) * next_alpha * break_fade;
                glColor4f(r, g, b, 1.0);
                // EmitSpriteQuadVertices (0x2002f950): negative Scale scales linearly with distance.
                let half_size = if flare.scale < 0.0 {
                    distance * (-flare.scale) * 0.1
                } else if flare.scale > 0.0 {
                    flare.scale
                } else {
                    10.0
                };
                glBegin(GL_QUADS);
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let x = (u * 2.0 - 1.0) * half_size;
                    let y = (v * 2.0 - 1.0) * half_size;
                    glTexCoord2f(u, v);
                    glVertex3f(center[0] + right[0] * x + up[0] * y,
                        center[1] + right[1] * x + up[1] * y,
                        center[2] + right[2] * x + up[2] * y);
                }
                glEnd();
            }
            }
            glEnable(GL_DEPTH_TEST);
            glDepthMask(1);
            glDisable(GL_BLEND);

            // Persistent teleporter client_effect ("Teleporter" / Lens/a03 whirl spray)
            if opts.particles {
                let mut sprays = self.teleporter_sprays.borrow_mut();
                if !sprays.is_empty() {
                    for spray in sprays.iter_mut() {
                        spray.step(flare_dt, time_sec);
                    }
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE);
                    glDepthMask(0);
                    if self.teleporter_effect_texture != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, self.teleporter_effect_texture);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                    }
                    for spray in sprays.iter() {
                        for p in &spray.particles {
                            let pos = [
                                spray.emitter_origin[0] + p.position[0],
                                spray.emitter_origin[1] + p.position[1],
                                spray.emitter_origin[2] + p.position[2],
                            ];
                            glColor4f(
                                p.color[0].clamp(0.0, 1.0),
                                p.color[1].clamp(0.0, 1.0),
                                p.color[2].clamp(0.0, 1.0),
                                p.color[3].clamp(0.0, 1.0),
                            );
                            glBegin(GL_QUADS);
                            let half_size = p.size * 0.5;
                            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                                let x = (u * 2.0 - 1.0) * half_size;
                                let y = (v * 2.0 - 1.0) * half_size;
                                glTexCoord2f(u, v);
                                glVertex3f(
                                    pos[0] + right[0] * x + up[0] * y,
                                    pos[1] + right[1] * x + up[1] * y,
                                    pos[2] + right[2] * x + up[2] * y,
                                );
                            }
                            glEnd();
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // PolyBlend & AnimPolyBlend client_effect / map_effect sprites
            if !self.poly_blends.is_empty() {
                let yr = yaw_deg.to_radians();
                let pr = pitch_deg.to_radians();
                let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                let cam_right = [yr.cos(), yr.sin(), 0.0];
                let cam_up = [
                    cam_right[1] * forward[2] - cam_right[2] * forward[1],
                    cam_right[2] * forward[0] - cam_right[0] * forward[2],
                    cam_right[0] * forward[1] - cam_right[1] * forward[0],
                ];
                glEnable(GL_BLEND);
                glDepthMask(0);
                for pb in &self.poly_blends {
                    if !pb.enabled {
                        continue;
                    }
                    if pb.attached_lift.is_some() || pb.attached_rotator.is_some() {
                        let mut live = pb.clone();
                        if let Some(lift) = pb.attached_lift.and_then(|i| self.lifts.get(i)) {
                            for k in 0..3 {
                                live.origin[k] += lift.direction[k] * lift.offset;
                            }
                        }
                        if let Some(rot) = pb.attached_rotator.and_then(|i| self.rotators.get(i)) {
                            live.origin = rot.transform_point(live.origin, time_sec);
                        }
                        draw_poly_blend_instance(&live, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    } else {
                        draw_poly_blend_instance(pb, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                }
                glDepthMask(1);
                glDisable(GL_BLEND);
            }

            // Global SunFlares lens-flare chain (RendOGL.dll RenderGlobalSunFlareElements 0x20071d40)
            if opts.lens_flares && !self.sun_flare.is_empty() {
                let yr = yaw_deg.to_radians();
                let pr = pitch_deg.to_radians();
                let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                let cam_right = [yr.cos(), yr.sin(), 0.0];
                let cam_up = [
                    cam_right[1] * forward[2] - cam_right[2] * forward[1],
                    cam_right[2] * forward[0] - cam_right[0] * forward[2],
                    cam_right[0] * forward[1] - cam_right[1] * forward[0],
                ];
                let dot = self.sun_dir[0] * forward[0]
                    + self.sun_dir[1] * forward[1]
                    + self.sun_dir[2] * forward[2];
                if dot > 0.2 {
                    let sun_end = [
                        cam_pos[0] + self.sun_dir[0] * 2000.0,
                        cam_pos[1] + self.sun_dir[1] * 2000.0,
                        cam_pos[2] + self.sun_dir[2] * 2000.0,
                    ];
                    let visible = match self.collision.trace_world_brush_texture_info(
                        cam_pos,
                        sun_end,
                        [0.0; 3],
                        [0.0; 3],
                        self.first_node,
                        CONTENTS_SOLID_MASK,
                    ) {
                        Ok((tr, texinfo)) => {
                            tr.fraction >= 0.99
                                || texinfo
                                    .and_then(|ti| usize::try_from(ti).ok())
                                    .is_some_and(|ti| {
                                        self.sky_texture_infos.get(ti).copied().unwrap_or(false)
                                    })
                        }
                        Err(_) => true,
                    };
                    if visible {
                        let inv_dot = 1.0 / dot;
                        let sun_pt = [
                            cam_pos[0] + self.sun_dir[0] * inv_dot * 5.0,
                            cam_pos[1] + self.sun_dir[1] * inv_dot * 5.0,
                            cam_pos[2] + self.sun_dir[2] * inv_dot * 5.0,
                        ];
                        let center_pt = [
                            cam_pos[0] + forward[0] * 5.0,
                            cam_pos[1] + forward[1] * 5.0,
                            cam_pos[2] + forward[2] * 5.0,
                        ];
                        let axis = [
                            sun_pt[0] - center_pt[0],
                            sun_pt[1] - center_pt[1],
                            sun_pt[2] - center_pt[2],
                        ];
                        glDisable(GL_DEPTH_TEST);
                        glDepthMask(0);
                        glEnable(GL_BLEND);
                        glBlendFunc(GL_ONE, GL_ONE);
                        glEnable(GL_TEXTURE_2D);
                        for entry in &self.sun_flare {
                            let pos = [
                                center_pt[0] + axis[0] * entry.location,
                                center_pt[1] + axis[1] * entry.location,
                                center_pt[2] + axis[2] * entry.location,
                            ];
                            let half = entry.scale * 5.0;
                            let rx = [cam_right[0] * half, cam_right[1] * half, cam_right[2] * half];
                            let uy = [cam_up[0] * half, cam_up[1] * half, cam_up[2] * half];
                            glColor4f(entry.color[0], entry.color[1], entry.color[2], entry.color[3]);
                            glBindTexture(GL_TEXTURE_2D, entry.texture);
                            glBegin(GL_QUADS);
                            glTexCoord2f(0.0, 0.0);
                            glVertex3f(pos[0] - rx[0] - uy[0], pos[1] - rx[1] - uy[1], pos[2] - rx[2] - uy[2]);
                            glTexCoord2f(1.0, 0.0);
                            glVertex3f(pos[0] + rx[0] - uy[0], pos[1] + rx[1] - uy[1], pos[2] + rx[2] - uy[2]);
                            glTexCoord2f(1.0, 1.0);
                            glVertex3f(pos[0] + rx[0] + uy[0], pos[1] + rx[1] + uy[1], pos[2] + rx[2] + uy[2]);
                            glTexCoord2f(0.0, 1.0);
                            glVertex3f(pos[0] - rx[0] + uy[0], pos[1] - rx[1] + uy[1], pos[2] - rx[2] + uy[2]);
                            glEnd();
                        }
                        glDisable(GL_BLEND);
                        glDepthMask(1);
                        glEnable(GL_DEPTH_TEST);
                    }
                }
            }

            // Lamp-break flash: a brief corona matching the lamp's flare size/color that vanishes after a moment.
            {
                let mut flashes = self.break_flashes.borrow_mut();
                flashes.retain(|f| time_sec - f.start_time < BREAK_FLASH_SECONDS && time_sec >= f.start_time);
                if opts.coronas && !flashes.is_empty() {
                    glDisable(GL_DEPTH_TEST);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_2D);
                    for f in flashes.iter() {
                        let to_camera = std::array::from_fn::<_, 3, _>(|i| cam_pos[i] - f.center[i]);
                        let distance = to_camera.iter().map(|v| v * v).sum::<f32>().sqrt();
                        if distance <= 1.0 || !distance.is_finite() { continue; }
                        let half_size = if f.scale < 0.0 {
                            distance * (-f.scale) * 0.1
                        } else if f.scale > 0.0 {
                            f.scale
                        } else {
                            10.0
                        };
                        let center: [f32; 3] = std::array::from_fn(|i| f.center[i] + to_camera[i] / distance);
                        glBindTexture(GL_TEXTURE_2D, f.texture_id);
                        glColor4f(f.color[0].clamp(0.0, 1.0), f.color[1].clamp(0.0, 1.0), f.color[2].clamp(0.0, 1.0), 1.0);
                        glBegin(GL_QUADS);
                        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                            let x = (u * 2.0 - 1.0) * half_size;
                            let y = (v * 2.0 - 1.0) * half_size;
                            glTexCoord2f(u, v);
                            glVertex3f(center[0] + right[0] * x + up[0] * y,
                                center[1] + right[1] * x + up[1] * y,
                                center[2] + right[2] * x + up[2] * y);
                        }
                        glEnd();
                    }
                    glEnable(GL_DEPTH_TEST);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // Persistent spark & smoke client_effect ("SparkN01", "SmokeN01", "SmokeN11", etc.)
            if opts.particles {
                let mut sprays = self.particle_sprays.borrow_mut();
                sprays.retain(|s| !s.finished());
                if !sprays.is_empty() {
                    for spray in sprays.iter_mut() {
                        if !spray.enabled {
                            continue;
                        }
                        if spray.attached_lift.is_some() || spray.attached_rotator.is_some() {
                            let mut origin = spray.base_origin;
                            if let Some(lift) = spray.attached_lift.and_then(|i| self.lifts.get(i)) {
                                for k in 0..3 {
                                    origin[k] += lift.direction[k] * lift.offset;
                                }
                            }
                            if let Some(rot) = spray.attached_rotator.and_then(|i| self.rotators.get(i)) {
                                origin = rot.transform_point(origin, time_sec);
                            }
                            spray.emitter_origin = origin;
                        }
                        spray.step(flare_dt);
                    }
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    for spray in sprays.iter() {
                        if !spray.enabled || spray.particles.is_empty() { continue; }
                        glBlendFunc(spray.config.blend_src, spray.config.blend_dst);
                        if matches!(
                            spray.config.mode,
                            ParticleSprayMode::PolySegs
                                | ParticleSprayMode::Polygons
                                | ParticleSprayMode::Beam
                        ) {
                            if spray.texture_id != 0 {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, spray.texture_id);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                            }
                            glBegin(GL_QUADS);
                            for p in &spray.particles {
                                glColor4f(
                                    p.color[0].clamp(0.0, 1.0),
                                    p.color[1].clamp(0.0, 1.0),
                                    p.color[2].clamp(0.0, 1.0),
                                    p.color[3].clamp(0.0, 1.0),
                                );
                                let half_size = p.size * 0.5;
                                let curr = [
                                    spray.emitter_origin[0] + p.position[0],
                                    spray.emitter_origin[1] + p.position[1],
                                    spray.emitter_origin[2] + p.position[2],
                                ];
                                let prev = [
                                    spray.emitter_origin[0] + p.prev_position[0],
                                    spray.emitter_origin[1] + p.prev_position[1],
                                    spray.emitter_origin[2] + p.prev_position[2],
                                ];
                                let delta = [curr[0] - prev[0], curr[1] - prev[1], curr[2] - prev[2]];
                                let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                                let seg_step_len = spray.config.segm_offs * p.size;
                                let (mut seg_pos, step, num_segs) = if spray.config.mode != ParticleSprayMode::PolySegs
                                    && seg_step_len > 1e-4
                                    && dist > seg_step_len
                                {
                                    let ratio = dist / seg_step_len;
                                    let n = (ratio as usize).clamp(1, spray.config.segms_max.max(1));
                                    let inv = 1.0 / ratio;
                                    (prev, [delta[0] * inv, delta[1] * inv, delta[2] * inv], n)
                                } else {
                                    (curr, [0.0; 3], 1)
                                };
                                for _ in 0..num_segs {
                                    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                                        let x = (u * 2.0 - 1.0) * half_size;
                                        let y = (v * 2.0 - 1.0) * half_size;
                                        glTexCoord2f(u, v);
                                        glVertex3f(
                                            seg_pos[0] + right[0] * x + up[0] * y,
                                            seg_pos[1] + right[1] * x + up[1] * y,
                                            seg_pos[2] + right[2] * x + up[2] * y,
                                        );
                                    }
                                    seg_pos[0] += step[0];
                                    seg_pos[1] += step[1];
                                    seg_pos[2] += step[2];
                                }
                            }
                            glEnd();
                            continue;
                        }
                        glDisable(GL_TEXTURE_2D);
                        let is_lines = spray.config.mode == ParticleSprayMode::Lines;
                        if is_lines {
                            if spray.config.smooth { glEnable(GL_LINE_SMOOTH); }
                            glLineWidth(spray.config.size.max(1.0));
                            glBegin(GL_LINES);
                        } else {
                            if spray.config.smooth { glEnable(GL_POINT_SMOOTH); }
                            glPointSize(spray.config.size.max(1.0));
                            glBegin(GL_POINTS);
                        }
                        for p in &spray.particles {
                            if is_lines {
                                glColor4f(p.prev_color[0], p.prev_color[1], p.prev_color[2], p.prev_color[3]);
                                glVertex3f(
                                    spray.emitter_origin[0] + p.prev_position[0],
                                    spray.emitter_origin[1] + p.prev_position[1],
                                    spray.emitter_origin[2] + p.prev_position[2],
                                );
                            }
                            glColor4f(p.color[0], p.color[1], p.color[2], p.color[3]);
                            glVertex3f(
                                spray.emitter_origin[0] + p.position[0],
                                spray.emitter_origin[1] + p.position[1],
                                spray.emitter_origin[2] + p.position[2],
                            );
                        }
                        glEnd();
                        if is_lines {
                            glLineWidth(1.0);
                            if spray.config.smooth { glDisable(GL_LINE_SMOOTH); }
                        } else {
                            glPointSize(1.0);
                            if spray.config.smooth { glDisable(GL_POINT_SMOOTH); }
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // Breakable debris fragments (GrenadeDebris.smd, ClientSpawnType6ModelFragment 0x100176b0).
            {
                let mut frags = self.debris_fragments.borrow_mut();
                if !frags.is_empty() {
                    let step_dt = flare_dt.min(0.05);
                    let mut i = 0;
                    while i < frags.len() {
                        frags[i].ttl -= step_dt;
                        if frags[i].ttl <= 0.0 {
                            frags.swap_remove(i);
                            continue;
                        }
                        let vel_sq = frags[i].vel[0] * frags[i].vel[0]
                            + frags[i].vel[1] * frags[i].vel[1]
                            + frags[i].vel[2] * frags[i].vel[2];
                        if vel_sq > 0.0 {
                            frags[i].vel[2] -= 800.0 * step_dt;
                            for axis in 0..3 {
                                let mut next = frags[i].pos;
                                next[axis] += frags[i].vel[axis] * step_dt;
                                if !self.point_solid(frags[i].pos) && self.point_solid(next) {
                                    let was_falling = axis == 2 && frags[i].vel[2] < 0.0;
                                    if frags[i].kind == DebrisKind::Cartridge && !frags[i].bounced_once {
                                        frags[i].bounced_once = true;
                                        self.pending_brass_sounds.borrow_mut().push(frags[i].pos);
                                    }
                                    let bounce = if frags[i].kind == DebrisKind::Cartridge { 0.45 } else { 0.3 };
                                    frags[i].vel[0] *= bounce;
                                    frags[i].vel[1] *= bounce;
                                    frags[i].vel[2] *= bounce;
                                    frags[i].vel[axis] = -frags[i].vel[axis];
                                    if was_falling && frags[i].vel[2] < 40.0 {
                                        frags[i].vel = [0.0; 3];
                                        frags[i].avel = [0.0; 3];
                                        break;
                                    }
                                } else {
                                    frags[i].pos[axis] = next[axis];
                                }
                            }
                            for axis in 0..3 {
                                frags[i].angles[axis] += frags[i].avel[axis] * step_dt;
                            }
                            let emit_cartridge = opts.smoke_trails && opts.brass_trail && frags[i].kind == DebrisKind::Cartridge && frags[i].vel != [0.0; 3];
                            let emit_debris = opts.smoke_trails && frags[i].kind == DebrisKind::Debris && frags[i].vel != [0.0; 3];
                            if emit_cartridge || emit_debris {
                                frags[i].trail_accum += step_dt;
                                if frags[i].trail_accum >= 0.06 {
                                    frags[i].trail_accum -= 0.06;
                                    let mut seed = self.break_seed.get();
                                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                    self.break_seed.set(seed);
                                    let angle_deg = (((seed >> 16) & 0x7fff) as f32 / 32767.0 - 0.5) * 720.0;
                                    let (radius, life) = if emit_cartridge { (5.0, 0.5) } else { (30.0, 0.4) };
                                    self.smoke_puffs.borrow_mut().push(SmokeTrailPuff {
                                        pos: frags[i].pos,
                                        radius,
                                        angle_rad: angle_deg.to_radians(),
                                        start_time: time_sec,
                                        end_time: time_sec + life,
                                        alpha: 0.4,
                                        is_bubble: false,
                                    });
                                }
                            }
                        }
                        i += 1;
                    }
                    for f in frags.iter() {
                        let frag_model = match f.kind {
                            DebrisKind::Debris => self.debris_model.as_ref(),
                            DebrisKind::Cartridge => self.cartridge_model.as_ref(),
                            DebrisKind::Gib(idx) => self.gib_models.get(idx),
                        };
                        if let Some(model) = frag_model {
                            let (amb, dir_col, _) = self.sample_light_grid_and_dlights_scaled(f.pos, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                            let shade = [
                                (amb[0] + dir_col[0] * 0.5).clamp(0.15, 1.0),
                                (amb[1] + dir_col[1] * 0.5).clamp(0.15, 1.0),
                                (amb[2] + dir_col[2] * 0.5).clamp(0.15, 1.0),
                            ];
                            if model.texture_id != 0 {
                                glEnable(GL_TEXTURE_2D);
                                glBindTexture(GL_TEXTURE_2D, model.texture_id);
                                glColor4f(shade[0], shade[1], shade[2], 1.0);
                            } else {
                                glDisable(GL_TEXTURE_2D);
                                glColor4f(shade[0], shade[1], shade[2], 1.0);
                            }
                            glPushMatrix();
                            glTranslatef(f.pos[0], f.pos[1], f.pos[2]);
                            glRotatef(f.angles[0], 1.0, 0.0, 0.0);
                            glRotatef(f.angles[1], 0.0, 1.0, 0.0);
                            glRotatef(f.angles[2], 0.0, 0.0, 1.0);
                            glBegin(GL_TRIANGLES);
                            for (verts, uvs) in &model.mesh.faces {
                                for k in 0..3 {
                                    let v = model.mesh.vertices[verts[k] as usize];
                                    let uv = model.mesh.texcoords[uvs[k] as usize];
                                    glTexCoord2f(uv[0], uv[1]);
                                    glVertex3f(v[0], v[1], v[2]);
                                }
                            }
                            glEnd();
                            glPopMatrix();
                        }
                    }
                }
            }

            // Debris smoke trail puffs (smtrail1_sp) + underwater bubbles (waterBubble0.ses 0x27)
            if opts.particles {
                let mut puffs = self.smoke_puffs.borrow_mut();
                puffs.retain(|p| time_sec >= p.start_time && time_sec < p.end_time);
                if !puffs.is_empty() {
                    let step_dt = flare_dt.min(0.05);
                    let expand = 4.0 * (step_dt * 60.0);
                    for p in puffs.iter_mut() {
                        if p.is_bubble {
                            p.pos[2] += 12.0 * step_dt;
                        } else {
                            p.radius += expand;
                        }
                    }
                    let bubble_tex = self.impact_anims.water_bubble.as_ref().and_then(|(_, f)| f.first().copied()).unwrap_or(0);
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    for draw_bubbles in [false, true] {
                        let tex = if draw_bubbles { bubble_tex } else { self.smoke_trail_texture };
                        if tex != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, tex);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                        }
                        glBegin(GL_QUADS);
                        for p in puffs.iter().filter(|p| p.is_bubble == draw_bubbles) {
                            let t = ((time_sec - p.start_time) / (p.end_time - p.start_time)).clamp(0.0, 1.0);
                            let a = p.alpha * (1.0 - t);
                            if a <= 0.001 { continue; }
                            glColor4f(1.0, 1.0, 1.0, a);
                            let (s, c) = p.angle_rad.sin_cos();
                            let half = p.radius * 0.5;
                            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                                let lx = (u * 2.0 - 1.0) * half;
                                let ly = (v * 2.0 - 1.0) * half;
                                let rx = lx * c - ly * s;
                                let ry = lx * s + ly * c;
                                glTexCoord2f(u, v);
                                glVertex3f(
                                    p.pos[0] + right[0] * rx + up[0] * ry,
                                    p.pos[1] + right[1] * rx + up[1] * ry,
                                    p.pos[2] + right[2] * rx + up[2] * ry,
                                );
                            }
                        }
                        glEnd();
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // Projected surface marks (ClientRenderAndExpireMarks 0x1000b200) +
            // ShadowMark (0x40, ClientProjectObjectShadowMark 0x1000f5d0) +
            // WakeMark (0x3f, ClientEmitPlayerMuzzleOrWaterEffect 0x1000f840)
            {
                let mut marks = self.surface_marks.borrow_mut();
                marks.retain(|m| time_sec <= m.spawn_time + m.lifetime);
                let has_shadow = self.impact_anims.mark_shadow != 0;
                let has_wake = self.impact_anims.mark_wake != 0;
                if (opts.bullet_marks && !marks.is_empty()) || has_shadow || has_wake {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    glDepthMask(0);
                    glEnable(GL_TEXTURE_2D);
                    if opts.bullet_marks {
                        for mark in marks.iter() {
                        if mark.tex_id == 0 || (!opts.no_vis && !self.clusters_visible_with_portals(pvs_cam_pos, mark.origin, opts.portals)) {
                            continue;
                        }
                        let remaining = (mark.spawn_time + mark.lifetime) - time_sec;
                        let fade = if remaining < 4.0 { (remaining / 4.0).clamp(0.0, 1.0) } else { 1.0 };
                        let mut c = mark.color;
                        if mark.fade_alpha_only {
                            c[3] *= fade;
                        } else {
                            c[0] *= fade;
                            c[1] *= fade;
                            c[2] *= fade;
                        }
                        glBindTexture(GL_TEXTURE_2D, mark.tex_id);
                        glColor4f(c[0], c[1], c[2], c[3]);
                        for poly in &mark.polygons {
                            if poly.verts.len() < 3 { continue; }
                            let has_xform = poly.mover.is_some() || poly.rotator.is_some();
                            if has_xform {
                                glPushMatrix();
                                if let Some(lift) = poly.mover.and_then(|i| self.lifts.get(i)) {
                                    let t = lift.translation();
                                    glTranslatef(t[0], t[1], t[2]);
                                }
                                if let Some(rot) = poly.rotator.and_then(|i| self.rotators.get(i)) {
                                    glTranslatef(rot.origin[0], rot.origin[1], rot.origin[2]);
                                    glRotatef(rot.angle(time_sec), rot.axis[0], rot.axis[1], rot.axis[2]);
                                    glTranslatef(-rot.origin[0], -rot.origin[1], -rot.origin[2]);
                                }
                            }
                            glBegin(GL_TRIANGLES);
                            let (p0, uv0) = poly.verts[0];
                            for tri in poly.verts[1..].windows(2) {
                                glTexCoord2f(uv0[0], uv0[1]);
                                glVertex3f(p0[0], p0[1], p0[2]);
                                glTexCoord2f(tri[0].1[0], tri[0].1[1]);
                                glVertex3f(tri[0].0[0], tri[0].0[1], tri[0].0[2]);
                                glTexCoord2f(tri[1].1[0], tri[1].1[1]);
                                glVertex3f(tri[1].0[0], tri[1].0[1], tri[1].0[2]);
                            }
                            glEnd();
                            if has_xform {
                                glPopMatrix();
                            }
                        }
                        }
                    }
                    if has_shadow && opts.show_shadows {
                        glBindTexture(GL_TEXTURE_2D, self.impact_anims.mark_shadow);
                        let draw_shadow = |x: f32, y: f32, z: f32, f: f32, yaw_deg: f32| {
                            let (sy, cy) = yaw_deg.to_radians().sin_cos();
                            let r = 34.0f32;
                            let rx = cy * r;
                            let ry = sy * r;
                            let ux = -sy * r;
                            let uy = cy * r;
                            glColor4f(f, f, f, 1.0);
                            glBegin(GL_QUADS);
                            glTexCoord2f(0.0, 0.0);
                            glVertex3f(x - rx - ux, y - ry - uy, z);
                            glTexCoord2f(1.0, 0.0);
                            glVertex3f(x + rx - ux, y + ry - uy, z);
                            glTexCoord2f(1.0, 1.0);
                            glVertex3f(x + rx + ux, y + ry + uy, z);
                            glTexCoord2f(0.0, 1.0);
                            glVertex3f(x - rx + ux, y - ry + uy, z);
                            glEnd();
                        };
                        if opts.third_person_player_death.is_none() {
                            let start = [cam_pos[0], cam_pos[1], cam_pos[2]];
                            let end = [cam_pos[0], cam_pos[1], cam_pos[2] - 183.0];
                            if let Ok(hit) = self.trace_world_box(start, end, [-15.0, -15.0, 0.0], [15.0, 15.0, 2.0])
                                && hit.fraction < 1.0
                            {
                                let z = start[2] + (end[2] - start[2]) * hit.fraction + 1.0;
                                let f = (1.0 - hit.fraction).clamp(0.0, 1.0);
                                let yaw = opts.third_person_player.map_or(0.0, |(_, y, _, _)| y);
                                draw_shadow(cam_pos[0], cam_pos[1], z, f, yaw);
                            }
                        }
                        for bot in &self.bots {
                            if bot.health <= 0 { continue; }
                            let start = [bot.feet[0], bot.feet[1], bot.feet[2] + 2.0];
                            let end = [bot.feet[0], bot.feet[1], bot.feet[2] - 128.0];
                            if let Ok(hit) = self.trace_world_box(start, end, [-15.0, -15.0, 0.0], [15.0, 15.0, 2.0])
                                && hit.fraction < 1.0
                            {
                                let z = start[2] + (end[2] - start[2]) * hit.fraction + 1.0;
                                let f = (1.0 - hit.fraction).clamp(0.0, 1.0);
                                draw_shadow(bot.feet[0], bot.feet[1], z, f, bot.yaw);
                            }
                        }
                    }
                    if has_wake && opts.water_splashes {
                        glBindTexture(GL_TEXTURE_2D, self.impact_anims.mark_wake);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                        let player_feet = [cam_pos[0], cam_pos[1], cam_pos[2] - 50.0];
                        let actor_positions = std::iter::once(player_feet)
                            .chain(self.bots.iter().filter(|b| b.health > 0).map(|b| b.feet));
                        for feet in actor_positions {
                            if (self.point_contents([feet[0], feet[1], feet[2] + 4.0]) & 0x38) != 0
                                && (self.point_contents([feet[0], feet[1], feet[2] + 55.0]) & 0x38) == 0
                                && let Ok(hit) = self.collision.trace_world_brushes(
                                    [feet[0], feet[1], feet[2] + 55.0],
                                    [feet[0], feet[1], feet[2] + 4.0],
                                    [0.0; 3],
                                    [0.0; 3],
                                    self.first_node,
                                    0x38,
                                )
                                && hit.fraction < 1.0
                            {
                                let z = (feet[2] + 55.0) - 51.0 * hit.fraction + 0.5;
                                glBegin(GL_QUADS);
                                glTexCoord2f(0.0, 0.0);
                                glVertex3f(feet[0] - 32.0, feet[1] - 32.0, z);
                                glTexCoord2f(0.0, 1.0);
                                glVertex3f(feet[0] - 32.0, feet[1] + 32.0, z);
                                glTexCoord2f(1.0, 1.0);
                                glVertex3f(feet[0] + 32.0, feet[1] + 32.0, z);
                                glTexCoord2f(1.0, 0.0);
                                glVertex3f(feet[0] + 32.0, feet[1] - 32.0, z);
                                glEnd();
                            }
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }

            // Pass 5: Projectiles and impact sparks
            let cam_right = [view[0], view[4], view[8]];
            let cam_up = [view[1], view[5], view[9]];
            for proj in projectiles {
                let model_opt = match proj.weapon_idx {
                    3 => self.grenade_model.as_ref(),
                    5 => self.rocket_model.as_ref(),
                    _ => None,
                };
                if let Some(model) = model_opt {
                    if model.texture_id != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, model.texture_id);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                    }
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                    let yaw_deg = proj.vel[1].atan2(proj.vel[0]).to_degrees();
                    let horiz = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1]).sqrt();
                    let pitch_deg = (-proj.vel[2]).atan2(horiz.max(1e-4)).to_degrees();
                    glPushMatrix();
                    glTranslatef(proj.pos[0], proj.pos[1], proj.pos[2]);
                    glRotatef(yaw_deg, 0.0, 0.0, 1.0);
                    glRotatef(pitch_deg, 0.0, 1.0, 0.0);
                    glRotatef(time_sec * 250.0, 1.0, 0.0, 0.0);
                    glBegin(GL_TRIANGLES);
                    for (verts, uvs) in &model.mesh.faces {
                        for k in 0..3 {
                            let v = model.mesh.vertices[verts[k] as usize];
                            let uv = model.mesh.texcoords[uvs[k] as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(v[0], v[1], v[2]);
                        }
                    }
                    glEnd();
                    glPopMatrix();
                } else if let Some((spec, frames)) = match proj.weapon_idx {
                    6 => self.impact_anims.proj_blaster.as_ref(),
                    8 => self.impact_anims.proj_sonic.as_ref(),
                    _ => None,
                } {
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    if proj.weapon_idx == 6
                        && let Some((_, trail_frames)) = &self.impact_anims.hb_fly_trail
                        && let Some(&trail_tex) = trail_frames.first()
                        && trail_tex != 0
                    {
                        // ClientDrawProjectileRadialEffect (0x10018940): 16-vertex triangle fan cone
                        const RING: [[f32; 2]; 14] = [
                            [0.0, 1.0],
                            [0.4338837, 0.9009689],
                            [0.7818315, 0.6234898],
                            [0.9749279, 0.2225209],
                            [0.9749279, -0.2225209],
                            [0.7818315, -0.6234898],
                            [0.4338837, -0.9009689],
                            [0.0, -1.0],
                            [-0.4338837, -0.9009689],
                            [-0.7818315, -0.6234898],
                            [-0.9749279, -0.2225209],
                            [-0.9749279, 0.2225209],
                            [-0.7818315, 0.6234898],
                            [-0.4338837, 0.9009689],
                        ];
                        let vlen = (proj.vel[0] * proj.vel[0] + proj.vel[1] * proj.vel[1] + proj.vel[2] * proj.vel[2]).sqrt();
                        let fwd = if vlen > 1e-4 {
                            [proj.vel[0] / vlen, proj.vel[1] / vlen, proj.vel[2] / vlen]
                        } else {
                            [1.0, 0.0, 0.0]
                        };
                        let ref_up = if fwd[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
                        let rx = fwd[1] * ref_up[2] - fwd[2] * ref_up[1];
                        let ry = fwd[2] * ref_up[0] - fwd[0] * ref_up[2];
                        let rz = fwd[0] * ref_up[1] - fwd[1] * ref_up[0];
                        let rlen = (rx * rx + ry * ry + rz * rz).sqrt().max(1e-4);
                        let p_right = [rx / rlen, ry / rlen, rz / rlen];
                        let p_up = [
                            p_right[1] * fwd[2] - p_right[2] * fwd[1],
                            p_right[2] * fwd[0] - p_right[0] * fwd[2],
                            p_right[0] * fwd[1] - p_right[1] * fwd[0],
                        ];
                        let scale = ((time_sec - proj.spawn_time) * 40.0 - 2.0).clamp(0.1, 15.0);
                        glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, trail_tex);
                        glBegin(GL_TRIANGLES);
                        for i in 0..14 {
                            let [cx0, cy0] = RING[i];
                            let [cx1, cy1] = RING[(i + 1) % 14];
                            glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 1.0);
                            glTexCoord2f(0.5, 0.5);
                            glVertex3f(proj.pos[0], proj.pos[1], proj.pos[2]);
                            glColor4f(128.0 / 255.0, 1.0, 200.0 / 255.0, 0.0);
                            for [cx, cy] in [[cx0, cy0], [cx1, cy1]] {
                                let vx = (p_right[0] * cx + p_up[0] * cy - fwd[0] * 15.0) * scale + proj.pos[0];
                                let vy = (p_right[1] * cx + p_up[1] * cy - fwd[1] * 15.0) * scale + proj.pos[1];
                                let vz = (p_right[2] * cx + p_up[2] * cy - fwd[2] * 15.0) * scale + proj.pos[2];
                                glTexCoord2f(cx, cy);
                                glVertex3f(vx, vy, vz);
                            }
                        }
                        glEnd();
                    }
                    let inst = PolyBlendInstance {
                        origin: proj.pos,
                        end_origin: None,
                        spec: spec.clone(),
                        frames: frames.clone(),
                        start_time: 0.0,
                        is_sky: false,
                        sky_sun_dir: false,
                        attached_lift: None,
                        attached_rotator: None,
                        targetname: None,
                        enabled: true,
                    };
                    draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                } else {
                    glDisable(GL_TEXTURE_2D);
                    draw_glow_box(proj.pos, 3.0, proj.color[0], proj.color[1], proj.color[2], 1.0);
                }
            }
            glDisable(GL_TEXTURE_2D);
            glEnable(GL_BLEND);
            if opts.particles {
                glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                glDepthMask(0);
                for imp in impacts {
                    if imp.blood { continue; }
                    let alpha = (imp.ttl * 3.0).clamp(0.0, 1.0);
                    draw_glow_box(imp.pos, imp.size, imp.color[0], imp.color[1], imp.color[2], alpha);
                }
                for imp in impacts {
                    let seed = (imp.pos[0].to_bits() ^ imp.pos[1].to_bits()) as usize;
                    if let Some(start) = imp.beam_start {
                        let beam_anim = if imp.color[0] > 0.8 && imp.color[2] > 0.8 {
                            &self.impact_anims.beam_sonic
                        } else if imp.color[2] > imp.color[0] {
                            &self.impact_anims.beam_blaster
                        } else {
                            &self.impact_anims.beam_mgun
                        };
                        if let Some((spec, frames)) = beam_anim {
                            let inst = PolyBlendInstance {
                                origin: start,
                                end_origin: Some(imp.pos),
                                spec: spec.clone(),
                                frames: frames.clone(),
                                start_time: time_sec,
                                is_sky: false,
                                sky_sun_dir: false,
                                attached_lift: None,
                                attached_rotator: None,
                                targetname: None,
                                enabled: true,
                            };
                            draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                        }
                    }
                    if imp.oil {
                        if !self.impact_anims.oil.is_empty() {
                            let (spec, frames) = &self.impact_anims.oil[seed % self.impact_anims.oil.len()];
                            let age = (0.5 - imp.ttl).max(0.0);
                            let inst = PolyBlendInstance {
                                origin: imp.pos,
                                end_origin: None,
                                spec: spec.clone(),
                                frames: frames.clone(),
                                start_time: time_sec - age,
                                is_sky: false,
                                sky_sun_dir: false,
                                attached_lift: None,
                                attached_rotator: None,
                                targetname: None,
                                enabled: true,
                            };
                            draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                        }
                        continue;
                    }
                    if imp.blood {
                        if !self.impact_anims.blood.is_empty() {
                            let (spec, frames) = &self.impact_anims.blood[seed % self.impact_anims.blood.len()];
                            let age = (0.5 - imp.ttl).max(0.0);
                            let inst = PolyBlendInstance {
                                origin: imp.pos,
                                end_origin: None,
                                spec: spec.clone(),
                                frames: frames.clone(),
                                start_time: time_sec - age,
                                is_sky: false,
                                sky_sun_dir: false,
                                attached_lift: None,
                                attached_rotator: None,
                                targetname: None,
                                enabled: true,
                            };
                            draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                        }
                        continue;
                    }
                    if imp.weapon_idx == Some(8)
                        && let Some((spec, frames)) = &self.impact_anims.sonic_cloud
                    {
                        let age = (0.35 - imp.ttl).max(0.0);
                        let inst = PolyBlendInstance {
                            origin: imp.pos,
                            end_origin: None,
                            spec: spec.clone(),
                            frames: frames.clone(),
                            start_time: time_sec - age,
                            is_sky: false,
                            sky_sun_dir: false,
                            attached_lift: None,
                            attached_rotator: None,
                            targetname: None,
                            enabled: true,
                        };
                        draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                    let (variants, max_ttl) = match imp.weapon_idx {
                        Some(6) if !self.impact_anims.hb_exp.is_empty() => (&self.impact_anims.hb_exp, 0.45f32),
                        Some(5) if !self.impact_anims.rocket_exp.is_empty() => (&self.impact_anims.rocket_exp, 0.45f32),
                        Some(3) if !self.impact_anims.grenade_exp.is_empty() => (&self.impact_anims.grenade_exp, 0.45f32),
                        _ if imp.size >= 8.0 => (&self.impact_anims.explode, 0.45f32),
                        _ if imp.color[2] > imp.color[0] => (&self.impact_anims.plasma, 0.45f32),
                        _ => (&self.impact_anims.smoke, 0.35f32),
                    };
                    if !variants.is_empty() {
                        let (spec, frames) = &variants[seed % variants.len()];
                        let age = (max_ttl - imp.ttl).max(0.0);
                        let inst = PolyBlendInstance {
                            origin: imp.pos,
                            end_origin: None,
                            spec: spec.clone(),
                            frames: frames.clone(),
                            start_time: time_sec - age,
                            is_sky: false,
                            sky_sun_dir: false,
                            attached_lift: None,
                            attached_rotator: None,
                            targetname: None,
                            enabled: true,
                        };
                        draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    }
                }
                glDisable(GL_TEXTURE_2D);
            }
            if opts.particles && opts.show_blood {
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                for imp in impacts.iter().filter(|imp| imp.blood || imp.oil) {
                    let (r, g, b) = if imp.oil { (0.08, 0.07, 0.05) } else { (0.55, 0.015, 0.01) };
                    for pos in blood_preview_particles(imp.pos, imp.ttl) {
                        draw_glow_box(pos, imp.size, r, g, b, (imp.ttl * 3.0).clamp(0.0, 1.0));
                    }
                }
            }
            glDepthMask(1);
            glDisable(GL_BLEND);

            if opts.particles {
                let mut effects = self.world_effects.borrow_mut();
                effects.retain(|e| {
                    let life = if e.vel.is_some() {
                        1.0
                    } else {
                        (e.inst.spec.frame_seconds * e.inst.frames.len().max(1) as f32).max(0.45)
                    };
                    time_sec >= e.inst.start_time && time_sec < e.inst.start_time + life
                });
                if !effects.is_empty() {
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    for e in effects.iter() {
                        if let Some(vel) = e.vel {
                            let age = (time_sec - e.inst.start_time).max(0.0);
                            let mut moved = e.inst.clone();
                            moved.origin = [
                                e.inst.origin[0] + vel[0] * age,
                                e.inst.origin[1] + vel[1] * age,
                                e.inst.origin[2] + vel[2] * age,
                            ];
                            draw_poly_blend_instance(&moved, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                        } else {
                            draw_poly_blend_instance(&e.inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                        }
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
                if let Some(start_t) = self.sonic_preshot_start.get() {
                    if time_sec >= start_t && time_sec < start_t + 1.5
                        && let Some((spec, frames)) = &self.impact_anims.sonic_preshot
                    {
                        let yr = yaw_deg.to_radians();
                        let pr = pitch_deg.to_radians();
                        let cam_forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
                        let barrel = self.view_weapon_barrel_world_pos(
                            8,
                            cam_pos,
                            cam_forward,
                            cam_right,
                            cam_up,
                            fov,
                            aspect as f32,
                            weapon_fire_elapsed,
                            weapon_release_elapsed,
                            shotgun_reload,
                        );
                        let inst = PolyBlendInstance {
                            origin: barrel,
                            end_origin: None,
                            spec: spec.clone(),
                            frames: frames.clone(),
                            start_time: start_t,
                            is_sky: false,
                            sky_sun_dir: false,
                            attached_lift: None,
                            attached_rotator: None,
                            targetname: None,
                            enabled: true,
                        };
                        draw_poly_blend_instance(&inst, cam_pos, cam_right, cam_up, self.sun_dir, time_sec);
                    } else if time_sec >= start_t + 1.5 {
                        self.sonic_preshot_start.set(None);
                    }
                }
                let mut curved = self.curved_effects.borrow_mut();
                for c in curved.iter_mut() {
                    if (c.flags & 0x10) != 0 && (time_sec - c.start_time) / c.duration.max(1e-4) > 0.75 {
                        c.flags ^= 0x10;
                        c.start_time = time_sec;
                    }
                }
                curved.retain(|c| time_sec >= c.start_time && time_sec < c.start_time + c.duration);
                if !curved.is_empty() {
                    glEnable(GL_BLEND);
                    glDepthMask(0);
                    for (c_idx, c) in curved.iter().enumerate() {
                        let age = (time_sec - c.start_time).clamp(0.0, c.duration);
                        let frac = (age / c.duration).clamp(0.0, 1.0);
                        let disp = age + 0.5 * age * age;
                        let c1 = [c.p1[0] + c.v1[0] * disp, c.p1[1] + c.v1[1] * disp, c.p1[2] + c.v1[2] * disp];
                        let c2 = [c.p2[0] + c.v2[0] * disp, c.p2[1] + c.v2[1] * disp, c.p2[2] + c.v2[2] * disp];
                        let half_w = (c.radius + c.radius_rate * age) * 0.5;
                        let mut fade_mix = 1.0 - frac;
                        if (c.flags & 0x2) != 0 {
                            fade_mix = (fade_mix + fade_mix * 0.5 * (age * std::f32::consts::TAU).sin()).clamp(0.0, 1.0);
                        }
                        if (c.flags & 0x4) != 0 {
                            let h = time_sec.to_bits().wrapping_mul(1_664_525).wrapping_add((c_idx as u32).wrapping_mul(1_013_904_223));
                            let r = ((h >> 16) & 0x7fff) as f32 / 32767.0;
                            fade_mix *= r;
                        }
                        let (rgb_scale, alpha) = if (c.flags & 0x8) != 0 {
                            (1.0 - frac, c.color[3] * (1.0 - frac))
                        } else {
                            (fade_mix, c.color[3] * fade_mix)
                        };
                        if alpha <= 0.001 || half_w <= 0.001 {
                            continue;
                        }
                        if let Some(&tex) = c.frames.first()
                            && tex != 0
                        {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, tex);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                        }
                        glBlendFunc(c.blend_src, c.blend_dst);
                        glColor4f(c.color[0] * rgb_scale, c.color[1] * rgb_scale, c.color[2] * rgb_scale, alpha);
                        let eval = |t: f32| -> [f32; 3] {
                            let u = 1.0 - t;
                            let w0 = u * u * u;
                            let w1 = 3.0 * u * u * t;
                            let w2 = 3.0 * u * t * t;
                            let w3 = t * t * t;
                            [
                                w0 * c.p0[0] + w1 * c1[0] + w2 * c2[0] + w3 * c.p3[0],
                                w0 * c.p0[1] + w1 * c1[1] + w2 * c2[1] + w3 * c.p3[1],
                                w0 * c.p0[2] + w1 * c1[2] + w2 * c2[2] + w3 * c.p3[2],
                            ]
                        };
                        let mut prev = c.p0;
                        let mut prev_top = prev;
                        let mut prev_bot = prev;
                        let mut has_prev = false;
                        glBegin(GL_TRIANGLES);
                        for step in 1..=16 {
                            let t = step as f32 * 0.0625;
                            let curr = eval(t);
                            let view_to_b = [curr[0] - cam_pos[0], curr[1] - cam_pos[1], curr[2] - cam_pos[2]];
                            let seg = [curr[0] - prev[0], curr[1] - prev[1], curr[2] - prev[2]];
                            let sx = view_to_b[2] * seg[1] - view_to_b[1] * seg[2];
                            let sy = view_to_b[0] * seg[2] - view_to_b[2] * seg[0];
                            let sz = view_to_b[1] * seg[0] - view_to_b[0] * seg[1];
                            let slen = (sx * sx + sy * sy + sz * sz).sqrt();
                            let side = if slen > 1e-4 {
                                [sx / slen * half_w, sy / slen * half_w, sz / slen * half_w]
                            } else {
                                [cam_right[0] * half_w, cam_right[1] * half_w, cam_right[2] * half_w]
                            };
                            if !has_prev {
                                prev_bot = [prev[0] - side[0], prev[1] - side[1], prev[2] - side[2]];
                                prev_top = [prev[0] + side[0], prev[1] + side[1], prev[2] + side[2]];
                                has_prev = true;
                            }
                            let curr_top = [curr[0] + side[0], curr[1] + side[1], curr[2] + side[2]];
                            let curr_bot = [curr[0] - side[0], curr[1] - side[1], curr[2] - side[2]];
                            let (u0, u1) = if (c.flags & 0x1000) != 0 {
                                ((step - 1) as f32 * 0.0625 * c.u_scale, t * c.u_scale)
                            } else {
                                (0.0, 1.0)
                            };
                            glTexCoord2f(u0, 0.0); glVertex3f(prev_bot[0], prev_bot[1], prev_bot[2]);
                            glTexCoord2f(u0, 1.0); glVertex3f(prev_top[0], prev_top[1], prev_top[2]);
                            glTexCoord2f(u1, 1.0); glVertex3f(curr_top[0], curr_top[1], curr_top[2]);
                            glTexCoord2f(u0, 0.0); glVertex3f(prev_bot[0], prev_bot[1], prev_bot[2]);
                            glTexCoord2f(u1, 1.0); glVertex3f(curr_top[0], curr_top[1], curr_top[2]);
                            glTexCoord2f(u1, 0.0); glVertex3f(curr_bot[0], curr_bot[1], curr_bot[2]);
                            prev = curr;
                            prev_top = curr_top;
                            prev_bot = curr_bot;
                        }
                        glEnd();
                    }
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
            }
            let sb_until = self.screen_blood_until.get();
            if sb_until > time_sec
                && let Some((_, sb_frames)) = &self.impact_anims.screen_blood
                && let Some(&tex_id) = sb_frames.first()
                && tex_id != 0
            {
                let alpha = ((sb_until - time_sec) / 0.45).clamp(0.0, 1.0) * 0.55;
                glMatrixMode(GL_PROJECTION);
                glPushMatrix();
                glLoadIdentity();
                glOrtho(0.0, 1.0, 1.0, 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glPushMatrix();
                glLoadIdentity();
                glDisable(GL_DEPTH_TEST);
                glEnable(GL_BLEND);
                glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, tex_id);
                glColor4f(0.85, 0.05, 0.05, alpha);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 0.0);
                glVertex3f(0.0, 0.0, 0.0);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(1.0, 0.0, 0.0);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(1.0, 1.0, 0.0);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(0.0, 1.0, 0.0);
                glEnd();
                glDisable(GL_BLEND);
                glEnable(GL_DEPTH_TEST);
                glPopMatrix();
                glMatrixMode(GL_PROJECTION);
                glPopMatrix();
                glMatrixMode(GL_MODELVIEW);
            }

            // Stencil shadow volumes + fullscreen darkening overlay
            // (BuildAndRenderStencilShadowVolume 0x200762a0 + DrawStencilShadowFullscreenOverlay 0x20076670)
            if opts.enhanced_shadows && !stencil_shadow_volumes.is_empty() {
                glColorMask(0, 0, 0, 0);
                glDepthMask(0);
                glDisable(GL_TEXTURE_2D);
                glEnable(GL_STENCIL_TEST);
                glStencilMask(0xff);
                glStencilFunc(GL_ALWAYS, 1, 0xff);
                glEnable(GL_CULL_FACE);

                for pass in 0..2 {
                    if pass == 0 {
                        glCullFace(GL_BACK);
                        glStencilOp(GL_KEEP, GL_KEEP, GL_INCR);
                    } else {
                        glCullFace(GL_FRONT);
                        glStencilOp(GL_KEEP, GL_KEEP, GL_DECR);
                    }
                    for (feet, yaw, ldir, edges) in &stencil_shadow_volumes {
                        let ex = -ldir[0] * 512.0;
                        let ey = -ldir[1] * 512.0;
                        let ez = -ldir[2] * 512.0;
                        glPushMatrix();
                        glTranslatef(feet[0], feet[1], feet[2]);
                        glRotatef(*yaw, 0.0, 0.0, 1.0);
                        glBegin(GL_QUADS);
                        for (a, b) in edges {
                            glVertex3f(a[0], a[1], a[2]);
                            glVertex3f(b[0], b[1], b[2]);
                            glVertex3f(b[0] + ex, b[1] + ey, b[2] + ez);
                            glVertex3f(a[0] + ex, a[1] + ey, a[2] + ez);
                        }
                        glEnd();
                        glPopMatrix();
                    }
                }

                glDisable(GL_CULL_FACE);
                glColorMask(1, 1, 1, 1);
                glStencilFunc(GL_NOTEQUAL, 0, 0xff);
                glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
                glDisable(GL_DEPTH_TEST);
                glEnable(GL_BLEND);
                glBlendFunc(GL_DST_COLOR, GL_ZERO);
                glMatrixMode(GL_PROJECTION);
                glPushMatrix();
                glLoadIdentity();
                glOrtho(0.0, 1.0, 1.0, 0.0, -1.0, 1.0);
                glMatrixMode(GL_MODELVIEW);
                glPushMatrix();
                glLoadIdentity();
                glColor4f(0.6, 0.6, 0.6, 1.0);
                glBegin(GL_QUADS);
                glVertex3f(0.0, 0.0, 0.0);
                glVertex3f(1.0, 0.0, 0.0);
                glVertex3f(1.0, 1.0, 0.0);
                glVertex3f(0.0, 1.0, 0.0);
                glEnd();
                glPopMatrix();
                glMatrixMode(GL_PROJECTION);
                glPopMatrix();
                glMatrixMode(GL_MODELVIEW);
                glDisable(GL_BLEND);
                glDisable(GL_STENCIL_TEST);
                glEnable(GL_DEPTH_TEST);
                glDepthMask(1);
                glColor4f(1.0, 1.0, 1.0, 1.0);
            }

            // Pass 6: First-person weapon viewmodel
            if !opts.no_mesh_model && opts.show_weapon && let Some(Some(hand)) = self.hand_models.get(active_weapon) {
                glClear(GL_DEPTH_BUFFER_BIT);
                glMatrixMode(GL_MODELVIEW);
                glLoadIdentity();
                glRotatef(-90.0, 1.0, 0.0, 0.0);
                let (bob_x, bob_z) = viewmodel_bob(time_sec, horizontal_speed, on_ground);
                let bob_ang = viewmodel_bob_angles(time_sec, horizontal_speed, on_ground, active_weapon);
                let dedicated_view = hand.view.is_some();
                if dedicated_view {
                    glTranslatef(
                        bob_x + v_gun_offset[1],
                        v_gun_offset[0] - recoil_kick * 2.0,
                        bob_z + view_weapon_fov_drop(fov, aspect as f32) + v_gun_offset[2],
                    );
                } else {
                    glTranslatef(
                        2.5 + bob_x + v_gun_offset[1],
                        16.0 + v_gun_offset[0] - recoil_kick * 3.5,
                        -7.5 + bob_z + v_gun_offset[2],
                    );
                }
                let x_scale = if weapon_hand == 1 { -1.0 } else { 1.0 };
                if weapon_hand == 1 {
                    glDisable(0x0B44);
                }
                glRotatef(bob_ang[0] + recoil_kick * if dedicated_view { 2.0 } else { 10.0 }, 1.0, 0.0, 0.0);
                glRotatef(bob_ang[1], 0.0, 0.0, 1.0);
                glRotatef(bob_ang[2], 0.0, 1.0, 0.0);
                if let Some(view) = &hand.view {
                    let posed = weapon_switch
                        .and_then(|(is_draw, elapsed)| switch_weapon_pose(view, active_weapon, is_draw, elapsed))
                        .or_else(|| if matches!(active_weapon, 1 | 6 | 7) {
                            weapon_release_elapsed.and_then(|elapsed| release_weapon_pose(view, active_weapon, elapsed))
                                .or_else(|| view_weapon_pose(view, active_weapon, weapon_fire_elapsed, shotgun_reload))
                        } else {
                            view_weapon_pose(view, active_weapon, weapon_fire_elapsed, shotgun_reload)
                        });
                    let vertices = posed.as_deref().unwrap_or(&view.mesh.vertices);
                    let (vm_amb, vm_dir, _) = self.sample_light_grid_and_dlights_scaled(cam_pos, &dlights, opts.ambient_light_scale, opts.direct_light_scale);
                    let vm_rgb = [
                        (vm_amb[0] + vm_dir[0] * 0.5).clamp(0.2, 1.0),
                        (vm_amb[1] + vm_dir[1] * 0.5).clamp(0.2, 1.0),
                        (vm_amb[2] + vm_dir[2] * 0.5).clamp(0.2, 1.0),
                    ];
                    for group in &view.groups {
                        if group.texture != 0 {
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, group.texture);
                            glColor4f(vm_rgb[0], vm_rgb[1], vm_rgb[2], 1.0);
                        } else {
                            glDisable(GL_TEXTURE_2D);
                            glColor4f(0.65 * vm_rgb[0], 0.68 * vm_rgb[1], 0.72 * vm_rgb[2], 1.0);
                        }
                        glBegin(GL_TRIANGLES);
                        for &(index, uv_index) in &group.corners {
                            let [x, y, z] = vertices[index as usize];
                            let uv = view.mesh.texcoords[uv_index as usize];
                            glTexCoord2f(uv[0], uv[1]);
                            glVertex3f(-y * x_scale, x, z);
                        }
                        glEnd();
                        if group.chrome_texture != 0 {
                            #[cfg(target_os = "emscripten")]
                            let view_offset = [bob_x, 0.0, bob_z + view_weapon_fov_drop(fov, aspect as f32)];
                            glEnable(GL_TEXTURE_2D);
                            glBindTexture(GL_TEXTURE_2D, group.chrome_texture);
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                            glDepthMask(0);
                            glDepthFunc(GL_EQUAL);
                            #[cfg(not(target_os = "emscripten"))]
                            {
                                glTexGeni(GL_S, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                                glTexGeni(GL_T, GL_TEXTURE_GEN_MODE, GL_SPHERE_MAP);
                                glEnable(GL_TEXTURE_GEN_S);
                                glEnable(GL_TEXTURE_GEN_T);
                            }
                            glColor4f(1.0, 1.0, 1.0, 0.2);
                            glBegin(GL_TRIANGLES);
                            for triangle in group.corners.chunks_exact(3) {
                                let point = |corner: (u16, u16)| {
                                    let [x, y, z] = vertices[corner.0 as usize];
                                    [-y, x, z]
                                };
                                let [a, b, c] = [point(triangle[0]), point(triangle[1]), point(triangle[2])];
                                let u = [b[0]-a[0], b[1]-a[1], b[2]-a[2]];
                                let v = [c[0]-a[0], c[1]-a[1], c[2]-a[2]];
                                let n = [u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0]];
                                let length = (n[0]*n[0] + n[1]*n[1] + n[2]*n[2]).sqrt();
                                let normal = if length > 1e-8 { [n[0]/length, n[1]/length, n[2]/length] } else { [0.0, 0.0, 1.0] };
                                if length > 1e-8 { glNormal3f(normal[0], normal[1], normal[2]); }
                                for p in [a, b, c] {
                                    #[cfg(target_os = "emscripten")]
                                    {
                                        let [s, t] = viewmodel_sphere_map_uv(p, normal, view_offset);
                                        glTexCoord2f(s, t);
                                    }
                                    glVertex3f(p[0], p[1], p[2]);
                                }
                            }
                            glEnd();
                            #[cfg(not(target_os = "emscripten"))]
                            {
                                glDisable(GL_TEXTURE_GEN_S);
                                glDisable(GL_TEXTURE_GEN_T);
                            }
                            glDepthFunc(GL_LEQUAL);
                            glDepthMask(1);
                            glDisable(GL_BLEND);
                        }
                    }
                } else {
                if hand.texture_id != 0 {
                    glEnable(GL_TEXTURE_2D);
                    glBindTexture(GL_TEXTURE_2D, hand.texture_id);
                    glColor4f(1.0, 1.0, 1.0, 1.0);
                } else {
                    glDisable(GL_TEXTURE_2D);
                    glColor4f(0.65, 0.68, 0.72, 1.0);
                }
                glBegin(GL_TRIANGLES);
                for (v, uv) in &hand.triangles {
                    glTexCoord2f(uv[0], uv[1]);
                    glVertex3f(v[0], v[1], v[2]);
                }
                glEnd();
                if muzzle_flash && !hand.flash_triangles.is_empty() {
                    if hand.flash_texture_id != 0 {
                        glEnable(GL_TEXTURE_2D);
                        glBindTexture(GL_TEXTURE_2D, hand.flash_texture_id);
                        glColor4f(1.0, 1.0, 1.0, 1.0);
                    } else {
                        glDisable(GL_TEXTURE_2D);
                        let color = WEAPONS[active_weapon].color;
                        glColor4f(color[0], color[1], color[2], 0.8);
                    }
                    glEnable(GL_BLEND);
                    glBlendFunc(hand.flash_blend.0, hand.flash_blend.1);
                    glDepthMask(0);
                    glBegin(GL_TRIANGLES);
                    for (v, uv) in &hand.flash_triangles {
                        glTexCoord2f(uv[0], uv[1]);
                        glVertex3f(v[0], v[1], v[2]);
                    }
                    glEnd();
                    glDepthMask(1);
                    glDisable(GL_BLEND);
                }
                }
                if weapon_hand == 1 {
                    glEnable(0x0B44);
                }
            }
        }
    }
}

unsafe fn draw_sky_preview(sky: &SkyPreview, time: f32, sky_rend_type: bool) {
    // Archive faces and a scrolling cloud ceiling. Face orientation and
    // cloud projection are approximations pending renderer parity.
    let d = 1024.0;
    let low = -256.0;
    let high = 768.0;
    let faces = [
        [[-d,-d,low], [d,-d,low], [d,-d,high], [-d,-d,high]],
        [[d,d,low], [-d,d,low], [-d,d,high], [d,d,high]],
        [[-d,d,low], [-d,-d,low], [-d,-d,high], [-d,d,high]],
        [[d,-d,low], [d,d,low], [d,d,high], [d,-d,high]],
        [[-d,d,low], [d,d,low], [d,-d,low], [-d,-d,low]],
        [[-d,-d,high], [d,-d,high], [d,d,high], [-d,d,high]],
    ];
    let active_lightning = sky.lightning.as_ref().and_then(|cell| {
        let mut rt = cell.borrow_mut();
        rt.update(time).map(|(dir, dist)| (rt.texture, rt.depth, rt.size, dir, dist))
    });
    let cloud_boost = if active_lightning.is_some() { 1.5 } else { 1.0 };
    unsafe {
        glDisable(GL_CULL_FACE);
        // Match DrawSkyAndCloudLayers (0x20070250) r_SkyRendType state:
        // nonzero -> 0x40000100 (opaque + GL_ALPHA_TEST GL_GEQUAL 0.5)
        // zero    -> 0x165      (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA + alpha test off)
        if sky_rend_type {
            glDisable(GL_BLEND);
            glEnable(GL_ALPHA_TEST);
            glAlphaFunc(GL_GEQUAL, 0.5);
        } else {
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDisable(GL_ALPHA_TEST);
        }
        for (texture, vertices) in sky.faces.iter().zip(faces) {
            if *texture == 0 { continue; }
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, *texture);
            glColor4f(1.0, 1.0, 1.0, 1.0);
            glBegin(GL_QUADS);
            for (p, uv) in vertices.iter().zip([[0.0,1.0], [1.0,1.0], [1.0,0.0], [0.0,0.0]]) {
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(p[0], p[1], p[2]);
            }
            glEnd();
        }
        if sky.cloud != 0 {
            glDisable(GL_ALPHA_TEST);
            glDisable(GL_BLEND);
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, sky.cloud);
            let quad = cloud_preview_quad(sky.depth, sky.size, sky.speed, time);
            let n = 32;
            glBegin(GL_QUADS);
            for y in 0..n {
                for x in 0..n {
                    for (dx, dy) in [(0, 0), (0, 1), (1, 1), (1, 0)] {
                        let u = (x + dx) as f32 / n as f32;
                        let v = (y + dy) as f32 / n as f32;
                        let px = -1024.0 + u * 2048.0;
                        let py = -1024.0 + v * 2048.0;
                        let color = sky_gradient_color(sky.gradient, px * 16.0, py * 16.0);
                        glColor4f(
                            (color[0] * cloud_boost).min(1.0),
                            (color[1] * cloud_boost).min(1.0),
                            (color[2] * cloud_boost).min(1.0),
                            1.0,
                        );
                        glTexCoord2f(quad[0].1[0] + u * sky.size * 2.0,
                            quad[0].1[1] + v * sky.size * 2.0);
                        glVertex3f(px, py, sky.depth / 16.0);
                    }
                }
            }
            glEnd();
        }
        if let Some((bolt_tex, bolt_depth, _bolt_size, dir, dist)) = active_lightning {
            if bolt_tex != 0 {
                let r = (dist / 16.0).clamp(200.0, 850.0);
                let cx = dir[0] * r;
                let cy = dir[1] * r;
                let cz = dir[2] * r;
                let horiz = dir[0].hypot(dir[1]).max(1e-4);
                let right = [-dir[1] / horiz, dir[0] / horiz, 0.0];
                let half_w = (bolt_depth / 16.0).clamp(64.0, 256.0);
                let half_h = half_w * 1.5;
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE, GL_ONE);
                glDepthMask(0);
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, bolt_tex);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(cx - right[0] * half_w, cy - right[1] * half_w, cz - half_h);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(cx + right[0] * half_w, cy + right[1] * half_w, cz - half_h);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(cx + right[0] * half_w, cy + right[1] * half_w, cz + half_h);
                glTexCoord2f(0.0, 0.0);
                glVertex3f(cx - right[0] * half_w, cy - right[1] * half_w, cz + half_h);
                glEnd();
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
        glDisable(GL_ALPHA_TEST);
        glDisable(GL_BLEND);
        glColor4f(1.0, 1.0, 1.0, 1.0);
    }
}

unsafe fn apply_cull_mode(cull_mode: u8) {
    match cull_mode {
        0 => {
            glEnable(GL_CULL_FACE);
            glCullFace(GL_FRONT);
        }
        1 => {
            glEnable(GL_CULL_FACE);
            glCullFace(GL_BACK);
        }
        _ => {
            glDisable(GL_CULL_FACE);
        }
    }
}

fn surface_lod_indices<'a>(
    surf: &'a LoadedSurface,
    cam_pos: [f32; 3],
    cam_forward: [f32; 3],
    lod_bias: f32,
) -> std::borrow::Cow<'a, [u32]> {
    let Some(src) = &surf.patch_source else {
        return std::borrow::Cow::Borrowed(&surf.indices);
    };
    let dot = (surf.center[0] - cam_pos[0]) * cam_forward[0]
        + (surf.center[1] - cam_pos[1]) * cam_forward[1]
        + (surf.center[2] - cam_pos[2]) * cam_forward[2];
    let depth = (dot.abs() - src.radius).max(1.0);
    match crate::renderer::formats::slv_geometry::Geometry::filter_patch_lod_indices(
        src.grid_width,
        src.grid_height,
        &src.row_lod_errors,
        &src.col_lod_errors,
        lod_bias,
        depth,
    ) {
        Some(filtered) => std::borrow::Cow::Owned(filtered),
        None => std::borrow::Cow::Borrowed(&surf.indices),
    }
}

unsafe fn draw_surface_base(surf: &LoadedSurface, indices: &[u32]) {
    glBegin(GL_TRIANGLES);
    for &idx in indices {
        let v = &surf.vertices[idx as usize];
        glTexCoord2f(v.texture_uv[0], v.texture_uv[1]);
        glVertex3f(v.position[0], v.position[1], v.position[2]);
    }
    glEnd();
}

#[inline]
fn wave_deformed_position(v: &Vertex, wave: Option<WaveDeformSpec>, time: f32) -> [f32; 3] {
    wave_deformed_position_scaled(v, wave, time, 1.0)
}

#[inline]
fn wave_deformed_position_scaled(
    v: &Vertex,
    wave: Option<WaveDeformSpec>,
    time: f32,
    wave_scale: f32,
) -> [f32; 3] {
    use crate::renderer::formats::resource::DeformKind;
    let Some(w) = wave else { return v.position };
    let div = if w.div.abs() > 1e-4 { w.div } else { 150.0 };
    let amp = w.amp * wave_scale;
    match w.kind {
        DeformKind::Bulge => {
            let phase = time * w.freq + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            [
                v.position[0] + v.normal[0] * disp,
                v.position[1] + v.normal[1] * disp,
                v.position[2] + v.normal[2] * disp,
            ]
        }
        DeformKind::Wave => {
            let phase = time * w.freq + (v.position[0] + v.position[1] + v.position[2]) / div + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            [
                v.position[0] + v.normal[0] * disp,
                v.position[1] + v.normal[1] * disp,
                v.position[2] + v.normal[2] * disp,
            ]
        }
        DeformKind::Squeeze => {
            let phase = time * w.freq
                + (v.position[0] + v.position[1] + v.position[2] + v.texture_uv[0] + v.texture_uv[1]) / div
                + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            [
                v.position[0] + v.normal[0] * disp,
                v.position[1] + v.normal[1] * disp,
                v.position[2] + v.normal[2] * disp,
            ]
        }
        DeformKind::FromCenter => {
            let phase = time * w.freq + w.phase;
            let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
            let len = (v.position[0] * v.position[0] + v.position[1] * v.position[1] + v.position[2] * v.position[2]).sqrt();
            if len > 1e-4 {
                [
                    v.position[0] + (v.position[0] / len) * disp,
                    v.position[1] + (v.position[1] / len) * disp,
                    v.position[2] + (v.position[2] / len) * disp,
                ]
            } else {
                v.position
            }
        }
    }
}

unsafe fn draw_surface_animated_base(
    surf: &LoadedSurface,
    indices: &[u32],
    cam_pos: [f32; 3],
    rot: Option<&RotatingBrush>,
    time: f32,
    wave_scale: f32,
) {
    if !surf.lava_animation
        && surf.wave_deform.is_none()
        && surf.base_tc_mod.is_none()
        && surf.tc_mods.is_empty()
        && surf.tex_gen == TexGenMode::Base
        && surf.rgb_wave.is_none()
        && surf.alpha_wave.is_none()
        && surf.rgb_mode == ShaderColorMode::Identity
        && surf.alpha_mode == ShaderColorMode::Identity
    {
        unsafe { draw_surface_base(surf, indices) };
        return;
    }
    unsafe {
        let mut mv = [0.0f32; 16];
        if surf.tex_gen == TexGenMode::SphereMap {
            glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
        }
        let per_vertex_color = matches!(
            surf.rgb_mode,
            ShaderColorMode::Vertex | ShaderColorMode::OneMinusVertex | ShaderColorMode::LightingDiffuse
        ) || matches!(
            surf.alpha_mode,
            ShaderColorMode::Vertex | ShaderColorMode::OneMinusVertex
        );
        let base_rgb = match surf.rgb_mode {
            ShaderColorMode::Wave(w) => {
                let c = w.eval(time).clamp(0.0, 1.0);
                [c, c, c]
            }
            ShaderColorMode::Fixed | ShaderColorMode::Entity => [surf.tint[0], surf.tint[1], surf.tint[2]],
            ShaderColorMode::OneMinusEntity => [1.0 - surf.tint[0], 1.0 - surf.tint[1], 1.0 - surf.tint[2]],
            _ => [1.0, 1.0, 1.0],
        };
        let base_alpha = match surf.alpha_mode {
            ShaderColorMode::Wave(w) => w.eval(time).clamp(0.0, 1.0),
            ShaderColorMode::Fixed | ShaderColorMode::Entity => surf.tint[3],
            ShaderColorMode::OneMinusEntity => 1.0 - surf.tint[3],
            _ => surf.tint[3],
        };
        if !per_vertex_color {
            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
        }
        glBegin(GL_TRIANGLES);
        for &idx in indices {
            let v = &surf.vertices[idx as usize];
            if per_vertex_color {
                let vc = [
                    f32::from(v.color[0]) / 255.0,
                    f32::from(v.color[1]) / 255.0,
                    f32::from(v.color[2]) / 255.0,
                    f32::from(v.color[3]) / 255.0,
                ];
                let rgb = match surf.rgb_mode {
                    ShaderColorMode::Vertex | ShaderColorMode::LightingDiffuse => [vc[0], vc[1], vc[2]],
                    ShaderColorMode::OneMinusVertex => [1.0 - vc[0], 1.0 - vc[1], 1.0 - vc[2]],
                    _ => base_rgb,
                };
                let a = match surf.alpha_mode {
                    ShaderColorMode::Vertex => vc[3],
                    ShaderColorMode::OneMinusVertex => 1.0 - vc[3],
                    _ => base_alpha,
                };
                glColor4f(rgb[0], rgb[1], rgb[2], a);
            }
            let mut uv = match surf.tex_gen {
                TexGenMode::Base => {
                    if surf.lava_animation {
                        lava_preview_uv(v.texture_uv, v.position, time)
                    } else {
                        v.texture_uv
                    }
                }
                TexGenMode::Environment => crate::renderer::formats::slv_geometry::environment_texture_uv(
                    v.position,
                    v.normal,
                    cam_pos,
                    [1.0, 1.0],
                )
                .unwrap_or(v.texture_uv),
                TexGenMode::SphereMap => [
                    (v.normal[0] * mv[0] + v.normal[1] * mv[4] + v.normal[2] * mv[8] + 1.0) * 0.5,
                    (1.0 - (v.normal[0] * mv[1] + v.normal[1] * mv[5] + v.normal[2] * mv[9])) * 0.5,
                ],
                TexGenMode::SphereMapEnvironment => {
                    let n = if let Some(r) = rot {
                        r.rotate_vector(v.normal, time, false)
                    } else {
                        v.normal
                    };
                    [(n[0] + 1.0) * 0.5, (n[1] + 1.0) * 0.5]
                }
            };
            if let Some((scale, rotate_deg_per_sec)) = surf.base_tc_mod {
                let r = crate::renderer::formats::slv_geometry::rotate_uv(
                    uv,
                    rotate_deg_per_sec,
                    time,
                );
                uv = [
                    (r[0] - 0.5) * scale[0] + 0.5,
                    (r[1] - 0.5) * scale[1] + 0.5,
                ];
            }
            if !surf.tc_mods.is_empty() {
                uv = apply_texcoord_mods(uv, v.position, time, &surf.tc_mods);
            }
            let pos = wave_deformed_position_scaled(v, surf.wave_deform, time, wave_scale);
            glTexCoord2f(uv[0], uv[1]);
            glVertex3f(pos[0], pos[1], pos[2]);
        }
        glEnd();
    }
}

unsafe fn draw_extra_wall_layers(
    surf: &LoadedSurface,
    cam_pos: [f32; 3],
    rot: Option<&RotatingBrush>,
    time: f32,
    wave_scale: f32,
) {
    use crate::renderer::formats::resource::WallEffectBlend;
    unsafe {
        let mut mv = [0.0f32; 16];
        for layer in &surf.extra_wall_layers {
            let tex_id = if let Some((ref frames, sec)) = layer.animation
                && !frames.is_empty()
                && sec > 0.0
            {
                let idx = ((time.max(0.0) / sec) as usize) % frames.len();
                frames[idx]
            } else {
                layer.texture_id
            };
            if tex_id == 0 {
                continue;
            }
            match layer.blend {
                WallEffectBlend::Additive => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE);
                }
                WallEffectBlend::AdditiveAlpha => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                }
                WallEffectBlend::Alpha(_) | WallEffectBlend::VertDecay(_) => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                }
                WallEffectBlend::Opaque => {
                    glDisable(GL_BLEND);
                }
            }
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, tex_id);
            if layer.tex_gen == TexGenMode::SphereMap {
                glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
            }
            let base_rgb = match layer.rgb_mode {
                ShaderColorMode::Wave(w) => {
                    let c = w.eval(time).clamp(0.0, 1.0);
                    [c, c, c]
                }
                ShaderColorMode::Fixed | ShaderColorMode::Entity => {
                    [layer.tint[0], layer.tint[1], layer.tint[2]]
                }
                ShaderColorMode::OneMinusEntity => {
                    [1.0 - layer.tint[0], 1.0 - layer.tint[1], 1.0 - layer.tint[2]]
                }
                _ => [1.0, 1.0, 1.0],
            };
            let base_alpha = match layer.alpha_mode {
                ShaderColorMode::Wave(w) => w.eval(time).clamp(0.0, 1.0),
                ShaderColorMode::Fixed | ShaderColorMode::Entity => layer.tint[3],
                ShaderColorMode::OneMinusEntity => 1.0 - layer.tint[3],
                _ => layer.tint[3],
            };
            let vert_decay = match layer.blend {
                WallEffectBlend::VertDecay(decay) => Some(decay),
                _ => None,
            };
            let decay_max_z = if vert_decay.is_some() {
                surf.indices
                    .iter()
                    .map(|&idx| surf.vertices[idx as usize].position[2])
                    .fold(-99999.0f32, f32::max)
            } else {
                0.0
            };
            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
            glBegin(GL_TRIANGLES);
            for &idx in &surf.indices {
                let v = &surf.vertices[idx as usize];
                let mut uv = match layer.tex_gen {
                    TexGenMode::Base => v.texture_uv,
                    TexGenMode::Environment => {
                        crate::renderer::formats::slv_geometry::environment_texture_uv(
                            v.position,
                            v.normal,
                            cam_pos,
                            [1.0, 1.0],
                        )
                        .unwrap_or(v.texture_uv)
                    }
                    TexGenMode::SphereMap => [
                        (v.normal[0] * mv[0] + v.normal[1] * mv[4] + v.normal[2] * mv[8] + 1.0)
                            * 0.5,
                        (1.0 - (v.normal[0] * mv[1] + v.normal[1] * mv[5] + v.normal[2] * mv[9]))
                            * 0.5,
                    ],
                    TexGenMode::SphereMapEnvironment => {
                        let n = if let Some(r) = rot {
                            r.rotate_vector(v.normal, time, false)
                        } else {
                            v.normal
                        };
                        [(n[0] + 1.0) * 0.5, (n[1] + 1.0) * 0.5]
                    }
                };
                if !layer.tc_mods.is_empty() {
                    uv = apply_texcoord_mods(uv, v.position, time, &layer.tc_mods);
                }
                let pos = wave_deformed_position_scaled(v, surf.wave_deform, time, wave_scale);
                if let Some(decay) = vert_decay {
                    let a = crate::renderer::formats::resource::vert_decay_alpha(decay, decay_max_z, pos[2])
                        .map_or(base_alpha, |u| f32::from(u) / 255.0);
                    glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], a);
                }
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(pos[0], pos[1], pos[2]);
            }
            glEnd();
        }
    }
}

unsafe fn draw_glow_box(c: [f32; 3], r: f32, cr: f32, cg: f32, cb: f32, ca: f32) {
    unsafe {
        glColor4f(cr, cg, cb, ca);
        glBegin(GL_TRIANGLES);
        let pts = [
            [c[0] - r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] + r, c[2] - r],
            [c[0] - r, c[1] + r, c[2] - r],
            [c[0] - r, c[1] - r, c[2] + r],
            [c[0] + r, c[1] - r, c[2] + r],
            [c[0] + r, c[1] + r, c[2] + r],
            [c[0] - r, c[1] + r, c[2] + r],
        ];
        let tris = [
            [0, 1, 2], [0, 2, 3],
            [4, 5, 6], [4, 6, 7],
            [0, 1, 5], [0, 5, 4],
            [2, 3, 7], [2, 7, 6],
            [0, 3, 7], [0, 7, 4],
            [1, 2, 6], [1, 6, 5],
        ];
        for t in tris {
            for idx in t {
                let p = pts[idx];
                glVertex3f(p[0], p[1], p[2]);
            }
        }
        glEnd();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shipped_first_person_weapons_have_arm_and_weapon_materials() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        for w in WEAPONS {
            let name = w.hand_smd.trim_start_matches("hands/").trim_end_matches(".smd");
            let root = Path::new(&data).join("models").join(name);
            let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(root.join(format!("{name}.smd"))).unwrap()).unwrap();
            assert!(mesh.prepare_rigid_player_preview(), "{name}");
            let s = mesh.skeleton.as_ref().unwrap();
            assert_eq!(s.bone_materials.len(), s.vertex_ranges.len(), "{name}");
            assert!(s.vertex_ranges.iter().zip(&s.bone_materials).any(|(r,m)| r.1 > 0 && m.is_some()), "{name}");
            assert!(s.vertex_ranges.iter().zip(&s.bone_materials).any(|(r,m)| r.1 > 0 && m.is_none()), "{name}");
            assert!(mesh.faces.iter().all(|(face, _)| s.vertex_ranges.iter().any(|&range|
                crate::renderer::formats::smd::face_in_vertex_range(*face, range))), "{name}");
        }
    }

    #[test]
    fn loaded_map_uses_dedicated_first_person_weapon_meshes() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
        for (index, weapon) in WEAPONS.iter().enumerate() {
            let model = map.hand_models[index].as_ref().unwrap();
            let view = model.view.as_ref().unwrap();
            assert!(!view.groups.is_empty(), "{}", weapon.name);
            assert!(view.groups.iter().all(|group| group.texture != 0 && !group.corners.is_empty()), "{}", weapon.name);
            if [2, 5, 6].contains(&index) {
                assert!(view.groups.iter().any(|group| group.chrome_texture != 0), "{}", weapon.name);
            }
            let idle = view_weapon_pose(view, index, None, false).expect("shipped idle pose");
            let (_, first, last) = VIEW_WEAPON_FRAMES[index];
            let duration = (last - first) as f32 * view.action.as_ref().unwrap().frame_time.unwrap();
            let time = duration.min(weapon.fire_interval) * 0.5;
            let firing = view_weapon_pose(view, index, Some(time), false).expect("shipped firing pose");
            assert_eq!(idle.len(), view.mesh.vertices.len());
            assert!(idle.iter().zip(&firing).any(|(a, b)| a != b), "{}", weapon.name);
        }
    }

    #[test]
    fn shotgun_reload_moves_rendered_mesh_vertices_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
        let view = map.hand_models[2].as_ref().unwrap().view.as_ref().unwrap();
        let frame_time = map.view_weapon_frame_time(2);
        let idle = view_weapon_pose(view, 2, None, true).unwrap();
        let reload = view_weapon_pose(view, 2, Some(shotgun_cycle_times(frame_time).0 + 10.0 * frame_time * 0.8), true).unwrap();
        let max_movement = view.groups.iter().flat_map(|group| &group.corners)
            .map(|&(index, _)| {
                let i = index as usize;
                (0..3).map(|axis| (idle[i][axis] - reload[i][axis]).powi(2)).sum::<f32>().sqrt()
            }).fold(0.0_f32, f32::max);
        assert!(max_movement > 1.0, "reload moved rendered vertices only {max_movement}");
    }
    #[test]
    fn grenade_post_fire_moves_rendered_mesh_vertices_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
        let view = map.hand_models[3].as_ref().unwrap().view.as_ref().unwrap();
        let frame_time = map.view_weapon_frame_time(3);
        let idle = view_weapon_pose(view, 3, None, false).unwrap();
        let reload = view_weapon_pose(view, 3, Some(grenade_cycle_times(frame_time).0 + 8.0 * frame_time), false).unwrap();
        let max_movement = view.groups.iter().flat_map(|group| &group.corners)
            .map(|&(index, _)| {
                let i = index as usize;
                (0..3).map(|axis| (idle[i][axis] - reload[i][axis]).powi(2)).sum::<f32>().sqrt()
            }).fold(0.0_f32, f32::max);
        assert!(max_movement > 1.0, "post-fire moved rendered vertices only {max_movement}");
    }
    #[test]
    fn elektra_release_moves_rendered_mesh_vertices_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
        let view = map.hand_models[7].as_ref().unwrap().view.as_ref().unwrap();
        let frame_time = map.view_weapon_frame_time(7);
        let start = release_weapon_pose(view, 7, 0.0).unwrap();
        let later = release_weapon_pose(view, 7, 5.0 * frame_time).unwrap();
        let max_movement = view.groups.iter().flat_map(|group| &group.corners)
            .map(|&(index, _)| {
                let i = index as usize;
                (0..3).map(|axis| (start[i][axis] - later[i][axis]).powi(2)).sum::<f32>().sqrt()
            }).fold(0.0_f32, f32::max);
        assert!(max_movement > 0.01, "release moved rendered vertices only {max_movement}");
    }
    #[test]
    fn hyperblaster_release_moves_rendered_mesh_vertices_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
        let view = map.hand_models[6].as_ref().unwrap().view.as_ref().unwrap();
        let frame_time = map.view_weapon_frame_time(6);
        let start = release_weapon_pose(view, 6, 0.0).unwrap();
        let later = release_weapon_pose(view, 6, 15.0 * frame_time).unwrap();
        let max_movement = view.groups.iter().flat_map(|group| &group.corners)
            .map(|&(index, _)| {
                let i = index as usize;
                (0..3).map(|axis| (start[i][axis] - later[i][axis]).powi(2)).sum::<f32>().sqrt()
            }).fold(0.0_f32, f32::max);
        assert!(max_movement > 0.01, "release moved rendered vertices only {max_movement}");
    }
    #[test]
    fn blaster_box_hits_nearest_bot_without_crossing_world_impact() {
        let start = [0.0, 19.0, 32.0];
        let end = [200.0, 19.0, 32.0];
        let actors = [(0, [140.0, 0.0, 0.0]), (1, [80.0, 0.0, 0.0])];
        // The center ray misses, but the four-unit projectile extent grazes.
        assert!(player_ray_distance(start, [1.0, 0.0, 0.0], actors[1].1, 200.0).is_none());
        let (index, fraction) = nearest_projectile_actor(start, end, 1.0, actors.into_iter()).unwrap();
        assert_eq!(index, 1);
        assert!((fraction - (60.0 - 0.0125) / 200.0).abs() < 0.00001);
        assert!(nearest_projectile_actor(start, end, fraction, actors.into_iter()).is_none());
        assert!(nearest_projectile_actor(start, end, 0.2, actors.into_iter()).is_none());
        let overlap = nearest_projectile_actor([80.0, 0.0, 32.0], end, 1.0, actors.into_iter()).unwrap();
        assert_eq!(overlap, (1, 0.0));
    }

    #[test]
    fn actor_box_sweep_blocks_slides_and_supports_vertical_contact() {
        use super::{slide_move_candidate, trace_actor_box};
        use crate::renderer::formats::slv::BrushTrace;
        let target = [100.0, 0.0, 0.0];
        let hit = trace_actor_box([0.0, 0.0, 0.0], [200.0, 0.0, 0.0], target).unwrap();
        assert_eq!(hit.normal, [-1.0, 0.0, 0.0]);
        assert!((hit.fraction - (68.0 - 0.0125) / 200.0).abs() < 0.00001);
        assert!(trace_actor_box([0.0, 0.0, 100.0], [200.0, 0.0, 100.0], target).is_none());
        let landing = trace_actor_box([100.0, 0.0, 100.0], [100.0, 0.0, 0.0], target).unwrap();
        assert_eq!(landing.normal, [0.0, 0.0, 1.0]);
        assert!(trace_actor_box(target, target, target).unwrap().all_solid);
        let escaping = trace_actor_box(target, [200.0, 0.0, 0.0], target).unwrap();
        assert!(escaping.start_solid && !escaping.all_solid);
        let mut position = [0.0, 0.0, 0.0];
        let mut velocity = [200.0, 50.0, 0.0];
        slide_move_candidate(&mut position, &mut velocity, 0.5, 0.0, None, |start, end| {
            trace_actor_box(start, end, target).unwrap_or(BrushTrace {
                fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false,
            })
        });
        assert!(position[0] < 68.0 && position[0] > 67.0, "{position:?}");
        assert!(position[1] > 20.0, "{position:?}");
    }

    #[test]
    fn live_player_movement_collides_with_living_bot_but_not_dead_bot() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = std::path::Path::new(&dir);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
        map.spawn_bot_previews(data, &entries, false, |_| None);
        map.gravity = 0.0;
        let start = map.spawn_pos;
        let direction = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]]
            .into_iter().find(|dir| {
                let end = [start[0] + dir[0] * 120.0, start[1] + dir[1] * 120.0, start[2]];
                map.trace_player_box(start, end, &[]).is_ok_and(|hit| hit.fraction == 1.0 && !hit.start_solid)
            }).expect("spawn needs an unobstructed direction for this test");
        map.bots[0].feet = [start[0] + direction[0] * 80.0, start[1] + direction[1] * 80.0, start[2]];
        let run = |map: &LoadedMap| {
            let mut feet = start;
            let mut velocity = [direction[0] * 320.0, direction[1] * 320.0, 0.0];
            let mut ground = false;
            map.step_player(&mut feet, &mut velocity, &mut ground, [0.0; 2], false, false, 0.0, 0.25);
            (feet[0] - start[0]) * direction[0] + (feet[1] - start[1]) * direction[1]
        };
        let blocked = run(&map);
        map.bots[0].health = 0;
        let unblocked = run(&map);
        assert!(blocked < 49.0 && blocked > 47.0, "blocked={blocked}");
        assert!(unblocked > 79.0, "unblocked={unblocked}");
        let player = [start[0] + direction[0] * 80.0, start[1] + direction[1] * 80.0, start[2]];
        map.bots[0].feet = start;
        map.bots[0].velocity = [direction[0] * 320.0, direction[1] * 320.0, 0.0];
        map.bots[0].on_ground = false;
        map.bots[0].health = 100;
        map.step_bots(player, false, false, 0.25, None);
        let feet = map.bots[0].feet;
        let bot_travel = (feet[0] - start[0]) * direction[0] + (feet[1] - start[1]) * direction[1];
        assert!(bot_travel < 49.0 && bot_travel > 47.0, "bot travel={bot_travel}");
    }

    #[test]
    fn ground_slope_projection_preserves_speed_through_slide() {
        let normal = [-0.6, 0.0, 0.8];
        let mut velocity = [200.0, 0.0, 0.0];
        super::project_ground_velocity(&mut velocity, normal);
        assert!(velocity[2] > 100.0, "{velocity:?}");
        assert!((velocity.iter().map(|v| v * v).sum::<f32>().sqrt() - 200.0).abs() < 0.001);
        let projected = velocity;
        let mut position = [0.0; 3];
        super::slide_move_candidate(&mut position, &mut velocity, 0.1, 0.0, Some(normal), |_, _| {
            crate::renderer::formats::slv::BrushTrace {
                fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false,
            }
        });
        assert!(position[2] > 0.0);
        assert_eq!(velocity, projected);
        let mut separating = [-100.0, 0.0, 0.0];
        super::project_ground_velocity(&mut separating, normal);
        assert_eq!(separating, [-100.0, 0.0, 0.0]);
    }

    #[test]
    fn gravity_trigger_uses_original_default_and_additive_touch_correction() {
        let objects = br#"
          { "classname" "trigger_gravity" "origin" "0 0 0" "gravity" "170" }
          { "classname" "trigger_gravity" "origin" "0 0 0" "gravity" "0" }
          { "classname" "trigger_gravity" "origin" "1000 0 0" "gravity" "300" }
        "#;
        let triggers = super::parse_gravity_triggers(objects, &[]);
        assert_eq!(triggers.len(), 3);
        assert_eq!(triggers[1].gravity, 400.0);
        let delta = super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1);
        assert!((delta - 103.0).abs() < 0.001);
        assert_eq!(super::gravity_trigger_velocity_delta(&triggers, [500.0, 0.0, 0.0], 800.0, 0.1), 0.0);
    }

    #[test]
    fn gravity_trigger_modifies_live_player_velocity_after_movement() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let mut map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
        let mut feet = map.spawn_pos;
        let mut velocity = [0.0; 3];
        let mut grounded = false;
        let mut baseline_feet = feet;
        let mut baseline_velocity = velocity;
        let mut baseline_grounded = grounded;
        map.step_player(&mut baseline_feet, &mut baseline_velocity, &mut baseline_grounded, [0.0; 2], false, false, 0.0, 0.01);
        map.gravity_triggers.push(super::GravityTrigger {
            bounds_min: [-100000.0; 3], bounds_max: [100000.0; 3], gravity: 170.0,
            active: true, targetname: None,
        });
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 0.01);
        assert_eq!(feet, baseline_feet);
        assert!((velocity[2] - baseline_velocity[2] - (map.gravity - 170.0) * 0.01).abs() < 0.001);
    }

    #[test]
    fn gravity_controls_toggle_on_entry_and_respect_initial_run() {
        let objects = br#"
          { "classname" "trigger_gravity" "targetname" "lowgrav" "origin" "0 0 0" "gravity" "200" "run" "0" }
          { "classname" "trigger_multiple" "target" "LOWGRAV" "origin" "0 0 0" }
        "#;
        let mut triggers = super::parse_gravity_triggers(objects, &[]);
        let mut controls = super::parse_gravity_controls(objects, &[], &triggers);
        assert_eq!(controls.len(), 1);
        assert_eq!(super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1), 0.0);
        super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
        assert!((super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1) - 60.0).abs() < 0.001);
        super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
        assert!(triggers[0].active);
        super::update_gravity_controls(&mut controls, &mut triggers, [1000.0, 0.0, 0.0]);
        super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
        assert!(!triggers[0].active);
    }

    #[test]
    fn step_slide_candidate_climbs_swept_brush() {
        use crate::renderer::formats::slv::{BrushTrace, Plane, trace_convex_brush};
        fn box_planes(min: [f32; 3], max: [f32; 3]) -> Vec<Plane> {
            (0..3).flat_map(|axis| {
                let mut n = [0.0; 3];
                n[axis] = 1.0;
                let mut neg = [0.0; 3];
                neg[axis] = -1.0;
                [Plane { normal: n, distance: max[axis], source_type: 0, sign_bits: 0 },
                 Plane { normal: neg, distance: -min[axis], source_type: 0, sign_bits: 0 }]
            }).collect()
        }
        let floor = box_planes([-100.0, -100.0, -100.0], [100.0, 100.0, 0.0]);
        let step = box_planes([5.0, -100.0, 0.0], [20.0, 100.0, 8.0]);
        let mut p = [0.0, 0.0, 1.0];
        let mut v = [10.0, 0.0, 0.0];
        super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
            let mut out = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
            for planes in [&floor, &step] {
                if let Some(hit) = trace_convex_brush(planes, start, end, [0.0; 3], [0.0; 3]) {
                    out.all_solid |= hit.all_solid;
                    out.start_solid |= hit.start_solid;
                    if hit.fraction < out.fraction { out.fraction = hit.fraction; out.normal = hit.normal; }
                }
            }
            out
        });
        assert!((p[0] - 10.0).abs() < 0.01, "{p:?}");
        assert!((p[2] - 8.0125).abs() < 0.01, "{p:?}");
    }

    #[test]
    fn step_slide_candidate_retries_from_raised_origin() {
        use crate::renderer::formats::slv::BrushTrace;
        let clear = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
        let wall = BrushTrace { fraction: 0.5, normal: [-1.0, 0.0, 0.0], ..clear };
        let floor = BrushTrace { fraction: 0.5, normal: [0.0, 0.0, 1.0], ..clear };
        let mut calls = Vec::new();
        let mut p = [0.0; 3];
        let mut v = [10.0, 0.0, 0.0];
        super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
            calls.push((start, end));
            match calls.len() { 1 => wall, 2 => clear, 3 => floor, 4 => clear, 5 => clear, 6 => floor, _ => panic!("unexpected trace") }
        });
        assert_eq!(calls.len(), 6);
        assert_eq!(calls[3], ([0.0, 0.0, 18.0], [0.0, 0.0, 18.0]));
        assert_eq!(calls[4].0, [0.0, 0.0, 18.0]);
        assert_eq!(p, [10.0, 0.0, 9.0]);
    }

    #[test]
    fn step_slide_candidate_does_not_step_upward_without_ground() {
        use crate::renderer::formats::slv::BrushTrace;
        let clear = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
        let mut count = 0;
        let mut p = [0.0; 3];
        let mut v = [10.0, 0.0, 10.0];
        super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |_, _| {
            count += 1;
            if count == 1 { BrushTrace { fraction: 0.5, normal: [-1.0, 0.0, 0.0], ..clear } } else { clear }
        });
        assert_eq!(count, 3);
        assert!((p[0] - 5.0).abs() < 0.01);
        assert_eq!(p[2], 10.0);
    }

    #[test]
    fn slide_candidate_integrates_gravity_without_collision() {
        use crate::renderer::formats::slv::BrushTrace;
        let mut p = [0.0; 3];
        let mut v = [10.0, 0.0, 20.0];
        let blocked = super::slide_move_candidate(&mut p, &mut v, 0.5, 40.0, None,
            |_, _| BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false });
        assert!(!blocked);
        assert_eq!(p, [5.0, 0.0, 5.0]);
        assert_eq!(v, [10.0, 0.0, 0.0]);
    }

    #[test]
    fn slide_candidate_preserves_motion_along_wall() {
        use crate::renderer::formats::slv::BrushTrace;
        let mut p = [0.0; 3];
        let mut v = [10.0, 4.0, 0.0];
        let blocked = super::slide_move_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
            let fraction = if end[0] > 5.0 { (5.0 - start[0]) / (end[0] - start[0]) } else { 1.0 };
            BrushTrace { fraction, normal: [-1.0, 0.0, 0.0], start_solid: false, all_solid: false }
        });
        assert!(blocked);
        assert!(p[0] <= 5.0 && p[0] > 4.9);
        assert!((p[1] - 4.0).abs() < 0.001);
        assert!(v[0].abs() < 0.02);
        assert_eq!(v[1], 4.0);
    }

    #[test]
    fn slide_candidate_stops_at_two_wall_corner() {
        use crate::renderer::formats::slv::BrushTrace;
        let mut p = [0.0; 3];
        let mut v = [10.0, 10.0, 2.0];
        let blocked = super::slide_move_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
            let mut hit = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
            for axis in 0..2 {
                if end[axis] > 5.0 {
                    let fraction = ((5.0 - start[axis]) / (end[axis] - start[axis])).max(0.0);
                    if fraction < hit.fraction {
                        hit.fraction = fraction;
                        hit.normal = if axis == 0 { [-1.0, 0.0, 0.0] } else { [0.0, -1.0, 0.0] };
                    }
                }
            }
            hit
        });
        assert!(blocked);
        assert!(p[0] <= 5.0 && p[1] <= 5.0);
        assert!((p[2] - 2.0).abs() < 0.01);
        assert!(v[0].abs() < 0.02 && v[1].abs() < 0.02);
    }

    #[test]
    fn sampled_step_cannot_pass_through_ceiling() {
        let hit = super::try_sampled_step([0.0; 3], 0, 4.0, 18.0, |p|
            (p[0] < 1.0 && p[2] >= 6.0 && p[2] <= 12.0) || (p[0] >= 1.0 && p[2] < 8.0));
        assert_eq!(hit, None);
    }

    #[test]
    fn sampled_step_climbs_obstacle_and_stops_above_it() {
        let hit = super::try_sampled_step([0.0; 3], 0, 4.0, 18.0, |p|
            p[0] >= 1.0 && p[2] < 8.0);
        assert_eq!(hit, Some([4.0, 0.0, 8.0]));
    }

    #[test]
    fn archaic_future_red_base_patches_stop_player() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert!(!map.patch_collision.is_empty());
        for xy in [[2000., 31.], [2090., -111.]] {
            let mut feet = [xy[0], xy[1], 303.];
            let mut velocity = [0.; 3];
            let mut ground = false;
            for _ in 0..120 {
                map.step_player(&mut feet, &mut velocity, &mut ground, [0.; 2], false, false, 0., 1. / 60.);
            }
            assert!(ground && feet[2] >= 254., "fell through at {xy:?}: {feet:?}");
        }
        assert!(map.patch_collision.iter().any(|p| p.overlaps([2080., -145., 280.], [2100., -120., 340.])));
    }

    #[test]
    fn static_world_patch_collision_is_not_map_specific() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        for name in ["af", "enter"] {
            let map = load_slv_map(name, &data.join("Maps"), Some(data), |_| None).unwrap();
            assert!(!map.patch_collision.is_empty(), "{name} has no static patch collision");
        }
    }
    #[test]
    fn bots_collect_pickups_and_armor_absorbs_combat_damage() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
        map.spawn_bot_previews(data, &entries, false, |_| None);
        let bot = &mut map.bots[0];
        bot.feet = [100.0, 100.0, 0.0];
        bot.health = 60;
        let make = |kind| PickupItem { origin: [100.0, 100.0, 0.0], yaw: 0.0, kind,
            model_index: 0, respawn_timer: 0.0, despawn_timer: None, drop_to_floor: false };
        map.pickups = vec![make(PickupKind::Health { amount: 25, overheal: false }),
            make(PickupKind::Armor { amount: 50, max_armor: 100 }),
            make(PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 }),
            make(PickupKind::Ammo { weapon_idx: 2, amount: 5 })];
        assert!(map.step_pickups([0.0; 3], 100, 0, 0.1).is_empty());
        assert_eq!((map.bots[0].health, map.bots[0].armor), (85, 50));
        assert!(map.bots[0].owned_weapons[2]);
        assert_eq!(map.bots[0].ammo[2], 15);
        assert!(map.pickups.iter().all(|p| p.respawn_timer == 20.0));
        map.bots[0].apply_combat_damage(20);
        assert_eq!((map.bots[0].health, map.bots[0].armor), (75, 40));
        map.bots[0].apply_combat_damage(2);
        assert_eq!(map.bots[0].take_voice(), Some(BotVoice::Pain(74)));
        assert_eq!(map.bots[0].take_voice(), None);
        map.bots[0].apply_combat_damage(2);
        assert_eq!(map.bots[0].take_voice(), None, "pain sounds are rate-limited");
        map.bots[0].apply_combat_damage(999);
        assert_eq!(map.bots[0].take_voice(), Some(BotVoice::Death));
        map.bots[0].health = 0;
        map.pickups[0].respawn_timer = 0.0;
        map.step_pickups([0.0; 3], 100, 0, 0.1);
        assert_eq!(map.pickups[0].respawn_timer, 0.0);
    }

    #[test]
    fn player_team_materials_preserve_default_outside_team_games() {
        let mut scripts = EffectorScriptIndex::default();
        scripts.add_script_bytes(b".Effector 'kc_301f_blue0' ( Layer '0' ( Map = player/blue ) ) .Effector 'kc_301f_red0' ( Layer '0' ( Map = player/red ) )").unwrap();
        let select = |mode, team| player_team_texture_name(b"kc_301f_default0", mode, team, Some(&scripts));
        assert_eq!(select(true, Some(b"1")), Some(b"player/blue".to_vec()));
        assert_eq!(select(true, Some(b"2")), Some(b"player/red".to_vec()));
        assert_eq!(select(false, Some(b"1")), None);
        assert_eq!(select(true, None), None);
        assert_eq!(select(true, Some(b"3")), None);
        assert_eq!(player_team_texture_name(b"unknown_default0", true, Some(b"1"), Some(&scripts)), None);
    }

    #[test]
    fn shipped_player_team_materials_resolve() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let scripts = EffectorScriptIndex::scan_directory(Path::new(&dir)).unwrap();
        for model in ["ron", "cat", "baster", "robot", "fatman", "kc_301f", "paul", "rock_ray", "rd_600m"] {
            let default = format!("{model}_default0");
            for team in [b"1".as_slice(), b"2".as_slice()] {
                assert!(player_team_texture_name(default.as_bytes(), true, Some(team), Some(&scripts)).is_some(), "{model}");
            }
        }
    }

    #[test]
    fn ctf_maps_provide_team_spawns_and_create_bots() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert!(!map.team_spawns[0].is_empty() && !map.team_spawns[1].is_empty());
        assert!(map.ctf_bases.is_some(), "CTF flag bases are missing");
        assert!(map.ctf_flag_models[0].is_some() && map.ctf_flag_models[1].is_some(), "CTF flag SMD models are missing");
        let [blue_base, red_base] = map.ctf_bases.unwrap();
        let data_scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        assert!(additive_wall_sequence(data_scripts.get("FireN04").unwrap()).is_some());
        let slv_bytes = std::fs::read(data.join("Maps/af.slv")).unwrap();
        let meta = SlvMetadata::parse(&slv_bytes).unwrap();
        let obj_text = String::from_utf8_lossy(&meta.objects);
        let ents = parse_entities(&obj_text);
        let mut cache = HashMap::new();
        let mut owned = Vec::new();
        let map_flares = parse_map_effect_flares(&ents, Some(&data_scripts), &mut cache, &mut owned, |_| Some(1));
        assert_eq!(map_flares.len(), 20, "AF should load 20 LampFlareN90 map_effect flares");
        assert!((blue_base[2] - 276.0).abs() < 0.25, "blue base should drop to stand: {blue_base:?}");
        assert!((red_base[2] - 276.0).abs() < 0.25, "red base should drop to stand: {red_base:?}");
        assert_eq!(map.ctf_flag_models[0].as_ref().unwrap().color, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(map.ctf_flag_models[1].as_ref().unwrap().color, [1.0, 0.0, 0.0, 1.0]);
        // Archaic Future flag stand top (`wreck` effector) must be opaque, not alpha-blended.
        let stand_top = map.surfaces.iter().find(|s| {
            s.bounds_min[0] <= blue_base[0] && s.bounds_max[0] >= blue_base[0]
                && s.bounds_min[1] <= blue_base[1] && s.bounds_max[1] >= blue_base[1]
                && (s.bounds_max[2] - 260.0).abs() < 0.5
        }).expect("AF blue flag stand top");
        assert!(matches!(stand_top.blend, SurfaceBlend::Opaque), "stand top blend={:?}", stand_top.blend);
        map.select_blue_team_spawn();
        let bots = [
            crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
            crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
            crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap(),
            crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Cat n=Cat").unwrap(),
            crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=0 m=Paul n=Paul").unwrap(),
        ];
        let warnings = map.spawn_bot_previews(data, &bots, true, |_| None);
        assert_eq!(map.bots.len(), 5, "{warnings:?}");
    }

    #[test]
    fn ctf_flag_visuals_match_og_rotation_carried_offset_and_dlights() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
        let bots = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap()];
        map.spawn_bot_previews(data, &bots, true, |_| None);
        map.bots[0].feet = [100.0, 200.0, 50.0];
        map.bots[0].yaw = 90.0;

        let mut ctf = crate::engine::ctf::CtfMatch::new([10.0, 20.0, 30.0], [300.0, 400.0, 30.0]);
        let home = map.ctf_flag_visuals(&ctf, 1.0);
        assert_eq!(home[0].origin, [10.0, 20.0, 30.0]);
        assert!((home[0].yaw - 230.0).abs() < 1e-4);
        assert!(home[0].visible_in_first_person);
        assert!(home[0].dlight.is_none());

        // Local player carrying Red flag: hidden in first person, emits red dlight at z+25.
        ctf.flags[1] = crate::engine::ctf::FlagState::Carried {
            actor: 0,
            deaths: 0,
            last_position: [50.0, 60.0, 70.0],
        };
        // Bot 0 (actor=1) carrying Blue flag: behind back (-10 forward, +16 Z), yaw + 45, blue dlight.
        ctf.flags[0] = crate::engine::ctf::FlagState::Carried {
            actor: 1,
            deaths: 0,
            last_position: [0.0; 3],
        };
        let carried = map.ctf_flag_visuals(&ctf, 0.5);
        assert!(carried[0].visible_in_first_person);
        assert!((carried[0].origin[0] - 100.0).abs() < 1e-4);
        assert!((carried[0].origin[1] - 190.0).abs() < 1e-4);
        assert!((carried[0].origin[2] - 66.0).abs() < 1e-4);
        assert!((carried[0].yaw - 135.0).abs() < 1e-4);
        let (b_pos, b_rad, b_col) = carried[0].dlight.unwrap();
        assert_eq!(b_pos, [100.0, 200.0, 75.0]);
        assert!((200.0..=231.0).contains(&b_rad));
        assert_eq!(b_col, [0.2, 0.2, 1.0]);

        assert!(!carried[1].visible_in_first_person);
        let (r_pos, r_rad, r_col) = carried[1].dlight.unwrap();
        assert_eq!(r_pos, [50.0, 60.0, 95.0]);
        assert!((200.0..=231.0).contains(&r_rad));
        assert_eq!(r_col, [1.0, 0.2, 0.2]);
    }
    use super::*;

    #[test]
    fn ray_intersects_only_standing_player_bounds() {
        assert_eq!(player_ray_distance([-40.0, 0.0, 32.0], [1.0, 0.0, 0.0], [0.0; 3], 100.0), Some(24.0));
        assert_eq!(player_ray_distance([-40.0, 20.0, 32.0], [1.0, 0.0, 0.0], [0.0; 3], 100.0), None);
        assert_eq!(player_ray_distance([-40.0, 0.0, 70.0], [1.0, 0.0, 0.0], [0.0; 3], 100.0), None);
        assert_eq!(player_ray_distance([-40.0, 0.0, 32.0], [1.0, 0.0, 0.0], [0.0; 3], 20.0), None);
    }

    #[test]
    fn bot_triggers_apply_cooldowns_and_respawn_damage() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
        map.spawn_bot_previews(data, &entries, false, |_| None);
        let mut bot = map.bots.pop().expect("shipped bot");
        let origin = bot.feet;
        let bounds_min = origin.map(|x| x - 100.0);
        let bounds_max = origin.map(|x| x + 100.0);
        map.teleports = vec![TeleportTrigger { bounds_min, bounds_max, dest_origin: origin,
            dest_yaw: 90.0, max_speed: Some(50.0) }];
        map.jumppads.clear();
        map.hurts.clear();
        bot.velocity = [100.0, 0.0, 0.0];
        map.step_bot_triggers(&mut bot, 0.01);
        assert!((bot.velocity[1] - 50.0).abs() < 0.001);
        assert_eq!(bot.yaw, 90.0);
        bot.velocity = [10.0, 0.0, 0.0];
        map.step_bot_triggers(&mut bot, 0.01);
        assert_eq!(bot.velocity, [10.0, 0.0, 0.0], "teleport cooldown");
        map.teleports.clear();
        map.jumppads = vec![JumpPadTrigger { bounds_min, bounds_max,
            velocity: [0.0, 0.0, 500.0], continuous_push: false }];
        map.hurts = vec![HurtTrigger { bounds_min, bounds_max, damage: 60, interval: 0.5, active: true, targetname: None, toggleable: false }];
        map.step_bot_triggers(&mut bot, 0.01);
        assert_eq!(bot.velocity, [0.0, 0.0, 500.0]);
        assert_eq!(bot.health, 40);
        assert_eq!(bot.take_voice(), Some(BotVoice::Pain(40)));
        map.step_bot_triggers(&mut bot, 0.01);
        assert_eq!(bot.health, 40, "hazard cooldown");
        assert_eq!(bot.take_voice(), None);
        map.step_bot_triggers(&mut bot, 0.5);
        assert_eq!(bot.health, 0);
        assert_eq!(bot.take_voice(), Some(BotVoice::Death));
        assert_eq!(bot.respawn_timer, BOT_RESPAWN_DELAY);
        assert_eq!(bot.deaths, 1);
        assert_eq!(bot.frags, -1);
    }

    #[test]
    fn enter_loads_first_mission_bot_previews() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let entries = [
            b"Mario t=1 s=9 m=lr300 n=Instructor c=1".as_slice(),
            b"Baster t=2 s=0 m=Fatman n=Fatman c=2".as_slice(),
        ].map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s).unwrap());
        let warnings = map.spawn_bot_previews(data, &entries, true, |_| None);
        assert_eq!(map.bots.len(), 2, "{warnings:?}; spawns: {:?}", map.bot_spawns);
        assert_eq!(map.bot_patrol_graph.len(), 551);
        assert_ne!(map.bots[0].feet, map.bots[1].feet);
        assert!(!map.bots[0].logic.is_empty());
        map.bots[0].feet = map.spawn_pos;
        let eye = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + PLAYER_EYE_HEIGHT];
        assert!(map.damage_bot_ray(eye, [1.0, 0.0, 0.0], 100.0, 100).is_some());
        assert_eq!(map.bots[0].health, 0);
        map.step_bots(map.spawn_pos, true, false, 2.0, None);
        assert_eq!(map.bots[0].health, 0, "deadline is strictly after death + 2 seconds");
        map.step_bots(map.spawn_pos, true, false, 0.01, None);
        assert_eq!(map.bots[0].health, 100);
        assert!(map.bot_spawns.iter().any(|spawn| spawn.0 == map.bots[0].feet)
            || map.team_spawns[0].iter().any(|spawn| spawn.0 == map.bots[0].feet));
        // Put both teams within unobstructed view near the real player spawn.
        let origin = map.spawn_pos;
        let eye = [origin[0], origin[1], origin[2] + PLAYER_EYE_HEIGHT];
        let second = [[48.0, 0.0], [-48.0, 0.0], [0.0, 48.0], [0.0, -48.0]]
            .into_iter().map(|d| [origin[0] + d[0], origin[1] + d[1], origin[2]])
            .find(|p| {
                let delta = [p[0] - origin[0], p[1] - origin[1], 0.0];
                !map.box_solid(*p, PLAYER_RADIUS, PLAYER_HEIGHT)
                    && map.trace_ray(eye, [delta[0] / 48.0, delta[1] / 48.0, 0.0], 48.0).is_none()
            }).expect("open position near player spawn");
        map.bots[0].feet = origin;
        map.bots[1].feet = second;
        map.bots[0].fire_cooldown = 0.0;
        map.bots[1].fire_cooldown = 0.0;
        let result = map.step_bots(origin, true, false, 0.01, None);
        assert_eq!(result.shots.len(), 2, "both attacks, including bot-on-bot fire, emit a sound event");
        assert!(result.shots.iter().all(|&(pos, _)| pos[2].is_finite()));
        let quiet = map.step_bots(origin, true, false, 0.01, None);
        assert!(quiet.shots.is_empty(), "cooldown must not repeat sound events");
        map.bots[0].owned_weapons[5] = true;
        map.bots[0].ammo[5] = 3;
        assert_eq!(map.bots[0].select_combat_weapon(400.0), 5);
        assert_eq!(map.bots[0].select_combat_weapon(100.0), 0, "avoid rocket launcher at point-blank");
        let damage: i32 = result.player_damage.iter().map(|(_, damage)| damage).sum();
        assert!(damage > 0, "enemy bot should attack the player");
        assert!(map.bots[1].health < 100, "friendly bot should attack the enemy");
        assert!(matches!(map.bots[1].take_voice(), Some(BotVoice::Pain(_))));
        map.bots[0].feet = origin;
        map.bots[1].feet = second;
        map.bots[0].fire_cooldown = 0.0;
        map.bots[1].fire_cooldown = 0.0;
        let impossible_damage: i32 = map.step_bots(origin, true, true, 0.01, None).player_damage.iter().map(|(_, damage)| damage).sum();
        assert_eq!(impossible_damage, damage * 3 / 2);
        map.bots[0].feet = origin;
        map.bots[1].feet = second;
        map.bots[0].fire_cooldown = 0.0;
        map.bots[1].health = 1;
        let deaths = map.bots[1].deaths;
        let frags = map.bots[0].frags;
        map.step_bots(origin, true, false, 0.01, None);
        assert_eq!(map.bots[1].deaths, deaths + 1);
        assert_eq!(map.bots[0].frags, frags + 1);
        assert_eq!(map.bots[1].take_voice(), Some(BotVoice::Death));
        map.bots[1].health = 100;
        map.bots[1].pain_voice_cooldown = 0.0;
        let before = map.bots[1].health;
        let center = [map.bots[1].feet[0], map.bots[1].feet[1], map.bots[1].feet[2] + PLAYER_HEIGHT * 0.5];
        map.damage_bots_splash(center, 100.0, 10);
        assert_eq!(map.bots[1].health, before - 10);
        assert!(matches!(map.bots[1].take_voice(), Some(BotVoice::Pain(_))));

        // Sonic (8) shares HyperBlaster cell ammo (slot 6) and requires >= 100.
        map.bots[0].owned_weapons[8] = true;
        map.bots[0].ammo[6] = 50;
        assert_ne!(map.bots[0].select_combat_weapon(1200.0), 8);
        map.bots[0].ammo[6] = 100;
        assert_eq!(map.bots[0].select_combat_weapon(1200.0), 8);
    }

    #[test]
    fn tactical_hit_location_and_bleed_rules_match_og() {
        assert_eq!(tactical_hit_location_and_multiplier(10.0, 0.0, PLAYER_EYE_HEIGHT), (2, 0.5));
        assert_eq!(tactical_hit_location_and_multiplier(40.0, 0.0, PLAYER_EYE_HEIGHT), (0, 1.0));
        assert_eq!(tactical_hit_location_and_multiplier(60.0, 0.0, PLAYER_EYE_HEIGHT), (3, 1.4));

        let mut rules = WeaponRulesOverrides::default();
        rules.tactical_mode = true;
        assert_eq!(tactical_bleed_dps(&[20, 0, 0, 0], &rules), 0.0);
        let dps = tactical_bleed_dps(&[40, 0, 0, 0], &rules);
        assert!((dps - 1.4).abs() < 1e-4);

        let scr = b".ModGame 'Tactical'\n(\ntct_critical_piersing = 20\ntct_piersing_damage = 1\ntct_piersing_factor = 0.02\ntct_drop_of_blood = 0.1\n)\n";
        let parsed = parse_weapon_rules_from_script(scr, "Tactical");
        assert!(parsed.tactical_mode);
        assert!((parsed.tct_critical_piersing - 20.0).abs() < 1e-4);
        assert!((parsed.tct_piersing_factor - 0.02).abs() < 1e-4);

        assert!((tactical_jump_speed(270.0, 20, &rules) - 270.0).abs() < 1e-4);
        assert!((tactical_jump_speed(270.0, 65, &rules) - 195.0).abs() < 1e-4);
        assert!((tactical_jump_speed(270.0, 120, &rules) - 120.0).abs() < 1e-4);
        assert_ne!(viewmodel_bob_angles(0.5, 200.0, true, 0), [0.0; 3]);
    }

    #[test]
    fn armor_absorption_and_bot_rocket_jump_match_og() {
        // Arcade armor: absorbs 0.7x damage, consumes (0.7*dmg - 2.0).
        let mut armor = 50;
        let absorbed = apply_armor_absorption(20, &mut armor, false, 0);
        assert_eq!(absorbed, 14);
        assert_eq!(armor, 38);

        // Tactical torso (loc=0): absorbs 0.75 + armor*0.0005, consumes 0.25*dmg - 1.0.
        let mut armor_tct = 100;
        let abs_torso = apply_armor_absorption(40, &mut armor_tct, true, 0);
        assert_eq!(abs_torso, 32); // 40 * 0.80 = 32
        assert_eq!(armor_tct, 91); // 100 - (10 - 1) = 91

        // Tactical head/limbs (loc=3): absorbs 0.15x, consumes 0.1*dmg - 0.5.
        let mut armor_head = 100;
        let abs_head = apply_armor_absorption(40, &mut armor_head, true, 3);
        assert_eq!(abs_head, 6);
        assert_eq!(armor_head, 96);

        // Bot rocket jump conditions (CheckBotCanRocketJump 0x100e1a30).
        let mut bot = BotActor {
            roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300 s=5").unwrap(),
            logic: Vec::new(),
            feet: [0.0; 3],
            yaw: 0.0,
            health: 80,
            armor: 50,
            owned_weapons: [true, false, false, false, false, true, false, false, false],
            ammo: [999, 0, 0, 0, 0, 4, 0, 0, 0],
            frags: 0,
            deaths: 0,
            respawn_timer: 0.0,
            velocity: [0.0; 3],
            on_ground: true,
            fire_cooldown: 0.0,
            fire_animation_remaining: 0.0,
            active_weapon: 5,
            crouching: false,
            pain_animation_remaining: 0.0,
            death_variant: 0,
            pending_voice: None,
            gibbed_now: false,
            gibbed: false,
            drop_weapon_pending: false,
            water_level: 0,
            air_timer: 20.0,
            drown_tick_timer: 0.0,
            underwater_sound_timer: 0.0,
            step_sound_cooldown: 0.0,
            bob_cycle: 0.0,
            pain_voice_cooldown: 0.0,
            patrol_index: 0,
            stuck_time: 0.0,
            patrol_target: None,
            patrol_previous: None,
            strafe_side: false,
            strafe_timer: 0.0,
            teleport_cooldown: 0.0,
            jumppad_cooldown: 0.0,
            hurt_cooldown: 0.0,
            respawn_button_state: 0,
            hit_location_damage: [0; 4],
            hit_location_bleed: [0; 4],
            bleed_drop_timer: 0.0,
            bleed_accum: 0.0,
            patrol_turn: 0,
            boomer_timer: 0.0,
            protector_timer: 0.0,
            protector_regen_timer: 0.0,
            fatality_timer: 0.0,
            medipacks: 0,
        };
        let mut rules = WeaponRulesOverrides::default();
        rules.tct_self_radius_damage_factor = 0.5;
        assert!(bot.can_rocket_jump(5, &rules));
        assert!(!bot.can_rocket_jump(4, &rules));
        rules.tactical_mode = true;
        assert!(!bot.can_rocket_jump(5, &rules));
        rules.tactical_mode = false;
        bot.health = 39;
        assert!(!bot.can_rocket_jump(5, &rules));
    }

    #[test]
    fn respawns_rotate_avoid_occupants_and_respect_teams() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let point = |x| ([x, 0.0, 0.0], x);
        map.bot_spawns = vec![point(0.0), point(100.0), point(200.0)];
        map.team_spawns = [vec![point(300.0), point(400.0)], vec![point(500.0), point(600.0)]];
        assert_eq!(map.choose_spawn(false, Some(b"2"), &[]), point(0.0));
        assert_eq!(map.choose_spawn(false, None, &[[100.0, 0.0, 0.0]]), point(200.0));
        assert_eq!(map.choose_spawn(false, None, &[]), point(0.0));
        assert_eq!(map.choose_spawn(true, Some(b"1"), &[]), point(300.0));
        assert_eq!(map.choose_spawn(true, Some(b"1"), &[]), point(400.0));
        assert_eq!(map.choose_spawn(true, Some(b"2"), &[[500.0, 0.0, 0.0]]), point(600.0));
        assert_eq!(map.choose_spawn(true, Some(b"2"), &[[500.0, 0.0, 0.0], [600.0, 0.0, 0.0]]), point(500.0));
    }

    #[test]
    fn worldspawn_gravity_uses_map_value_and_default() {
        let text = r#"{ "classname" "trigger_gravity" "sv_gravity" "12" }
                      { "SV_GRAVITY" "170" "classname" "WorldSpawn" }"#;
        assert_eq!(worldspawn_gravity(&parse_entities(text)), 170.0);
        assert_eq!(worldspawn_gravity(&parse_entities(r#"{ "classname" "worldspawn" }"#)), 800.0);
        assert_eq!(worldspawn_gravity(&parse_entities(r#"{ "classname" "worldspawn" "sv_gravity" "NaN" }"#)), 800.0);
    }

    #[test]
    fn movement_friction_and_acceleration_preserve_strafe_momentum() {
        let settings = MovementSettings::from_worldspawn(&[]);
        let mut velocity = [320.0, 0.0, 0.0];
        apply_ground_friction(&mut velocity, [0.0, 0.0, 1.0], settings, 0.1);
        assert!((velocity[0] - 128.0).abs() < 0.001);
        accelerate_horizontal(&mut velocity, [0.0, 1.0], 320.0, 2.0, 0.1);
        assert!((velocity[1] - 64.0).abs() < 0.001);
        let mut airborne = [320.0, 0.0, 0.0];
        accelerate_horizontal(&mut airborne, [0.0, 1.0], 320.0, 2.0, 0.1);
        assert!(airborne[0].hypot(airborne[1]) > 320.0);
        accelerate_horizontal(&mut airborne, [1.0, 0.0], 320.0, 2.0, 0.1);
        assert_eq!(airborne[0], 320.0);
    }

    #[test]
    fn ground_friction_scales_slope_tangent_but_preserves_normal_velocity() {
        let settings = MovementSettings::from_worldspawn(&[]);
        let normal = [-0.6, 0.0, 0.8];
        let mut velocity = [68.0, 0.0, 76.0]; // tangent [80, 0, 60] plus 20 along normal
        let total_speed = (68.0_f32.powi(2) + 76.0_f32.powi(2)).sqrt();
        let expected_tangent = 100.0 - total_speed * 0.1 * settings.friction;
        apply_ground_friction(&mut velocity, normal, settings, 0.1);
        let along_normal = velocity[0] * normal[0] + velocity[2] * normal[2];
        assert!((along_normal - 20.0).abs() < 0.001, "{velocity:?}");
        assert!((velocity[0] - (-12.0 + expected_tangent * 0.8)).abs() < 0.001);
        assert!((velocity[2] - (16.0 + expected_tangent * 0.6)).abs() < 0.001);
        let mut slow = [-11.6, 0.0, 16.3];
        apply_ground_friction(&mut slow, normal, settings, 0.1);
        assert!((slow[0] + 12.0).abs() < 0.001 && (slow[2] - 16.0).abs() < 0.001);
    }

    #[test]
    fn medipack_tactical_healing_and_buhhh_kick_match_og() {
        let scr = b".ModGame 'Tactical'\n(\ntct_buhhh_kick_factor = 0.5\ntct_medipack_power = 100\ntct_medipack_piersing_factor = 0.1\ntct_medipack_damage_factor = 0.2\n)\n";
        let rules = parse_weapon_rules_from_script(scr, "Tactical");
        assert!((rules.tct_buhhh_kick_factor - 0.5).abs() < 1e-4);

        let mut health = 60;
        let mut organ_dmg = [0, 0, 50, 0];
        let mut organ_bleed = [30, 0, 20, 0];
        apply_medipack_tactical_healing(&mut health, 100, &mut organ_dmg, &mut organ_bleed, &rules);
        // 50 bleed * 0.1 = 5 power -> clears all bleed, 95 power left -> 47.5 HP (capped to 100) + rest heals leg damage.
        assert_eq!(organ_bleed, [0, 0, 0, 0]);
        assert_eq!(health, 100);
        assert_eq!(organ_dmg[2], 0);
    }

    #[test]
    fn worldspawn_movement_settings_override_defaults_case_insensitively() {
        let entities = parse_entities(r#"{ "classname" "worldspawn" "pl_AirAccelerate" "4" "pl_maxairspeed" "100" }"#);
        let settings = MovementSettings::from_worldspawn(&entities);
        assert_eq!(settings.air_acceleration, 4.0);
        assert_eq!(settings.max_air_speed, 100.0);
        assert_eq!(settings.jump_speed, 300.0);
    }

    #[test]
    fn tactical_organ_state_bits_and_sonic_prepare_cvar_match_og() {
        // Torso=20 (lvl 1), Arms=55 (lvl 2 + bleed), Legs=10 (lvl 0 + bleed), Head=0 (lvl 0), auto_heal=true.
        let bits = tactical_organ_state_bits([20, 55, 10, 0], [5, 25, 21, 0], 20.0, true);
        assert_eq!(bits & 0x7, 1);
        assert_eq!((bits >> 3) & 0x7, 2 | 4);
        assert_eq!((bits >> 6) & 0x7, 4);
        assert_eq!((bits >> 9) & 0x7, 0);
        assert_ne!(bits & 0x4000, 0);

        let scr = b".ModGame 'Tactical'\n(\nw_sonicpreparebuhhhtime = 0.7\n)\n";
        let rules = parse_weapon_rules_from_script(scr, "Tactical");
        assert!((rules.sonic_prepare_buhhh_time - 0.7).abs() < 1e-4);
    }

    #[test]
    fn sonic_shockwave_impulse_matches_og() {
        let scr = b".ModGame 'Tactical'\n(\nw_sonicmaxquakeamplitude = 350\nw_sonicquakewavelength = 128\nw_sonicquake_h_waveamplitude = 0.5\nw_sonicmaxwindspeed = 800\n)\n";
        let rules = parse_weapon_rules_from_script(scr, "Tactical");
        assert_eq!(rules.sonic_max_quake_amplitude, 350.0);
        assert_eq!(rules.sonic_quake_wavelength, 128.0);
        assert!((rules.sonic_quake_h_wave_amplitude - 0.5).abs() < 1e-4);
        assert_eq!(rules.sonic_max_wind_speed, 800.0);

        let mut bot = BotActor {
            roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300 s=5").unwrap(),
            logic: Vec::new(),
            feet: [32.0, 0.0, 0.0],
            yaw: 0.0,
            health: 80,
            armor: 50,
            owned_weapons: [true; 9],
            ammo: [999; 9],
            frags: 0,
            deaths: 0,
            respawn_timer: 0.0,
            velocity: [0.0; 3],
            on_ground: true,
            fire_cooldown: 0.0,
            fire_animation_remaining: 0.0,
            active_weapon: 0,
            crouching: false,
            pain_animation_remaining: 0.0,
            death_variant: 0,
            pending_voice: None,
            gibbed_now: false,
            gibbed: false,
            drop_weapon_pending: false,
            water_level: 0,
            air_timer: 20.0,
            drown_tick_timer: 0.0,
            underwater_sound_timer: 0.0,
            step_sound_cooldown: 0.0,
            bob_cycle: 0.0,
            pain_voice_cooldown: 0.0,
            patrol_index: 0,
            stuck_time: 0.0,
            patrol_target: None,
            patrol_previous: None,
            strafe_side: false,
            strafe_timer: 0.0,
            teleport_cooldown: 0.0,
            jumppad_cooldown: 0.0,
            hurt_cooldown: 0.0,
            respawn_button_state: 0,
            hit_location_damage: [0; 4],
            hit_location_bleed: [0; 4],
            bleed_drop_timer: 0.0,
            bleed_accum: 0.0,
            patrol_turn: 0,
            boomer_timer: 0.0,
            protector_timer: 0.0,
            protector_regen_timer: 0.0,
            fatality_timer: 0.0,
            medipacks: 0,
        };
        apply_sonic_cloud_impulse_to_bots(
            std::slice::from_mut(&mut bot),
            [0.0, 0.0, PLAYER_HEIGHT * 0.5],
            150.0,
            &rules,
            0.1,
        );
        assert!(bot.velocity[2] > 0.0);
    }

    #[test]
    fn directional_damage_kick_matches_og() {
        // Unknown attacker -> negative pitch kick, zero roll.
        let (p0, r0) = compute_directional_damage_kick(80, 10, None, [0.0; 3], 0.0, 0.0);
        assert_eq!((p0, r0), (-5.0, 0.0));

        // Attacker directly ahead (cam_yaw=0 -> forward is +Y) -> negative pitch kick.
        let (p1, r1) = compute_directional_damage_kick(20, 8, Some([0.0, 100.0, 0.0]), [0.0; 3], 0.0, 0.0);
        assert!((p1 + 8.0).abs() < 1e-4);
        assert!(r1.abs() < 1e-4);
    }

    #[test]
    fn shipped_worldspawn_gravity_values() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let maps = Path::new(&dir).join("Maps");
        for (name, expected) in [("leonova", 170.0), ("enter", 800.0)] {
            let path = find_map_file_ci(&maps, name).unwrap();
            let metadata = SlvMetadata::parse(&std::fs::read(path).unwrap()).unwrap();
            let text = String::from_utf8_lossy(&metadata.objects);
            assert_eq!(worldspawn_gravity(&parse_entities(&text)), expected);
        }
    }

    #[test]
    fn airborne_acceleration_and_gravity_are_applied_to_player() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let mut feet = map.spawn_pos;
        let mut velocity = [320.0, 0.0, 0.0];
        let mut grounded = true;
        map.step_player(&mut feet, &mut velocity, &mut grounded,
                        [0.0, 1.0], true, false, 0.0, 0.01);
        assert!(!grounded);
        assert!((velocity[2] - 292.0).abs() < 0.001);
        assert!((velocity[1] - 6.4).abs() < 0.001);
    }

    #[test]
    fn shipped_enter_world_brush_trace_runs_at_spawn() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let start = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 8.0];
        let end = [start[0], start[1], start[2] - 256.0];
        let hit = map.collision.trace_world_brushes(start, end,
            [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0], [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0],
            map.first_node, CONTENTS_SOLID_MASK).unwrap();
        assert!(hit.fraction >= 0.0 && hit.fraction < 1.0, "{hit:?}");
        assert!(hit.normal[2] >= 0.7, "{hit:?}");
        let combined = map.trace_player_box(start, end, &[]).unwrap();
        assert!(combined.fraction <= hit.fraction, "{combined:?}");
        assert!(combined.normal.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn hyperblaster_swept_box_hits_enter_floor_before_its_center() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let start = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 48.0];
        let end = [start[0], start[1], start[2] - 256.0];
        let point = map.trace_world_box(start, end, [0.0; 3], [0.0; 3]).unwrap();
        let blaster = map.trace_world_box(start, end, [-4.0; 3], [4.0; 3]).unwrap();
        assert!(!blaster.start_solid, "{blaster:?}");
        assert!(blaster.fraction < point.fraction && point.fraction < 1.0, "{blaster:?} {point:?}");
        assert!(((point.fraction - blaster.fraction) * 256.0 - 4.0).abs() < 0.1);
    }

    #[test]
    fn parses_info_player_start_from_sobjects() {
        let objects = br#"
        {
            "classname" "worldspawn"
            "message" "Entering to Trial"
        }
        {
            "classname" "info_player_deathmatch"
            "origin" "100 200 300"
            "angle" "90"
        }
        {
            "classname" "info_player_start"
            "origin" "-128.5 64 256.25"
            "angle" "180"
        }
        "#;
        let (pos, angle) = parse_spawn_point(objects).expect("spawn point");
        assert_eq!(pos, [-128.5, 64.0, 256.25]);
        assert_eq!(angle, 180.0);
    }

    #[test]
    fn finds_shipped_enter_map_case_insensitively() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() {
            return;
        }
        let found = find_map_file_ci(&data, "Enter").expect("enter.SLV");
        assert!(found.is_file());
    }

    #[test]
    fn enter_slv_spawn_lands_on_solid_floor_and_does_not_fall_through() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() {
            return;
        }
        let map = load_slv_map("Enter", &data, data.parent(), |_| None).expect("load enter.SLV");
        let mut feet = map.spawn_pos;
        let mut vel = [0.0f32; 3];
        let mut on_ground = false;
        // Simulate 2 seconds of gravity (120 frames at 60 Hz)
        for _ in 0..120 {
            map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
        }
        assert!(on_ground, "player should land on solid floor, feet={feet:?}");
        assert!(feet[2] >= -4.0 && feet[2] <= 40.0, "unexpected floor height feet={feet:?}");
    }

    #[test]
    fn enter_stationary_player_remains_at_rest_after_landing() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
        for dt in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0] {
            let mut feet = map.spawn_pos;
            let mut velocity = [0.0; 3];
            let mut grounded = false;
            for _ in 0..600 {
                map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, dt);
            }
            let start = feet;
            for frame in 0..300 {
                map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, dt);
                assert!((feet[2] - start[2]).abs() < 0.001,
                    "dt={dt} frame={frame} start={start:?} feet={feet:?} velocity={velocity:?} grounded={grounded}");
            }
        }
    }

    #[test]
    fn enter_live_swept_movement_walks_and_stays_grounded() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
        let mut feet = map.spawn_pos;
        let mut velocity = [0.0; 3];
        let mut grounded = false;
        for _ in 0..120 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
        }
        assert!(grounded, "{feet:?}");
        let start = feet;
        for _ in 0..12 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [1.0, 0.0], false, false, 0.0, 1.0 / 60.0);
        }
        assert!(feet.iter().all(|v| v.is_finite()));
        assert!((feet[0] - start[0]).abs() > 0.1, "start={start:?}, end={feet:?}");
        assert!(grounded, "start={start:?}, end={feet:?}");
    }

    #[test]
    fn enter_held_jump_repeats_after_landing_and_stops_on_release() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
        let mut feet = map.spawn_pos;
        let mut velocity = [0.0; 3];
        let mut grounded = false;
        for _ in 0..120 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
        }
        assert!(grounded);
        let mut jumps = 0;
        for _ in 0..360 {
            let was_grounded = grounded;
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], true, false, 0.0, 1.0 / 60.0);
            if was_grounded && !grounded && velocity[2] > 0.0 { jumps += 1; }
        }
        assert!(jumps >= 2, "held jump should repeat, got {jumps}");
        for _ in 0..180 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
        }
        assert!(grounded, "released jump should leave player grounded");
    }

    #[test]
    fn skips_nodraw_clgauge_and_resolves_scripted_textures() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.is_dir() {
            return;
        }
        let scripts = EffectorScriptIndex::scan_directory(&data).unwrap();
        assert!(classify_material(b"T00/CLGAUGE", SURF_NODRAW, Some(&scripts)).is_none());
        assert!(classify_material(b"T00/CLIP", 0x200010, Some(&scripts)).is_none());
        assert!(classify_material(b"T00/TRIGGER", 0, Some(&scripts)).is_none());
        let (tex, _) = classify_material(b"FireCtfBlueN01", 0x200000, Some(&scripts)).expect("FireCtfBlueN01");
        assert_eq!(tex, b"test/bluegradient1");
    }

    #[test]
    fn masked_and_flare_materials_keep_their_wall_rendering_modes() {
        let mut scripts = EffectorScriptIndex::default();
        scripts.add_script_bytes(br#"
            .Effector 'grate' (
              ShineMap ( TransHole LMRes = 16 LFType = alpha LFPerPixel )
              Params ( )
              Layer '0' ( Map = test/grate Blend 'ONE ZERO' AlphaFunc = GE128 DepthMask RgbGen = identity )
              Layer '1' ( Map = $lightmap RgbGen = identity Blend 'DST_COLOR ZERO' DepthFunc = equal )
            )
            .Effector 'lamp' (
              ShineMap ( SurfLight = 100 ) Params ( )
              Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 )
              Layer '0' ( Map = $lightmap )
              Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )
            )
        "#).unwrap();
        assert_eq!(classify_material(b"grate", 0, Some(&scripts)),
            Some((b"test/grate".to_vec(), SurfaceBlend::Cutout)));
        assert_eq!(classify_material(b"lamp", 0, Some(&scripts)),
            Some((b"probe/light_001".to_vec(), SurfaceBlend::Opaque)));
    }

    #[test]
    fn fixed_corona_preview_is_bounded_and_requires_the_expected_effect() {
        let mut scripts = EffectorScriptIndex::default();
        scripts.add_script_bytes(br#"
          .Effector 'LensFlareN06' (
            ClientEffect 'PolyBlend' ( Trace Scale = -1.5 Orients (0) )
            Layer '0' ( Map = lens/6 Blend 'ONE ONE' )
          )
          .Effector 'lamp' (
            ShineMap ( SurfLight = 100 ) Params ( )
            Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 )
            Layer '0' ( Map = $lightmap )
            Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )
          )
        "#).unwrap();
        let lamp = scripts.get("lamp").unwrap();
        assert_eq!(fixed_corona_color(lamp, &scripts), Some([0.2, 0.2, 1.0]));
        assert_eq!(fixed_corona_color(lamp, &EffectorScriptIndex::default()), None);
        let mut invalid = lamp.to_vec();
        let i = invalid.iter().position(|t| t == ".2").unwrap();
        invalid[i] = "2".into();
        assert_eq!(fixed_corona_color(&invalid, &scripts), None);
        assert!(corona_geometry(&[]).is_none());
    }

    #[test]
    fn shipped_blue_corona_is_recognized_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
        assert_eq!(fixed_corona_color(scripts.get("flare22").unwrap(), &scripts), Some([0.2, 0.2, 1.0]));
        let texture = crate::renderer::formats::resource::load_named_texture_source(
            &Path::new(&data).join("Textures"), b"lens/6", 32 * 1024 * 1024, 8 * 1024 * 1024,
        ).unwrap();
        assert!(texture.width > 0 && texture.height > 0);
    }

    #[test]
    fn flare_parser_supports_offset_identity_lightstyle_and_emit_type() {
        let mut scripts = EffectorScriptIndex::default();
        scripts.add_script_bytes(br#"
            .Effector 'LensFlareN06' (
              ClientEffect PolyBlend ( Layer '0' ( Map = lens/6 ) )
            )
            .Effector 'lamp_ext' (
              ShineMap ( SurfLight = 100 ) Params ( )
              Flare ( Flare = lensflaren06 RgbStyle 'Identity' ColorScale = 0.5 Offset = 4.5 EmitType = Point )
            )
            .Effector 'lamp_style' (
              ShineMap ( SurfLight = 100 ) Params ( )
              Flare ( Flare = lensflaren06 RgbStyle 'LightStyle' 33 ColorScale = 0.75 )
            )
        "#).unwrap();
        let ext = parse_surface_flare(scripts.get("lamp_ext").unwrap(), &scripts).unwrap();
        assert_eq!(ext.color, [0.5, 0.5, 0.5]);
        assert_eq!(ext.offset, 4.5);
        assert!(ext.emit_point);
        assert_eq!(ext.light_style, None);

        let styled = parse_surface_flare(scripts.get("lamp_style").unwrap(), &scripts).unwrap();
        assert_eq!(styled.color, [0.75, 0.75, 0.75]);
        assert_eq!(styled.offset, 0.0);
        assert!(!styled.emit_point);
        assert_eq!(styled.light_style, Some(33));
    }

    #[test]
    fn enter_corona_n01_and_lighting_n10_n11_scripts_parse_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();

        let n05 = parse_surface_flare(scripts.get("LampFlareN05").unwrap(), &scripts).unwrap();
        assert_eq!(n05.texture, b"lens/14");
        assert_eq!(n05.scale, -1.0);
        assert_eq!(n05.color, [0.0, 0.0, 2.0]);

        let cor = parse_surface_flare(scripts.get("CorLamp").unwrap(), &scripts).unwrap();
        assert_eq!(cor.texture, b"lens/6");
        assert_eq!(cor.scale, -1.5);
        assert!((cor.color[2] - 1.0).abs() < 1e-6);

        let n10 = lighting_n10_layers(scripts.get("LightingN10").unwrap()).unwrap();
        assert_eq!(n10.len(), 4);
        assert_eq!(n10[0].rotate_deg_per_sec, 10.0);
        assert_eq!(n10[3].alpha, 0.4);

        let (tex, tint, wave, overlay) = lighting_n11_script(scripts.get("LightingN11").unwrap()).unwrap();
        assert_eq!(tex, b"t50/wyell01");
        assert_eq!(tint, [0.8, 0.9, 0.1, 1.0]);
        assert_eq!(wave.amp, 2.0);
        assert_eq!(overlay.name, b"t98/lasr02g5");
        assert_eq!(overlay.scale, [-1.0, -1.0]);

        for n in ["LightingN12", "LightingN13", "LightingN16"] {
            assert!(lighting_n11_script(scripts.get(n).unwrap()).is_some(), "{n}");
        }
        let n22 = lighting_n10_layers(scripts.get("LightingN22").unwrap()).unwrap();
        assert_eq!(n22.len(), 1);
        assert!(n22[0].turbulence);
        assert!(red_ctf_script(scripts.get("FireCtfRedN01").unwrap()));
        assert_eq!(
            single_layer_additive_tcmod(scripts.get("LightingN14").unwrap()),
            Some((b"t98/lasr04g4".to_vec(), [0.5, 0.5], 1000.0)),
        );
        assert_eq!(
            single_layer_additive_tcmod(scripts.get("LightingN15").unwrap()),
            Some((b"t98/lasr04g4".to_vec(), [0.5, 0.5], -1000.0)),
        );
    }

    #[test]
    fn breakable_light_toggles_targeted_lightstyle_on_destruction() {
        let entities = parse_entities(
            "{ \"classname\" \"light\" \"targetname\" \"lamp_a\" \"style\" \"32\" \"spawnflags\" \"0\" }\n\
             { \"classname\" \"func_breakable\" \"model\" \"*1\" \"inithealth\" \"25\" \"target\" \"lamp_a\" }\n"
        );
        let submodels = vec![
            crate::renderer::formats::slv::Submodel { bounds_min: [-512.0; 3], bounds_max: [512.0; 3], origin: [0.0; 3], radius: 512.0, source_words: [0; 3] },
            crate::renderer::formats::slv::Submodel { bounds_min: [32.0, -8.0, 0.0], bounds_max: [48.0, 8.0, 16.0], origin: [0.0; 3], radius: 16.0, source_words: [0; 3] },
        ];
        let light_styles = parse_light_styles(&entities);
        let breakables = parse_breakables(&entities, &submodels);
        assert_eq!(light_styles.len(), 1);
        assert!(light_styles[0].on);
        assert_eq!(breakables.len(), 1);

        let mut map = LoadedMap {
            name: "test".into(),
            gravity: 800.0,
            movement: MovementSettings::from_worldspawn(&entities),
            surfaces: Vec::new(),
            sky: None,
            owned_textures: Vec::new(),
            purple_fire: None,
            blue_fire: None,
            red_fire: None,
            spark_procedures: std::cell::RefCell::new(Vec::new()),
            water_procedures: std::cell::RefCell::new(Vec::new()),
            lava: None,
            collision: CollisionData {
                planes: Vec::new(),
                brush_sides: Vec::new(),
                brushes: Vec::new(),
                leaf_brushes: Vec::new(),
                leaves: Vec::new(),
                nodes: Vec::new(),
            },
            patch_collision: Vec::new(),
            first_node: 0,
            spawn_pos: [0.0; 3],
            spawn_yaw: 0.0,
            bot_spawns: Vec::new(),
            team_spawns: [Vec::new(), Vec::new()],
            spawn_cursors: std::array::from_fn(|_| std::cell::Cell::new(0)),
            ctf_bases: None,
            dom_points: Vec::new(),
            dom_scores: [0, 0],
            bot_patrol_graph: Vec::new(),
            surface_count: 0,
            triangle_count: 0,
            jumppads: Vec::new(),
            teleports: Vec::new(),
            teleporter_sprays: std::cell::RefCell::new(Vec::new()),
            teleporter_effect_texture: 0,
            particle_sprays: std::cell::RefCell::new(Vec::new()),
            poly_blends: Vec::new(),
            sky_planets: Vec::new(),
            sun_dir: [0.441835, 0.56807, 0.694313],
            sun_flare: Vec::new(),
            sky_texture_infos: Vec::new(),
            world_detail: 1,
            impact_anims: ImpactAnimSet::default(),
            map_effect_flares: Vec::new(),
            break_spray: None,
            break_flashes: std::cell::RefCell::new(Vec::new()),
            break_seed: std::cell::Cell::new(1),
            last_break_sound: None,
            target_speakers: Vec::new(),
            surface_materials: Vec::new(),
            powerup_respawned: false,
            hurts: Vec::new(),
            gravity_triggers: Vec::new(),
            gravity_controls: Vec::new(),
            lifts: Vec::new(),
            rotators: Vec::new(),
            rotator_time: 0.0,
            rotator_triggers: Vec::new(),
            effect_triggers: Vec::new(),
            trigger_relays: Vec::new(),
            pending_triggers: Vec::new(),
            rotator_damage_cooldown: 0.0,
            rotator_one_shots: Vec::new(),
            area_portals: AreaPortalGraph::default(),
            locked_pvs_pos: std::cell::Cell::new(None),
            sonic_preshot_start: std::cell::Cell::new(None),
            light_styles,
            base_lightmaps: Vec::new(),
            lightmap_ids: Vec::new(),
            no_mipmaps_textures: Vec::new(),
            style_atlases: None,
            lightmap_style_refs: Vec::new(),
            lightmaps_dirty: std::cell::Cell::new(false),
            last_light_styles_opt: std::cell::Cell::new(true),
            breakables,
            debris_model: None,
            gib_models: Vec::new(),
            cartridge_model: None,
            grenade_model: None,
            rocket_model: None,
            debris_fragments: std::cell::RefCell::new(Vec::new()),
            pending_brass_sounds: std::cell::RefCell::new(Vec::new()),
            world_effects: std::cell::RefCell::new(Vec::new()),
            curved_effects: std::cell::RefCell::new(Vec::new()),
            screen_blood_until: std::cell::Cell::new(0.0),
            smoke_trail_texture: 0,
            dlight_spot_texture: 0,
            smoke_puffs: std::cell::RefCell::new(Vec::new()),
            last_flare_time: std::cell::Cell::new(0.0),
            pickup_models: Vec::new(),
            torch_model: None,
            torches: Vec::new(),
            trees: Vec::new(),
            pickups: Vec::new(),
            ctf_flag_models: [None, None],
            dom_mark_models: [None, None, None],
            hand_models: Default::default(),
            local_player_model: None,
            bot_models: Vec::new(),
            bots: Vec::new(),
            visibility: None,
            light_grid: None,
            surface_marks: std::cell::RefCell::new(Vec::new()),
            last_time: std::cell::Cell::new(0.0),
        };

        let (hit1, broke1) = map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 10).unwrap();
        assert!((hit1[0] - 32.0).abs() < 1e-4);
        assert!(!broke1);
        assert!(map.light_styles[0].on);

        let (_hit2, broke2) = map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 20).unwrap();
        assert!(broke2);
        assert!(map.breakables[0].broken);
        assert!(!map.light_styles[0].on);
        assert!(map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 20).is_none());
    }

    #[test]
    fn shipped_lightflows_use_the_low_opacity_preview_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
        for (name, texture, top) in [
            ("flown01", b"t22/fire01v0".as_slice(), 25),
            ("lightflown01", b"t10/watr02c4".as_slice(), 25),
            ("lightflown02", b"t10/watr02cf".as_slice(), 25),
            ("lightflown03", b"t10/watr02c8".as_slice(), 25),
            ("lightflown04", b"t22/fire02r0".as_slice(), 30),
            ("lightflown05", b"t09/lite11e0".as_slice(), 30),
        ] {
            assert_eq!(classify_material(name.as_bytes(), 0, Some(&scripts)),
                Some((texture.to_vec(), SurfaceBlend::VertDecay(VertDecay { top, bottom: 0, height: 1 }))));
        }
    }

    #[test]
    fn lightflow_preview_rejects_unmodeled_decay_and_layers() {
        let script = "ShineMap ( NoLightmap ) Params ( NoSpots Cull = None ) \
            Layer '0' ( Map = t10/watr02cf Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' \
            AlphaGen 'VertDecay' (0.1 0 1) )";
        let tokenize = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        assert_eq!(lightflow_wall_preview(&tokenize(script)), Some((b"t10/watr02cf".to_vec(),
            VertDecay { top: 25, bottom: 0, height: 1 })));
        assert!(lightflow_wall_preview(&tokenize(&script.replace("NoSpots ", ""))).is_some());
        assert!(lightflow_wall_preview(&tokenize(&script.replace("0.1 0 1", "0.1 0 0"))).is_none());
        assert!(lightflow_wall_preview(&tokenize(&script.replace("Cull = None", "Cull = Front"))).is_none());
        assert!(lightflow_wall_preview(&tokenize(&format!("{script} Layer '1' ( Map = t00/x )"))).is_none());
    }

    #[test]
    fn vert_decay_fades_from_batch_maximum_to_bottom_alpha() {
        let decay = VertDecay { top: 200, bottom: 20, height: 10 };
        assert_eq!(vert_decay_alpha(decay, 100.0, 100.0), Some(200));
        assert_eq!(vert_decay_alpha(decay, 100.0, 95.0), Some(110));
        assert_eq!(vert_decay_alpha(decay, 100.0, 90.0), Some(20));
        assert_eq!(vert_decay_alpha(decay, 100.0, 80.0), Some(20));
        assert_eq!(vert_decay_alpha(decay, 100.0, 101.0), Some(200));
        assert_eq!(vert_decay_alpha(decay, f32::NAN, 1.0), None);
    }

    #[test]
    fn sky_script_recognizes_cloudless_and_colored_sky() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let bare = tokens("Params ( SkyBox = t99/sky50 )");
        let (_, name, gradient, _, _, _) = sky_script(&bare).unwrap();
        assert!(name.is_empty());
        assert_eq!(gradient.colors, [[1.0; 3]; 4]);
        let cloud = tokens("Params ( SkyBox = t99/sky01 ) Layer '0' ( Map = t99/cloud_up CloudsDepth = 2048 CloudsSize = 4 CloudsSpeed = 0.25 SkyPointColor ( 0.9 0.5 0.2 ) )");
        let (base, texture, gradient, speed, depth, size) = sky_script(&cloud).unwrap();
        assert_eq!((base, texture), (b"t99/sky01".to_vec(), b"t99/cloud_up".to_vec()));
        assert_eq!(gradient.colors, [[0.9, 0.5, 0.2]; 4]);
        assert_eq!((speed, depth, size), (0.25, 2048.0, 4.0));
        assert!(sky_script(&tokens("Params ( SkyBox = ../invalid )")).is_none());
    }

    #[test]
    fn cloud_plane_uses_original_extent_and_script_parameters() {
        let quad = cloud_preview_quad(2048.0, 4.0, 0.25, 0.0);
        assert_eq!(quad[0], ([-1024.0, -1024.0, 128.0], [0.0, 0.0]));
        assert_eq!(quad[2], ([1024.0, 1024.0, 128.0], [8.0, 8.0]));
        let animated = cloud_preview_quad(2100.0, 2.0, 0.25, 20.0);
        assert_eq!(animated[0], ([-1024.0, -1024.0, 131.25], [0.25, -0.25]));
        assert_eq!(animated[2].1, [4.25, 3.75]);
    }

    #[test]
    fn shipped_sky_materials_and_archaic_future_surfaces_are_detected() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let (base, cloud, gradient, speed, depth, size) = sky_script(scripts.get("EveYellowGal").unwrap()).unwrap();
        assert_eq!(base, b"t99/sky01");
        assert_eq!(cloud, b"t99/cloud_up");
        assert_eq!(gradient.colors, [[0.98, 0.54, 0.20], [0.50, 0.32, 0.15], [0.15, 0.10, 0.08], [0.0; 3]]);
        assert_eq!(sky_gradient_color(gradient, 3500.0, 2000.0), gradient.colors[0]);
        assert_eq!(sky_gradient_color(gradient, 7500.0, 2000.0), gradient.colors[1]);
        assert_eq!(sky_gradient_color(gradient, 9500.0, 2000.0), gradient.colors[2]);
        assert_eq!(speed, 0.25);
        assert_eq!((depth, size), (2048.0, 4.0));
        for suffix in ["_ft", "_bk", "_lf", "_rt", "_dn"] {
            let name = format!("t99/sky01{suffix}");
            crate::renderer::formats::resource::load_named_texture_source(
                &data.join("Textures"), name.as_bytes(), 32 * 1024 * 1024, 8 * 1024 * 1024,
            ).unwrap();
        }
        let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert!(map.sky.is_some());
        assert!(map.surfaces.iter().any(|s| s.blend == SurfaceBlend::Sky));

        let mut sky_maps = 0;
        let mut unsupported = std::collections::BTreeSet::new();
        for entry in std::fs::read_dir(data.join("Maps")).unwrap().flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("slv")) { continue; }
            let bytes = std::fs::read(&path).unwrap();
            let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
            for info in &lit.geometry.texture_info {
                let name = String::from_utf8_lossy(&info.name);
                if let Some(tokens) = scripts.get(&name) {
                    if tokens.iter().any(|t| t == "skybox") {
                        sky_maps += 1;
                        if sky_script(tokens).is_none() {
                            unsupported.insert(name.to_string());
                        }
                    }
                }
            }
        }
        assert!(sky_maps > 1);
        assert!(unsupported.is_empty(), "unsupported sky scripts: {unsupported:?}");
    }

    #[test]
    fn shipped_sky_and_spark_lightning_scripts_are_recognized() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        for (sky_name, expected_bolt, expected_tex) in [
            ("InfRedGalLi", "li03", b"lightning/lightning_r01".as_slice()),
            ("NightBlueLi", "li02", b"lightning/lightning_b01".as_slice()),
            ("StormBlueLi", "li03", b"lightning/lightning_r01".as_slice()),
        ] {
            let spec = sky_lightning_script(scripts.get(sky_name).unwrap()).unwrap();
            assert_eq!(spec.effector_name, expected_bolt);
            assert_eq!(spec.distance, [3200.0, 32000.0]);
            assert_eq!(spec.delay, [5.0, 9.0]);
            let (tex, depth, size) = sky_lightning_bolt_layer(scripts.get(&spec.effector_name).unwrap()).unwrap();
            assert_eq!(tex, expected_tex);
            assert_eq!((depth, size), (2048.0, 1.0));
            let mut rt = SkyLightningRuntime::new(1, depth, size, spec);
            assert!(rt.update(0.1).is_none());
            let mut flashed = false;
            for step in 1..200 {
                if rt.update(step as f32 * 0.1).is_some() {
                    flashed = true;
                    break;
                }
            }
            assert!(flashed, "{sky_name} should trigger a flash within 20s");
        }
        assert_eq!(
            generic_spark_proc_spec(scripts.get("Hell10").unwrap()),
            Some((b"test/firegradient10".to_vec(), "sparks::hellfire10")),
        );
        assert_eq!(
            generic_spark_proc_spec(scripts.get("HellBlue01").unwrap()),
            Some((b"test/hellbluegradient01".to_vec(), "sparks::helllightning01")),
        );
        assert_eq!(
            generic_spark_proc_spec(scripts.get("HellRed01").unwrap()),
            Some((b"test/hellredgradient01".to_vec(), "sparks::helllightning01")),
        );
    }

    #[test]
    fn shipped_map_vert_decay_materials_are_recognized() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let mut found = std::collections::BTreeSet::new();
        let mut unsupported = std::collections::BTreeSet::new();
        for entry in std::fs::read_dir(data.join("Maps")).unwrap().flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("slv")) { continue; }
            let name = path.file_stem().unwrap().to_string_lossy();
            let bytes = std::fs::read(&path).unwrap();
            let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
            for info in &lit.geometry.texture_info {
                let material = String::from_utf8_lossy(&info.name);
                if let Some(tokens) = scripts.get(&material) {
                    if tokens.iter().any(|token| token == "vertdecay") {
                        found.insert(material.to_ascii_lowercase());
                        if lightflow_wall_preview(tokens).is_none() {
                            unsupported.insert(format!("{name}: {material}"));
                        }
                    }
                }
            }
        }
        assert!(found.contains("flown01"));
        assert!(unsupported.is_empty(), "unsupported map VertDecay scripts: {unsupported:?}");
    }

    #[test]
    fn enter_fluorescent_lightflow_bottom_fades_with_its_connected_sides() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let bottom = map.surfaces.iter().find(|surf| {
            matches!(surf.blend, SurfaceBlend::VertDecay(_))
                && surf.vertices.iter().all(|v| v.position[2] == -24.0)
                && surf.vertices.iter().any(|v| v.position[0] == 1080.0 && v.position[1] == 520.0)
        }).expect("fluorescent fixture lightflow bottom");
        assert_eq!(bottom.decay_max_z, 156.0);
        let SurfaceBlend::VertDecay(decay) = bottom.blend else { unreachable!() };
        assert!(bottom.vertices.iter().all(|v| vert_decay_alpha(decay, bottom.decay_max_z, v.position[2]) == Some(0)));
    }

    #[test]
    fn archaic_future_purple_lightflow_bottom_fades() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
        let bottoms: Vec<_> = map.surfaces.iter().filter(|s|
            matches!(s.blend, SurfaceBlend::VertDecay(_))
                && s.vertices.iter().all(|v| v.position[2] == 0.0)).collect();
        assert_eq!(bottoms.len(), 2);
        for surface in bottoms {
            assert_eq!(surface.decay_max_z, 304.0);
            let SurfaceBlend::VertDecay(decay) = surface.blend else { unreachable!() };
            assert!(surface.vertices.iter().all(|v|
                vert_decay_alpha(decay, surface.decay_max_z, v.position[2]) == Some(0)));
        }
    }

    #[test]
    fn blood_preview_is_bounded_and_expires() {
        let origin = [10.0, 20.0, 30.0];
        assert_eq!(blood_preview_particles(origin, 0.5), vec![origin; 5]);
        let later = blood_preview_particles(origin, 0.25);
        assert_eq!(later.len(), 5);
        assert_ne!(later[0], origin);
        assert_eq!(later, blood_preview_particles(origin, 0.25));
        assert!(blood_preview_particles(origin, 0.0).is_empty());
        assert!(blood_preview_particles(origin, f32::NAN).is_empty());
        assert!(blood_preview_particles([f32::INFINITY, 0.0, 0.0], 0.5).is_empty());
    }

    #[test]
    fn shipped_held_weapons_separate_body_and_flash_faces() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let models = Path::new(&data).join("models");
        for weapon in WEAPONS {
            let bytes = std::fs::read(models.join(weapon.hand_smd)).unwrap();
            let mesh = crate::renderer::formats::smd::SmdModelData::parse(&bytes).unwrap();
            let (triangles, flash_triangles) = held_weapon_triangles(&mesh, weapon.hand_smd).unwrap();
            let body = mesh.skeleton.as_ref().unwrap().vertex_ranges[0];
            let body_faces = mesh.faces.iter().filter(|(face, _)|
                crate::renderer::formats::smd::face_in_vertex_range(*face, body)).count();
            assert!(body_faces > 0);
            assert_eq!(triangles.len(), body_faces * 3);
            let flash = mesh.skeleton.as_ref().unwrap().shipped_hand_flash_range(weapon.hand_smd.as_bytes()).unwrap();
            let flash_faces = mesh.faces.iter().filter(|(face, _)|
                crate::renderer::formats::smd::face_in_vertex_range(*face, flash)).count();
            assert_eq!(flash_triangles.len(), flash_faces * 3);
            if weapon.hand_smd == "hands/pistol.smd" {
                assert!(flash_faces > 0);
                assert!(body_faces < mesh.faces.len());
                // In the shipped pistol, vertex 47 is the muzzle lip and
                // vertex 0 is the heel of the grip. Both must survive.
                let point = |vertex| {
                    let corner = mesh.faces.iter().flat_map(|(face, _)| face)
                        .position(|&i| i == vertex).unwrap();
                    triangles[corner].0
                };
                let (muzzle, grip) = (point(47), point(0));
                assert!(muzzle[1] > grip[1] + 10.0 && muzzle[2] > grip[2]);
            }
        }
    }

    #[test]
    fn pickup_visual_rotation_distinguishes_weapons_and_ammo() {
        let weapon = PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 };
        let armor = PickupKind::Armor { amount: 25, max_armor: 100 };
        let ammo = PickupKind::Ammo { weapon_idx: 2, amount: 10 };
        let health = PickupKind::Health { amount: 25, overheal: false };
        assert_eq!(pickup_visual_yaw(weapon, 30.0, 1.0), 120.0);
        assert_eq!(pickup_visual_yaw(armor, 30.0, 1.0), 120.0);
        assert_eq!(pickup_visual_yaw(ammo, 30.0, 1.0), 30.0);
        assert_eq!(pickup_visual_yaw(health, 30.0, 1.0), 30.0);
    }

    #[test]
    fn pickup_drop_uses_box_extent_and_keeps_start_solid_or_missing_floor() {
        use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};
        let planes: Vec<_> = [
            ([1., 0., 0.], 100.), ([-1., 0., 0.], 100.),
            ([0., 1., 0.], 100.), ([0., -1., 0.], 100.),
            ([0., 0., 1.], 0.), ([0., 0., -1.], 10.),
        ].into_iter().map(|(normal, distance)| Plane { normal, distance, source_type: 3, sign_bits: 0 }).collect();
        let leaf = Leaf { cluster: 0, area: 0, bounds_min: [-1000; 3], bounds_max: [1000; 3],
            first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 1, source_2c: 0 };
        let collision = CollisionData { planes, brush_sides: (0..6).map(|plane| BrushSide { plane, texture_info: -1 }).collect(),
            brushes: vec![[0, 6, 1]], leaf_brushes: vec![0], leaves: vec![leaf], nodes: vec![] };
        let min = [-2., -2., -5.];
        let max = [2., 2., 5.];
        let dropped = drop_pickup_to_world(&collision, !0, [0., 0., 100.], min, max);
        assert!((dropped[2] - 5.).abs() < 0.02, "{dropped:?}");
        assert_eq!(drop_pickup_to_world(&collision, !0, [0., 0., 2.], min, max), [0., 0., 2.]);
        assert_eq!(drop_pickup_to_world(&collision, !0, [300., 0., 100.], min, max), [300., 0., 100.]);
    }

    #[test]
    fn enter_slv_pickups_use_their_model_bind_orientation() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.is_dir() {
            return;
        }
        let map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).unwrap();
        let health = map.pickups.iter().find(|p| matches!(p.kind, PickupKind::Health { amount: 25, .. })).unwrap();
        let shotgun = map.pickups.iter().find(|p| matches!(p.kind, PickupKind::Weapon { weapon_idx: 2, .. })).unwrap();
        let health = &map.pickup_models[health.model_index].mesh;
        let shotgun = &map.pickup_models[shotgun.model_index].mesh;
        // health25 stands on its base; the shotgun barrel runs along world X at zero yaw.
        assert!(health.bounds_min[2].abs() < 0.1);
        assert!((health.bounds_max[2] - 26.03).abs() < 0.1);
        assert!((shotgun.bounds_max[0] - shotgun.bounds_min[0] - 80.41).abs() < 0.1);
        assert!((shotgun.bounds_max[2] - shotgun.bounds_min[2] - 23.39).abs() < 0.1);
    }

    #[test]
    fn enter_slv_parses_jumppad_teleports_and_hurt_triggers() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() {
            return;
        }
        let map = load_slv_map("Enter", &data, data.parent(), |_| None).expect("load enter.SLV");
        assert_eq!(map.jumppads.len(), 1);
        assert!(map.jumppads[0].velocity[2] > 700.0, "jumppad should launch upward: {:?}", map.jumppads[0].velocity);
        assert_eq!(map.teleports.len(), 2);
        assert_eq!(map.hurts.len(), 1);
        assert_eq!(map.hurts[0].damage, 101);
        assert!(map.pickups.len() >= 18, "expected pickups in enter.SLV, got {}", map.pickups.len());
    }

    #[test]
    fn enter_rotating_brushes_are_positioned_and_assigned_to_surfaces() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert_eq!(map.rotators.len(), 2);
        let mirror = &map.rotators[0];
        assert_eq!(mirror.origin, [224.0, -1664.0, 64.0]);
        assert_eq!(mirror.axis, [0.0, 0.0, 1.0]);
        assert_eq!(mirror.speed, 35.0);
        assert!(mirror.starts_on);
        assert!(map.surfaces.iter().any(|s| s.rotator == Some(0)));
        assert!(map.surfaces.iter().any(|s| s.rotator == Some(1)));
        let p = mirror.transform_point([10.0, 0.0, 0.0], 90.0 / 35.0);
        assert!((p[0] - 224.0).abs() < 0.001 && (p[1] + 1654.0).abs() < 0.001);
        assert_eq!(map.rotators[1].axis, [0.0, 0.0, -1.0]);
    }

    #[test]
    fn refinery_grinder_pitch_rotators_match_engine_axis_sign() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert_eq!(map.rotators.len(), 2);
        // spawnflags 9 (START_ON | pitch): AnglesToForwardRightUpVectors maps +pitch to +Y rotation
        // (forward (1,0,0) -> (cos a, 0, -sin a)).
        assert_eq!(map.rotators[0].axis, [0.0, 1.0, 0.0]);
        let p0 = map.rotators[0].rotate_vector([1.0, 0.0, 0.0], 90.0 / map.rotators[0].speed, false);
        assert!(p0[0].abs() < 0.001 && p0[1].abs() < 0.001 && (p0[2] + 1.0).abs() < 0.001);
        // spawnflags 11 (START_ON | REVERSE | pitch): -Y rotation.
        assert_eq!(map.rotators[1].axis, [0.0, -1.0, 0.0]);
        let p1 = map.rotators[1].rotate_vector([1.0, 0.0, 0.0], 90.0 / map.rotators[1].speed, false);
        assert!(p1[0].abs() < 0.001 && p1[1].abs() < 0.001 && (p1[2] - 1.0).abs() < 0.001);
    }

    #[test]
    fn enter_and_refinery_spark_client_effects_parse_and_step() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);

        let enter = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let enter_sprays = enter.particle_sprays.borrow();
        let enter_sparks: Vec<_> = enter_sprays
            .iter()
            .filter(|s| s.config.mode != ParticleSprayMode::PolySegs)
            .collect();
        assert_eq!(enter_sparks.len(), 1);
        assert_eq!(enter_sparks[0].emitter_origin, [-397.0, -127.0, 96.0]);
        assert_eq!(enter_sparks[0].config.mode, ParticleSprayMode::Lines);
        assert_eq!(enter_sparks[0].config.total_particles, 30);
        assert_eq!(enter_sparks[0].config.blend_src, GL_SRC_ALPHA);
        assert_eq!(enter_sparks[0].config.blend_dst, GL_ONE_MINUS_SRC_ALPHA);
        drop(enter_sprays);
        enter.particle_sprays.borrow_mut()[0].step(0.1);
        assert!(!enter.particle_sprays.borrow()[0].particles.is_empty());

        let refinery = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
        let ref_sprays = refinery.particle_sprays.borrow();
        let ref_spark = ref_sprays
            .iter()
            .find(|s| s.emitter_origin == [478.0, 165.0, 444.0])
            .expect("Refinery should have SparksN* spray at [478, 165, 444]");
        assert_eq!(ref_spark.config.mode, ParticleSprayMode::Lines);
        assert_eq!(ref_spark.config.blend_src, GL_ONE);
        assert_eq!(ref_spark.config.blend_dst, GL_ONE);
        drop(ref_sprays);
        refinery.particle_sprays.borrow_mut()[0].step(0.1);
        assert!(!refinery.particle_sprays.borrow()[0].particles.is_empty());
    }

    #[test]
    fn enter_rotating_brush_collision_follows_visual_pose() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let rot = &map.rotators[0];
        let mut point = None;
        for x in (-48..=48).step_by(4) {
            for y in (-8..=8).step_by(2) {
                for z in (-52..=60).step_by(4) {
                    let p = [x as f32, y as f32, z as f32];
                    if map.collision.find_point_leaf(p, rot.first_node).ok()
                        .and_then(|leaf| map.collision.point_contents_in_leaf(leaf, p).ok())
                        .is_some_and(|c| c & CONTENTS_SOLID_MASK != 0) {
                        point = Some(p);
                        break;
                    }
                }
                if point.is_some() { break; }
            }
            if point.is_some() { break; }
        }
        let local = point.expect("rotator has solid BSP");
        let time = 90.0 / rot.speed;
        let world = rot.transform_point(local, time);
        map.set_rotator_time(time);
        assert!(map.point_solid(world));
        assert!(map.box_solid([world[0], world[1], world[2] - 2.0], 0.1, 4.0));
        let round_trip = map.rotators[0].local_point(world, time);
        assert!((0..3).all(|i| (round_trip[i] - local[i]).abs() < 0.001));
    }

    #[test]
    fn enter_mirror_surface_has_a_texture_fallback() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let (texture, _) = classify_material(b"MirrorN03", 0x800, Some(&scripts))
            .expect("portal mirror should have a visible fallback");
        assert_eq!(texture.to_ascii_lowercase(), b"t07/glas02e0");
        let source = crate::renderer::formats::resource::load_named_texture_source(
            &data.join("Textures"), &texture, 32 * 1024 * 1024, 8 * 1024 * 1024,
        );
        assert!(source.is_ok());
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
        assert!(map.surfaces.iter().filter(|s| s.rotator == Some(0)).count() >= 18);
    }

    #[test]
    fn rotator_trigger_toggles_once_per_entry_and_preserves_angle() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let bytes = std::fs::read(data.join("Maps/enter.SLV")).unwrap();
        let metadata = SlvMetadata::parse(&bytes).unwrap();
        let objects = br#"
          { "classname" "func_rotating" "model" "*1" "targetname" "Fan" "speed" "90" }
          { "classname" "trigger_multiple" "target" "fan" "origin" "10000 10000 10000" }
        "#;
        let parsed = parse_rotating_brushes(objects, &metadata.submodels);
        let triggers = parse_rotator_triggers(objects, &metadata.submodels, &parsed);
        assert_eq!(triggers.len(), 1);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        map.rotators = parsed.into_iter().map(|(_, r)| r).collect();
        map.rotator_triggers = triggers;
        let mut feet = [10000.0, 10000.0, 10000.0];
        map.set_rotator_time(10.0);
        map.step_rotators(&mut feet, 0.1);
        assert!(map.rotators[0].active);
        map.set_rotator_time(11.0);
        map.step_rotators(&mut feet, 0.1);
        assert_eq!(map.rotators[0].angle(11.0), 90.0);
        feet[0] += 200.0;
        map.step_rotators(&mut feet, 0.1);
        feet[0] -= 200.0;
        map.set_rotator_time(12.0);
        map.step_rotators(&mut feet, 0.1);
        assert!(!map.rotators[0].active);
        assert_eq!(map.rotators[0].angle(20.0), 180.0);
    }

    #[test]
    fn rotator_pushes_or_damages_when_blocked() {
        use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let leaf = |cluster, first, count, contents| Leaf { cluster, area: 0,
            bounds_min: [-1000; 3], bounds_max: [1000; 3], first_leaf_face: 0,
            leaf_face_count: 0, source_28: first, source_2a: count, source_2c: contents };
        let planes: Vec<_> = [
            ([1., 0., 0.], 30.), ([-1., 0., 0.], 30.),
            ([0., 1., 0.], 3.), ([0., -1., 0.], 3.),
            ([0., 0., 1.], 40.), ([0., 0., -1.], 40.),
        ].into_iter().map(|(normal, distance)| Plane { normal, distance, source_type: 3, sign_bits: 0 }).collect();
        map.collision = CollisionData { planes, brush_sides: (0..6).map(|plane| BrushSide { plane, texture_info: -1 }).collect(),
            brushes: vec![[0, 6, 1]], leaf_brushes: vec![0],
            leaves: vec![leaf(0, 0, 0, 0), leaf(0, 0, 1, 0)], nodes: vec![] };
        map.first_node = !0;
        map.rotators = vec![RotatingBrush { targetname: None, origin: [0.; 3], axis: [0., 0., 1.], speed: 90.,
            starts_on: true, active: true, base_angle: 0., changed_at: 0., damage: 7,
            first_node: !1, bounds_min: [-31., -4., -41.], bounds_max: [31., 4., 41.],
            sounds: MoverSoundSet::default(), door_target_angle: None, door_wait: 0., door_phase: LiftPhase::Bottom,
            door_angle: 0., door_automatic: false, trigger_min: [0.; 3], trigger_max: [0.; 3],
            portal_areas: None, portal_open: false }];
        map.rotator_triggers.clear();
        map.set_rotator_time(0.1);
        let mut feet = [25., 10., -32.];
        let original = feet;
        assert_eq!(map.step_rotators(&mut feet, 0.1), 0);
        assert_ne!(feet, original);
        assert!(!map.box_solid(feet, PLAYER_RADIUS, PLAYER_HEIGHT));
        map.collision.leaves[0] = leaf(-1, 0, 0, 1);
        let mut blocked = original;
        assert_eq!(map.step_rotators(&mut blocked, 0.1), 7);
        assert_eq!(blocked, original);
        assert_eq!(map.step_rotators(&mut blocked, 0.1), 0);
        assert_eq!(map.step_rotators(&mut blocked, 0.5), 7);
    }

    #[test]
    fn enter_lava_preview_uses_script_color_and_texture_alpha() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let tokens = scripts.get("LavaRed01").expect("shipped lava script");
        assert_eq!(lava_wall_preview(tokens), Some((b"liquids/lava01".to_vec(), [1.0, 0.66, 0.05, 1.0])));
        assert_eq!(classify_material(b"LavaRed01", 0, Some(&scripts)),
            Some((b"liquids/lava01".to_vec(), SurfaceBlend::Alpha(1.0))));
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert!(map.surfaces.iter().any(|surface|
            surface.tint == [1.0, 0.66, 0.05, 1.0] && surface.blend == SurfaceBlend::Alpha(1.0)));
        let mut changed = tokens.to_vec();
        let blend = changed.iter_mut().find(|t| t.as_str() == "src_alpha one_minus_src_alpha").unwrap();
        *blend = "one one".into();
        assert!(lava_wall_preview(&changed).is_none());
    }

    #[test]
    fn lava_preview_uv_animates_and_handles_invalid_inputs() {
        let uv = [0.25, 0.75];
        let position = [128.0, 256.0, 0.0];
        let first = lava_preview_uv(uv, position, 0.0);
        assert_ne!(first, lava_preview_uv(uv, position, 5.0));
        assert_ne!(first, lava_preview_uv(uv, [0.0; 3], 0.0));
        assert_eq!(first, lava_preview_uv(uv, position, 1000.0));
        assert_eq!(uv, lava_preview_uv(uv, position, f32::NAN));
        assert_eq!(uv, lava_preview_uv(uv, [f32::INFINITY, 0.0, 0.0], 0.0));
    }

    #[test]
    fn purple_floor_preview_is_script_gated() {
        use crate::renderer::formats::effector::tokenize_effector_script;
        let script = b"ShineMap ( NoLightMap ) Params ( Cull = TwoSided NoSpots ) Layer '0' ( Map = test/purplegradient05 Procedure = HellFire05 )";
        let tokens = tokenize_effector_script(script).unwrap();
        assert!(purple_floor_script(&tokens));
        let mut changed = tokens.clone();
        changed.push("unknown".into());
        assert!(!purple_floor_script(&changed));
    }

    #[test]
    fn enter_purple_floor_uses_the_recognized_procedural_script() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        assert!(purple_floor_script(scripts.get("Hell05_purple").unwrap()));
        let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
            &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
        let floors = geometry.surfaces.iter().filter(|surface| {
            usize::try_from(surface.texture_info).ok().and_then(|i| geometry.texture_info.get(i))
                .is_some_and(|info| info.name.eq_ignore_ascii_case(b"Hell05_purple"))
                && surface.kind == 1
                && geometry.vertices[surface.vertex_range.clone()].iter().all(|v| v.position[2] == -16.0)
        }).count();
        assert_eq!(floors, 3);
        assert!(geometry.surfaces.iter().filter_map(|surface| {
            let info = usize::try_from(surface.texture_info).ok().and_then(|i| geometry.texture_info.get(i))?;
            if !info.name.eq_ignore_ascii_case(b"Hell05_purple") { return None; }
            Some(geometry.vertices[surface.vertex_range.clone()].iter()
                .map(|v| v.texture_uv[1]).fold(f32::NEG_INFINITY, f32::max))
        }).any(|max_v| max_v > 16.0));
        let texture = crate::renderer::formats::resource::load_named_texture_source(
            &data.join("Textures"), b"test/purplegradient05", 64 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
        assert!(texture.indexed.is_some());
    }

    #[test]
    fn enter_blue_ctf_panels_use_recognized_procedure() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let tokens = scripts.get("FireCtfBlueN01").unwrap();
        assert!(blue_ctf_script(tokens));
        assert!(classify_material(b"FireCtfBlueN01", 0, Some(&scripts)).is_some());
        let mut changed = tokens.to_vec();
        changed.push("unknown".into());
        assert!(!blue_ctf_script(&changed));
        let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
            &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
        assert!(geometry.texture_info.iter().any(|info| info.name.eq_ignore_ascii_case(b"FireCtfBlueN01")));
        let texture = crate::renderer::formats::resource::load_named_texture_source(
            &data.join("Textures"), b"test/bluegradient1", 64 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
        assert!(texture.indexed.is_some());
    }

    #[test]
    fn enter_tesla_ceiling_script_and_assets() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let tokens = scripts.get("tesla0").unwrap();
        assert_eq!(
            tesla_script_spec(tokens),
            Some(TeslaScriptSpec {
                base_opaque: None,
                use_lightmap_env: true,
                electric: ["sfx/electric3", "sfx/electric1"],
                grid: None,
            })
        );
        let mut changed = tokens.to_vec();
        changed.push("unknown".into());
        assert!(tesla_script_spec(&changed).is_none());
        let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
            &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
        assert!(geometry.surfaces.iter().any(|s| {
            let Some(info) = usize::try_from(s.texture_info).ok().and_then(|i| geometry.texture_info.get(i)) else { return false };
            info.name.eq_ignore_ascii_case(b"tesla0") && s.lightmap == 8 && geometry.vertices[s.vertex_range.clone()].iter()
                .any(|v| v.position[1] < -1000.0 && v.position[2] > 64.0)
        }));
        for name in [b"sfx/electric3".as_slice(), b"sfx/electric1".as_slice()] {
            assert!(crate::renderer::formats::resource::load_named_texture_source(
                &data.join("Textures"), name, 64 * 1024 * 1024, 4 * 1024 * 1024).is_ok());
        }
        assert_ne!(tesla_uv([0.2, 0.3], [0.0; 3], 0, 0.0), tesla_uv([0.2, 0.3], [0.0; 3], 0, 0.2));
        assert!(tesla_brightness(0, 0.1) > 0.0);
    }

    #[test]
    fn shipped_tesla_family_scripts_and_assets() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        for name in ["tesla0", "tesla1", "tesla2", "tesla3", "tesla4", "tesla5", "tesla6", "tesla7"] {
            let tokens = scripts.get(name).unwrap_or_else(|| panic!("missing {name}"));
            let spec = tesla_script_spec(tokens).unwrap_or_else(|| panic!("failed to match {name}"));
            for tex in spec.base_opaque.into_iter().chain(spec.electric).chain(spec.grid) {
                assert!(
                    crate::renderer::formats::resource::load_named_texture_source(
                        &data.join("Textures"), tex.as_bytes(), 64 * 1024 * 1024, 4 * 1024 * 1024
                    ).is_ok(),
                    "missing texture {tex} for {name}"
                );
            }
        }
        let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
            &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
        assert!(geometry.surfaces.iter().any(|s| {
            let Some(info) = usize::try_from(s.texture_info).ok().and_then(|i| geometry.texture_info.get(i)) else { return false };
            info.name.eq_ignore_ascii_case(b"tesla4")
        }));
    }

    #[test]
    fn enter_and_refinery_fog_volumes_and_rays() {
        let fog = BspFogVolume {
            min: [0.0; 3],
            max: [100.0; 3],
            color: [1.0, 1.0, 1.0],
            density: 300.0,
            axis: -1,
            fog_gen: None,
        };
        assert_eq!(fog.alpha([-10.0, -10.0, -50.0], [50.0, 50.0, -1.0], false, 0.0), 0.0);
        assert!((fog.alpha([50.0, 50.0, -100.0], [50.0, 50.0, 100.0], false, 0.0)
            - (100.0f32 / 300.0).sqrt()).abs() < 1e-5);
        assert!(fog.alpha([50.0, 50.0, -100.0], [50.0, 50.0, 100.0], true, 0.0) > 0.0);
        // A corner on a side wall still has fog when viewed from outside it.
        assert!(fog.alpha([-100.0, 50.0, -100.0], [0.0, 0.0, 100.0], false, 0.0) > 0.0);
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();

        let enter_bytes = std::fs::read(data.join("Maps/enter.SLV")).unwrap();
        let enter_col = CollisionData::parse(&enter_bytes).unwrap();
        let enter_fogs = parse_bsp_fog_volumes(&enter_bytes, &enter_col, Some(&scripts));
        assert_eq!(enter_fogs.len(), 2);
        let fog_n02 = enter_fogs[0].expect("FogN02 in enter.SLV");
        assert_eq!(fog_n02.axis, 1);
        assert_eq!(fog_n02.density, 2500.0);
        assert!(fog_n02.fog_gen.is_some());
        assert!(fog_n02.alpha([-256.0, -146.0, 51.0], [-256.0, -250.0, -256.0], true, 0.0) > 0.5);
        let fan = enter_fogs[1].expect("FogN52 in enter.SLV");
        assert_eq!(fan.min, [-368.0, -448.0, 416.0]);
        assert_eq!(fan.max, [-144.0, -224.0, 656.0]);
        assert_eq!(fan.axis, -1);
        assert_eq!(fan.density, 300.0);
        let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(&enter_bytes).unwrap();
        assert!(geometry.surfaces.iter().any(|s| s.fog == 1 && s.kind == 1
            && geometry.vertices[s.vertex_range.clone()].iter().any(|v| v.position[2] == 656.0)));
        assert!(parse_bsp_fog_volumes(&enter_bytes, &enter_col, None).iter().all(Option::is_none));

        let ref_bytes = std::fs::read(data.join("Maps/Refinery.SLV")).unwrap();
        let ref_col = CollisionData::parse(&ref_bytes).unwrap();
        let ref_fogs = parse_bsp_fog_volumes(&ref_bytes, &ref_col, Some(&scripts));
        assert!(!ref_fogs.is_empty());
        let lava_fog = ref_fogs[0].expect("FogLavaGreen01 in Refinery.SLV");
        assert!(lava_fog.color[1] > lava_fog.color[0] && lava_fog.color[1] > lava_fog.color[2]);
    }

    #[test]
    fn refinery_smoke_client_effects_parse_and_step() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let bytes = std::fs::read(data.join("Maps/Refinery.SLV")).unwrap();
        let meta = SlvMetadata::parse(&bytes).unwrap();
        let objects_text = String::from_utf8_lossy(&meta.objects);
        let entities = parse_entities(&objects_text);
        let sprays = parse_client_effect_sprays(&entities, Some(&scripts));
        let mut smokes: Vec<_> = sprays
            .into_iter()
            .filter(|s| s.config.mode == ParticleSprayMode::PolySegs)
            .collect();
        assert!(!smokes.is_empty(), "Refinery.SLV should have SmokeN1* PolySegs sprays");
        assert!(smokes[0].config.texture_name.is_some());
        smokes[0].step(0.05);
        assert!(!smokes[0].particles.is_empty());
    }

    #[test]
    fn enter_burn_client_effects_parse_and_step() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
        let bytes = std::fs::read(data.join("Maps/enter.SLV")).unwrap();
        let meta = SlvMetadata::parse(&bytes).unwrap();
        let objects_text = String::from_utf8_lossy(&meta.objects);
        let entities = parse_entities(&objects_text);
        let sprays = parse_client_effect_sprays(&entities, Some(&scripts));
        let mut burns: Vec<_> = sprays
            .into_iter()
            .filter(|s| s.config.mode == ParticleSprayMode::PolySegs)
            .collect();
        assert!(!burns.is_empty(), "enter.SLV should have Burn* PolySegs sprays");
        assert!(burns.iter().any(|b| b.config.texture_name.as_deref() == Some(b"lens/31".as_slice())));
        burns[0].step(0.05);
        assert!(!burns[0].particles.is_empty());
    }

    #[test]
    fn leonova_trigger_submodels_are_hidden_exposing_tesla3_solar_panels() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let map = load_slv_map("Leonova", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
        assert!(map.surfaces.iter().any(|s| s.tesla_layers.is_some()));
        // Trigger hurt submodels (*7, *8) sit over the solar panels with `env7`
        // (`y in 200..824` or `1096..1720`, `z in -2896..-2824`); verify their
        // flat `z = -2824` cap surfaces are not loaded as visible geometry.
        assert!(!map.surfaces.iter().any(|s| {
            s.tesla_layers.is_none()
                && s.overlay.is_some()
                && (s.center[2] - (-2824.0)).abs() < 1.0
                && s.center[0] < -600.0
                && s.center[0] > -1450.0
                && ((s.center[1] - 512.0).abs() < 10.0 || (s.center[1] - 1408.0).abs() < 10.0)
        }));
    }

    #[test]
    fn animated_wall_uses_available_texture_when_first_frame_is_missing() {
        let animation = WallAnimation { frames: vec![0, 7, 0, 9], frame_seconds: 1.0 };
        assert_eq!(animated_wall_texture(0, Some(&animation), 0.0), 7);
        assert_eq!(animated_wall_texture(0, Some(&animation), 1.0), 7);
        assert_eq!(animated_wall_texture(0, Some(&animation), 2.0), 7);
        assert_eq!(animated_wall_texture(0, Some(&animation), 3.0), 9);
        assert_eq!(animated_wall_texture(5, Some(&animation), 2.0), 5);
        assert_eq!(animated_wall_texture(0, Some(&animation), f32::NAN), 7);
        let missing = WallAnimation { frames: vec![0, 0], frame_seconds: 1.0 };
        assert_eq!(animated_wall_texture(0, Some(&missing), 0.0), 0);
        assert_eq!(animated_wall_texture(5, None, 0.0), 5);
    }

    #[test]
    fn recognized_opaque_materials_respect_no_lightmap() {
        let mut scripts = EffectorScriptIndex::default();
        scripts.add_script_bytes(br#"
          .Effector 'unlit' (
            ShineMap ( NoLightmap ) Params ( ) Layer '0' ( Map = test/unlit )
          )
          .Effector 'lit' (
            Params ( ) Layer '0' ( Map = $lightmap )
            Layer '1' ( Map = test/lit Blend 'DST_COLOR ZERO' )
          )
          .Effector 'unknown' (
            ShineMap ( NoLightmap ) Layer '0' ( Map = test/unlit UnknownDirective )
          )
        "#).unwrap();
        assert_eq!(recognized_wall_uses_lightmap(scripts.get("unlit").unwrap()), Some(false));
        assert_eq!(recognized_wall_uses_lightmap(scripts.get("lit").unwrap()), Some(true));
        assert_eq!(recognized_wall_uses_lightmap(scripts.get("unknown").unwrap()), None);
    }

    #[test]
    fn additive_fallback_preserves_source_blend_factor() {
        let tokens = |blend: &str| vec!["layer".into(), "(".into(), "map".into(), "=".into(),
            "t00/test".into(), "blend".into(), blend.into(), ")".into()];
        let (_, one) = fallback_script_texture(&tokens("ONE ONE")).unwrap();
        let (_, alpha) = fallback_script_texture(&tokens("SRC_ALPHA ONE")).unwrap();
        assert_eq!(additive_blend_factors(one), Some((GL_ONE, GL_ONE)));
        assert_eq!(additive_blend_factors(alpha), Some((GL_SRC_ALPHA, GL_ONE)));
        assert_eq!(additive_blend_factors(SurfaceBlend::Alpha(0.5)), None);
    }

    #[test]
    fn enter_environment_overlays_load_and_missing_textures_are_omitted() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let mut next = 1;
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| {
            let id = next;
            next += 1;
            Some(id)
        }).unwrap();
        assert!(map.surfaces.iter().any(|s| s.overlay.is_some_and(|o| o.additive && o.turbulence)));
        assert!(map.surfaces.iter().any(|s| s.overlay.is_some_and(|o| !o.additive)));
        let missing = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert!(missing.surfaces.iter().all(|s| s.overlay.is_none()));
    }

    #[test]
    fn translucent_depth_uses_view_and_moving_brush_transforms() {
        let view = [1., 0., 0., 0., 0., 1., 1., 0., 0., 0., 1., 0., 0., 0., -5., 1.];
        let rot = RotatingBrush { targetname: None, origin: [0., 10., 0.], axis: [0., 0., 1.], speed: 90.,
            starts_on: true, active: true, base_angle: 0., changed_at: 0., damage: 0,
            first_node: 0, bounds_min: [0.; 3], bounds_max: [0.; 3],
            sounds: MoverSoundSet::default(), door_target_angle: None, door_wait: 0., door_phase: LiftPhase::Bottom,
            door_angle: 0., door_automatic: false, trigger_min: [0.; 3], trigger_max: [0.; 3],
            portal_areas: None, portal_open: false };
        let lift = Lift { targetname: None, target: None, spawnflags: 0, first_node: 0, initial_bounds_min: [0.; 3], bounds_min: [0.; 3], bounds_max: [0.; 3],
            trigger_min: [0.; 3], trigger_max: [0.; 3], distance: 0.,
            direction: [0., 1., 0.], automatic: false, speed: 0., offset: 3.,
            phase: LiftPhase::Bottom, sounds: MoverSoundSet::default(),
            waypoints: Vec::new(), waypoint_idx: 0, waypoint_wait: 0.,
            portal_areas: None, portal_open: false };
        let depth = surface_eye_depth([2., 0., 1.], Some(&rot), Some(&lift), 1., &view);
        assert!((depth - 11.).abs() < 0.0001);
        let mut items = [(depth, "near"), (-20., "far"), (depth, "same")];
        sort_back_to_front(&mut items);
        assert_eq!(items.map(|(_, name)| name), ["far", "near", "same"]);
    }

    #[test]
    fn enter_additive_sequences_advance_and_wrap() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let mut next = 1;
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| {
            let id = next;
            next += 1;
            Some(id)
        }).unwrap();
        let surface = map.surfaces.iter().find(|s| matches!(s.blend, SurfaceBlend::Additive)
            && s.animation.as_ref().is_some_and(|a| a.frames.len() > 1))
            .expect("animated additive surface");
        let animation = surface.animation.as_ref().unwrap();
        assert_ne!(surface.texture_at(0.0), surface.texture_at(animation.frame_seconds * 1.1));
        assert_eq!(surface.texture_at(0.0),
            surface.texture_at(animation.frame_seconds * (animation.frames.len() as f32 + 0.1)));
        assert_eq!(surface.texture_at(f32::NAN), surface.texture_id);
    }

    #[test]
    fn enter_lightmapped_sequences_advance_and_wrap() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&data);
        let mut next = 1;
        let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| {
            let id = next;
            next += 1;
            Some(id)
        }).unwrap();
        let surface = map.surfaces.iter().find(|s| matches!(s.blend, SurfaceBlend::Opaque)
            && s.animation.as_ref().is_some_and(|a| a.frames.len() > 1))
            .expect("animated lightmapped surface");
        let animation = surface.animation.as_ref().unwrap();
        assert_ne!(surface.texture_at(0.0), surface.texture_at(animation.frame_seconds * 1.1));
        assert_eq!(surface.texture_at(0.0),
            surface.texture_at(animation.frame_seconds * (animation.frames.len() as f32 + 0.1)));
        assert_eq!(surface.texture_at(f32::NAN), surface.texture_id);
    }

    #[test]
    fn enter_doors_move_and_remain_solid() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
        assert_eq!(map.lifts.len(), 3);
        assert!(map.surfaces.iter().any(|s| s.mover == Some(0)));
        assert!(map.surfaces.iter().any(|s| s.mover == Some(1)));
        let closed = [-336.0, -568.0, 64.0];
        assert!(map.point_solid(closed));
        assert!(map.box_solid([-336.0, -568.0, 0.0], PLAYER_RADIUS, PLAYER_HEIGHT));
        let mut feet = [-288.0, -610.0, 0.0];
        let mut velocity = [0.0; 3];
        let sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
        assert!(sound.started && !sound.stopped && !sound.moving);
        assert!(map.lifts[0].offset > 70.0 && map.lifts[1].offset > 70.0);
        assert!(!map.point_solid(closed));
        assert!(map.point_solid([-416.0, -568.0, 64.0]));
        assert_eq!(map.step_lifts(&mut feet, &mut velocity, 0.1), DoorSounds::default());
        feet = [0.0, 0.0, 0.0];
        let sound = map.step_lifts(&mut feet, &mut velocity, 3.1);
        assert!(!sound.started && sound.moving && !sound.stopped);
        let sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
        assert!(!sound.started && !sound.moving && sound.stopped);
        assert!(map.point_solid(closed));
        feet = [-288.0, -610.0, 0.0];
        let sound = map.step_lifts(&mut feet, &mut velocity, 0.1);
        assert!(sound.started && sound.moving && !sound.stopped);
    }

    #[test]
    fn enter_lift_moves_its_brush_and_carries_player_both_ways() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
        assert_eq!(map.lifts.len(), 3);
        assert!((map.lifts[2].distance - 180.0).abs() < 0.1);
        assert!(map.surfaces.iter().any(|s| s.mover == Some(2)));
        let mut feet = [1376.0, 928.0, -249.0];
        let mut velocity = [0.0; 3];
        assert!(map.point_solid([1376.0, 928.0, -252.0]));
        let start_sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
        assert!(start_sound.started && start_sound.moving && !start_sound.stopped);
        assert!(start_sound.one_shots.iter().any(|(p, _)| p == "elevator/fast_platf_start.wav"));
        assert!(start_sound.active_loops.iter().any(|(p, _)| p == "elevator/fast_platf_go.wav"));
        assert!((feet[2] + 149.0).abs() < 0.1);
        assert!(!map.point_solid([1376.0, 928.0, -252.0]));
        assert!(map.point_solid([1376.0, 928.0, -152.0]));
        let top_sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
        assert!(top_sound.stopped);
        assert!(top_sound.one_shots.iter().any(|(p, _)| p == "elevator/fast_platf_end.wav"));
        assert!((feet[2] + 69.0).abs() < 0.1);
        let down_start = map.step_lifts(&mut feet, &mut velocity, 3.0);
        assert!(down_start.started);
        let down_stop = map.step_lifts(&mut feet, &mut velocity, 1.0);
        assert!(down_stop.stopped);
        assert!((feet[2] + 249.0).abs() < 0.1);
    }

    #[test]
    fn bots_trigger_and_ride_lifts_without_advancing_them_multiple_times() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
        map.spawn_bot_previews(data, &entries, false, |_| None);
        assert_eq!(map.bots.len(), 1);
        map.bots[0].feet = [1376.0, 928.0, -247.0];
        map.bots[0].velocity = [0.0; 3];
        let mut player = [0.0, 0.0, 0.0];
        let mut velocity = [0.0; 3];
        map.step_lifts(&mut player, &mut velocity, 0.5);
        assert!((map.bots[0].feet[2] + 147.0).abs() < 0.1);
        assert!((map.lifts[2].offset - 100.0).abs() < 0.1);
        map.step_lifts(&mut player, &mut velocity, 0.5);
        map.step_lifts(&mut player, &mut velocity, 3.0);
        map.step_lifts(&mut player, &mut velocity, 1.0);
        assert!((map.bots[0].feet[2] + 247.0).abs() < 0.1);
        map.bots[0].health = 0;
        map.step_lifts(&mut player, &mut velocity, 0.5);
        assert_eq!(map.lifts[2].offset, 0.0);
    }

    #[test]
    fn enter_lift_works_with_player_physics() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
        let mut feet = [1376.0, 928.0, -247.0];
        let mut velocity = [0.0; 3];
        let mut grounded = true;
        let mut high = feet[2];
        let mut returned = false;
        let mut grounded_frames = 0usize;
        for frame in 0..360 {
            map.step_lifts(&mut feet, &mut velocity, 1.0 / 60.0);
            map.step_player(&mut feet, &mut velocity, &mut grounded,
                [0.0; 2], false, false, 0.0, 1.0 / 60.0);
            if frame >= 10 && grounded {
                grounded_frames += 1;
            }
            high = high.max(feet[2]);
            returned |= high > -75.0 && feet[2] < -220.0;
        }
        assert!(high > -75.0, "player did not ascend: {high}");
        assert!(returned, "player did not descend: {feet:?}");
        assert!(grounded_frames >= 340, "player should stay grounded while riding lift, got {grounded_frames}/350");

        // Falling onto the lift from top + 5.0 must land quickly instead of slowly sinking.
        let mut drop_feet = [1376.0, 928.0, -243.0];
        let mut drop_vel = [0.0, 0.0, -50.0];
        let mut drop_grounded = false;
        for _ in 0..8 {
            map.step_lifts(&mut drop_feet, &mut drop_vel, 1.0 / 60.0);
            map.step_player(&mut drop_feet, &mut drop_vel, &mut drop_grounded,
                [0.0; 2], false, false, 0.0, 1.0 / 60.0);
        }
        assert!(drop_grounded, "player landing on lift from +5 units should ground within 8 frames: feet={drop_feet:?}");
    }

    #[test]
    fn enter_lift_does_not_pass_through_player_holding_jump() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
        let mut feet = [1376.0, 928.0, -247.0];
        let mut velocity = [0.0; 3];
        let mut grounded = true;
        for frame in 0..180 {
            map.step_lifts(&mut feet, &mut velocity, 1.0 / 60.0);
            map.step_player(&mut feet, &mut velocity, &mut grounded,
                [0.0; 2], true, false, 0.0, 1.0 / 60.0);
            let top = map.lifts[2].bounds_max[2] - 1.0 + map.lifts[2].offset;
            assert!(feet[2] >= top - 2.0,
                "frame {frame}: feet {feet:?}, platform top {top}, velocity {velocity:?}");
        }
    }

    #[test]
    fn enter_teleporter_railing_intersects_whole_player_box() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let map = load_slv_map("Enter", &data, None, |_| None).unwrap();
        let feet = [722.0, 962.0, -192.0];
        // This solid post sits between all nine old XY samples.
        assert!(map.point_solid([728.0, 976.0, -143.0]));
        for dx in [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS] {
            for dy in [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS] {
                for z in (1..64).step_by(8) {
                    assert!(!map.point_solid([feet[0] + dx, feet[1] + dy, feet[2] + z as f32]));
                }
            }
        }
        assert!(map.box_solid(feet, PLAYER_RADIUS, PLAYER_HEIGHT));

        let mut feet = [722.0, 950.0, -192.0];
        let mut velocity = [0.0, 360.0, 0.0];
        let mut grounded = false;
        map.step_player(&mut feet, &mut velocity, &mut grounded,
            [0.0, 1.0], false, true, 0.0, 0.1);
        assert!(feet[1] < 960.0, "walked through the post: {feet:?}");
    }

    #[test]
    fn enter_breakable_lights_composite_lightmap_styles() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !data.is_dir() { return; }
        let bytes = std::fs::read(data.join("enter.SLV")).unwrap();
        let metadata = SlvMetadata::parse(&bytes).unwrap();
        let entities_text = String::from_utf8_lossy(&metadata.objects);
        let entities = parse_entities(&entities_text);
        let light_styles = parse_light_styles(&entities);
        let breakables = parse_breakables(&entities, &metadata.submodels);
    let mut target_speakers = parse_target_speakers(&entities);
        let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
        let corlamp_styles: Vec<i32> = lit.geometry.surfaces.iter().filter_map(|surf| {
            let ti = surf.texture_info as usize;
            let name = String::from_utf8_lossy(&lit.geometry.texture_info[ti].name);
            if !name.eq_ignore_ascii_case("corlamp") { return None; }
            let flare_idx = usize::try_from(i32::from_le_bytes(surf.disk_record[128..132].try_into().unwrap())).ok()?;
            if flare_idx == 0 { return None; }
            let fs = lit.geometry.surfaces.get(flare_idx)?;
            let style = i32::from_le_bytes(fs.disk_record[132..136].try_into().unwrap());
            (style >= 128).then_some(style)
        }).collect();
        assert!(!corlamp_styles.is_empty(), "enter.SLV CorLamp surfaces should reference breakable flare lightstyles >= 128");
        assert!((flare_fade_factor(0.0, 0.0, 10.0) - 1.0).abs() < 1e-6);
        assert!((flare_fade_factor(10.0, 30.0, 10.0) - 0.0).abs() < 1e-6);
        assert!((flare_fade_factor(10.0, 30.0, 15.0) - 0.0).abs() < 1e-6);
        assert!((flare_fade_factor(10.0, 30.0, 9.0) - 1.0).abs() < 1e-6);
        assert!((flare_fade_factor(10.0, 30.0, 30.0) - 1.0).abs() < 1e-6);
        assert!(!light_styles.is_empty(), "enter.SLV should have toggled light_styles");
        assert!(!breakables.is_empty(), "enter.SLV should have func_breakable entities");
        let base_maps = lit.static_lightmaps.as_ref().expect("enter.SLV static lightmaps");
        let atlases = lit.style_atlases.as_ref().expect("enter.SLV SLStyles");
        assert!(!atlases.placements.is_empty());

        let (lm_idx, refs) = lit.geometry.surfaces.iter().find_map(|surf| {
            let lm = lightmap::surface_lightmap(surf.lightmap, base_maps.len())?;
            let range = surf.style_range(atlases.placements.len());
            if range.is_empty() { return None; }
            Some((lm, range.collect::<Vec<_>>()))
        }).expect("enter.SLV surface with SLStyles");

        let mut on_rgba = vec![0u8; lightmap::RGBA_BYTES];
        let mut off_rgba = vec![0u8; lightmap::RGBA_BYTES];
        lightmap::composite_lightmap_styles(
            &base_maps[lm_idx],
            &mut on_rgba,
            &atlases.placements,
            &refs,
            &atlases.images,
            |_| [1.0, 1.0, 1.0],
        );
        lightmap::composite_lightmap_styles(
            &base_maps[lm_idx],
            &mut off_rgba,
            &atlases.placements,
            &refs,
            &atlases.images,
            |_| [0.0, 0.0, 0.0],
        );
        assert_eq!(off_rgba, base_maps[lm_idx]);
        assert_ne!(on_rgba, off_rgba, "SLStyles should brighten the lightmap when enabled");
    }

    #[test]
    fn part_break0_parses_polysegs_and_one_shot_budget() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.is_dir() { return; }
        let scripts = EffectorScriptIndex::scan_directory(&data).unwrap();
        let tokens = scripts.get("partBreak0").expect("partBreak0 effector");
        let cfg = parse_particle_spray_config(tokens).expect("partBreak0 ParticleSpray config");
        assert_eq!(cfg.mode, ParticleSprayMode::PolySegs);
        assert_eq!(cfg.total_particles, 40);
        assert_eq!(cfg.emitter_life, Some(-1.0));
        assert!((cfg.segm_offs - 0.25).abs() < 1e-6);
        assert_eq!(cfg.segms_max, 4);

        let mut spray = ParticleSprayInstance::new([0.0; 3], 0.0, cfg, 1);
        assert_eq!(spray.max_total_emits, Some(40));
        assert!(!spray.finished());
        for _ in 0..10 {
            spray.step(1.0 / 60.0);
        }
        assert_eq!(spray.emitted_total, 40);
        for _ in 0..40 {
            spray.step(1.0 / 60.0);
        }
        assert!(spray.finished());
    }

    #[test]
    fn target_speaker_parses_and_steps_loops_and_periodic_sounds() {
        let entities = parse_entities(concat!(
            r#"{ "classname" "target_speaker" "origin" "0 0 0" "noise0" "ambient\torch1.wav" "spawnflags" "1" "volume" "256" }"#,
            "\n",
            r#"{ "classname" "target_speaker" "origin" "100 0 0" "noise0" "ambient/wind1.wav" "noise1" "ambient/wind3.wav" "tradius" "1.0" "randomwait" "0.0" "spawnflags" "4" }"#,
        ));
        let mut speakers = parse_target_speakers(&entities);
        assert_eq!(speakers.len(), 2);
        assert!((speakers[0].volume - 0.5).abs() < 1e-6);

        let mut saw_one_shot = false;
        let mut saw_loop = false;
        for _ in 0..10 {
            let (one_shots, loops) = step_target_speaker_list(&mut speakers, [0.0, 0.0, 0.0], 0.2);
            if !one_shots.is_empty() {
                saw_one_shot = true;
            }
            if loops.iter().any(|(p, g, _)| p == "ambient/torch1.wav" && (*g - 0.5).abs() < 1e-4) {
                saw_loop = true;
            }
        }
        assert!(saw_loop, "looping target_speaker should emit active loop");
        assert!(saw_one_shot, "periodic target_speaker should emit weighted one-shot");
        let (_, far_loops) = step_target_speaker_list(&mut speakers, [1050.0, 0.0, 0.0], 0.2);
        assert!(
            !far_loops.iter().any(|(p, _, _)| p == "ambient/torch1.wav"),
            "positional target_speaker must clip at g_flSound_nominal_clip_dist (1000.0)"
        );
    }

    #[test]
    fn trigger_hurt_start_off_and_toggle_respects_spawnflags() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let submodels = vec![
            crate::renderer::formats::slv::Submodel {
                bounds_min: [-32.0, -32.0, -32.0],
                bounds_max: [32.0, 32.0, 32.0],
                origin: [0.0; 3],
                radius: 32.0,
                source_words: [0; 3],
            },
            crate::renderer::formats::slv::Submodel {
                bounds_min: [-16.0, -16.0, 0.0],
                bounds_max: [16.0, 16.0, 64.0],
                origin: [0.0; 3],
                radius: 16.0,
                source_words: [0; 3],
            },
        ];
        let entities = concat!(
            r#"{ "classname" "trigger_hurt" "model" "*1" "dmg" "25" "spawnflags" "3" "targetname" "hurt_toggle" }"#,
        );
        let (_, _, hurts) = parse_map_triggers(entities.as_bytes(), &submodels);
        map.hurts = hurts;
        assert_eq!(map.hurts.len(), 1);
        assert!(!map.hurts[0].active, "START_OFF (1) should disable trigger_hurt initially");
        assert!(map.check_hurt([0.0, 0.0, 8.0]).is_none());

        map.trigger_targets("hurt_toggle");
        assert_eq!(map.check_hurt([0.0, 0.0, 8.0]), Some((25, 0.1)));

        map.trigger_targets("hurt_toggle");
        assert!(map.check_hurt([0.0, 0.0, 8.0]).is_none(), "TOGGLE (2) should allow toggling off again");
    }

    #[test]
    fn func_train_waits_and_teleports_on_path_corner_flags() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        let submodels = vec![
            crate::renderer::formats::slv::Submodel {
                bounds_min: [-1000.0; 3],
                bounds_max: [1000.0; 3],
                origin: [0.0; 3],
                radius: 1000.0,
                source_words: [0; 3],
            },
            crate::renderer::formats::slv::Submodel {
                bounds_min: [-10.0, -10.0, -10.0],
                bounds_max: [10.0, 10.0, 10.0],
                origin: [0.0; 3],
                radius: 10.0,
                source_words: [0; 3],
            },
        ];
        let entities = concat!(
            r#"{ "classname" "func_train" "model" "*1" "target" "c1" "speed" "100" }"#, "\n",
            r#"{ "classname" "path_corner" "targetname" "c1" "origin" "0 0 0" "target" "c2" }"#, "\n",
            r#"{ "classname" "path_corner" "targetname" "c2" "origin" "100 0 0" "wait" "0.5" "target" "c3" }"#, "\n",
            r#"{ "classname" "path_corner" "targetname" "c3" "origin" "300 0 0" "spawnflags" "1" "target" "c1" }"#, "\n",
        );
        map.lifts = parse_lifts(entities.as_bytes(), &submodels).into_iter().map(|(_, l)| l).collect();
        assert_eq!(map.lifts.len(), 1);
        let mut feet = [0.0, 0.0, 500.0];
        let mut vel = [0.0; 3];
        map.step_lifts(&mut feet, &mut vel, 1.0);
        // Reached c2 (wait=0.5), should now be waiting at c2.
        assert!(map.lifts[0].waypoint_wait > 0.4, "train should pause at c2 wait=0.5");
        map.step_lifts(&mut feet, &mut vel, 0.6);
        // Wait expired -> advances past teleport c3 back to c1!
        assert_eq!(map.lifts[0].waypoint_wait, 0.0);
        assert_eq!(map.lifts[0].waypoint_idx, 2, "should teleport to c3");
        assert!((map.lifts[0].bounds_min[0] - 300.0).abs() < 1e-4, "train bounds_min should align to c3 origin");
        let enter_map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert_eq!(enter_map.ground_surface_material([137.0, 900.0, 31.0]), None);
        let mut down_vel = [0.0f32, 0.0, -300.0];
        project_ground_velocity(&mut down_vel, [0.0, 0.0, 1.0]);
        assert!(down_vel[2].abs() < 1e-4, "project_ground_velocity must not reflect downward velocity upward: {down_vel:?}");

        let mut seed = 0x1234_5678u32;
        let mut next_u32 = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed
        };
        let mut feet = [-224.0f32, -384.0, 3.0];
        let mut vel = [0.0f32; 3];
        let mut grounded = false;
        let mut hold_left = 0u32;
        let mut wait_left = 5u32;
        let mut wish = [0.0f32, 0.0];
        for step in 0..3_000 {
            if step % 37 == 0 {
                let ang = ((next_u32() >> 16) as f32 / 65535.0) * std::f32::consts::TAU;
                wish = if (next_u32() & 3) == 0 { [0.0, 0.0] } else { [ang.cos(), ang.sin()] };
            }
            if hold_left > 0 {
                hold_left -= 1;
            } else if wait_left > 0 {
                wait_left -= 1;
                if wait_left == 0 {
                    hold_left = 1 + (next_u32() % 12);
                    wait_left = 20 + (next_u32() % 60);
                }
            }
            let jump = hold_left > 0;
            let dt = 0.004 + ((next_u32() >> 16) as f32 / 65535.0) * 0.025;
            let pre_vz = vel[2];
            enter_map.step_player(&mut feet, &mut vel, &mut grounded, wish, jump, false, 0.0, dt);
            assert!(
                jump || vel[2] <= pre_vz + 20.0 || vel[2] <= 5.0,
                "unexpected upward bounce without jump at step={step}: pre_vz={pre_vz} -> vz={} feet={feet:?}",
                vel[2]
            );
        }
    }

    #[test]
    fn refinery_crane_moves_between_waypoints_and_door_frame_does_not_stick() {
        let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = Path::new(&dir);
        let mut map = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
        assert!(!map.lifts.is_empty());
        let mut feet = [342.0f32, -379.0, -1.0];
        let mut vel = [0.0f32; 3];
        let mut grounded = false;
        let (sy, cy) = 105.0f32.to_radians().sin_cos();
        for frame in 0..60 {
            let jump = frame == 3 || frame == 4;
            map.step_player(&mut feet, &mut vel, &mut grounded, [cy, sy], jump, false, 0.0, 1.0 / 60.0);
        }
        let mid = feet;
        for _ in 0..45 {
            map.step_player(&mut feet, &mut vel, &mut grounded, [-cy, -sy], false, false, 0.0, 1.0 / 60.0);
        }
        let moved_back = ((feet[0] - mid[0]).powi(2) + (feet[1] - mid[1]).powi(2)).sqrt();
        assert!(feet[2] < 5.0 && moved_back > 20.0, "jumping into Refinery door frame should not freeze in mid-air: mid={mid:?} feet={feet:?} moved_back={moved_back}");

        // Crane (func_train) should stay above z=24 and smoothly move back up after its 5s wait.
        let mut dummy_feet = [0.0f32; 3];
        let mut dummy_vel = [0.0f32; 3];
        let mut min_z = f32::INFINITY;
        for _ in 0..50 {
            map.step_lifts(&mut dummy_feet, &mut dummy_vel, 0.1);
            min_z = min_z.min(map.lifts[0].bounds_min[2] + map.lifts[0].direction[2] * map.lifts[0].offset);
        }
        assert!(min_z >= 30.0, "Refinery crane should not go through the floor: min_z={min_z}");
        // Wait 5s at bottom, then verify it moves back upward smoothly (not snapping).
        for _ in 0..55 {
            map.step_lifts(&mut dummy_feet, &mut dummy_vel, 0.1);
        }
        let z_after_wait = map.lifts[0].bounds_min[2] + map.lifts[0].direction[2] * map.lifts[0].offset;
        assert!(z_after_wait > 32.0 && z_after_wait < 120.0, "Refinery crane should move back up smoothly: z={z_after_wait}");
    }

    #[test]
    fn area_portal_graph_toggles_connectivity_with_ref_counts() {
        let mut graph = AreaPortalGraph {
            num_areas: 3,
            connections: vec![0; 9],
            area_flood: vec![0; 3],
        };
        graph.rebuild_flood();
        assert!(!graph.areas_connected(0, 1));
        assert!(!graph.areas_connected(1, 2));
        graph.set_portal(0, 1, true);
        graph.set_portal(1, 2, true);
        assert!(graph.areas_connected(0, 2));
        graph.set_portal(0, 1, false);
        assert!(!graph.areas_connected(0, 1));
        assert!(graph.areas_connected(1, 2));
    }

    #[test]
    fn third_person_camera_clamps_pitch_and_backs_off() {
        let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
        let maps_dir = data_dir.join("Maps");
        let Ok(map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
        let eye = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + super::PLAYER_EYE_HEIGHT];
        let (cam, out_yaw, out_pitch) = map.calculate_third_person_camera(eye, map.spawn_yaw - 90.0, 80.0, 50.0, 0.0);
        assert!((out_yaw - (map.spawn_yaw - 90.0)).abs() < 1e-4);
        assert!(out_pitch.is_finite() && out_pitch.abs() <= 89.0);
        assert_ne!(cam, eye);
    }

    #[test]
    fn drop_weapon_at_spawns_one_shot_pickup_and_despawns_after_45s() {
        let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
        let maps_dir = data_dir.join("Maps");
        let Ok(mut map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
        let before = map.pickups.len();
        map.drop_weapon_at(map.spawn_pos, 0, 99);
        assert_eq!(map.pickups.len(), before);
        map.drop_weapon_at(map.spawn_pos, 2, 10);
        assert_eq!(map.pickups.len(), before + 1);
        assert!(matches!(map.pickups.last().unwrap().kind, super::PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 }));
        assert!(map.step_pickups([0.0; 3], 100, 0, 45.0).is_empty());
        assert_eq!(map.pickups.len(), before);
    }

    #[test]
    fn load_local_player_model_resolves_model_and_team_skin() {
        let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
        let maps_dir = data_dir.join("Maps");
        let Ok(mut map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
        let mut uploaded = Vec::new();
        assert!(map.load_local_player_model(&data_dir, b"lr300", true, Some(b"1"), |tex| {
            uploaded.push(String::from_utf8_lossy(tex).into_owned());
            Some(42)
        }));
        let model = map.local_player_model.as_ref().expect("local player model loaded");
        assert_eq!(model.model.texture_id, 42);
        assert!(uploaded.iter().any(|t| t.to_ascii_lowercase().contains("blue")), "expected blue team skin, got {uploaded:?}");
        assert!(super::is_robotic_player_model(b"lr300"));
        assert!(!super::is_robotic_player_model(b"baster"));
    }

    #[test]
    fn spawn_player_gibs_creates_type6_gib_fragments() {
        let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
        let maps_dir = data_dir.join("Maps");
        let Ok(map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
        assert!(!map.gib_models.is_empty(), "shipped gibs/ models should load");
        assert!(map.debris_fragments.borrow().is_empty());
        map.spawn_player_gibs(map.spawn_pos);
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 6);
        assert!(frags.iter().all(|f| matches!(f.kind, super::DebrisKind::Gib(i) if i < map.gib_models.len())));
    }

    #[test]
    fn frustum_aabb_culling_rejects_behind_and_outside_bounds() {
        let planes = super::frustum_planes_world([0.0, 0.0, 0.0], 0.0, 0.0, 90.0, 1.0);
        // Directly in front (+Y) should be visible
        assert!(!super::aabb_outside_frustum(&planes, [-10.0, 50.0, -10.0], [10.0, 70.0, 10.0]));
        // Completely behind (-Y) should be culled
        assert!(super::aabb_outside_frustum(&planes, [-10.0, -70.0, -10.0], [10.0, -50.0, 10.0]));
        // Far to the right (+X) outside 45-deg half-FOV should be culled
        assert!(super::aabb_outside_frustum(&planes, [100.0, 10.0, -5.0], [120.0, 20.0, 5.0]));
    }
}

fn frustum_planes_world(
    cam_pos: [f32; 3],
    yaw_deg: f32,
    pitch_deg: f32,
    fov_deg: f32,
    aspect: f32,
) -> [[f32; 4]; 4] {
    let yr = yaw_deg.to_radians();
    let pr = pitch_deg.to_radians();
    let forward = [-yr.sin() * pr.cos(), yr.cos() * pr.cos(), pr.sin()];
    let right = [yr.cos(), yr.sin(), 0.0];
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    let tan_v = (fov_deg * 0.5).to_radians().tan();
    let tan_h = tan_v * aspect.max(0.1);
    let make_plane = |n: [f32; 3]| -> [f32; 4] {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        let nx = n[0] / len;
        let ny = n[1] / len;
        let nz = n[2] / len;
        [nx, ny, nz, nx * cam_pos[0] + ny * cam_pos[1] + nz * cam_pos[2]]
    };
    [
        make_plane([forward[0] * tan_h + right[0], forward[1] * tan_h + right[1], forward[2] * tan_h + right[2]]),
        make_plane([forward[0] * tan_h - right[0], forward[1] * tan_h - right[1], forward[2] * tan_h - right[2]]),
        make_plane([forward[0] * tan_v + up[0], forward[1] * tan_v + up[1], forward[2] * tan_v + up[2]]),
        make_plane([forward[0] * tan_v - up[0], forward[1] * tan_v - up[1], forward[2] * tan_v - up[2]]),
    ]
}

fn aabb_outside_frustum(planes: &[[f32; 4]; 4], bmin: [f32; 3], bmax: [f32; 3]) -> bool {
    for p in planes {
        let px = if p[0] >= 0.0 { bmax[0] } else { bmin[0] };
        let py = if p[1] >= 0.0 { bmax[1] } else { bmin[1] };
        let pz = if p[2] >= 0.0 { bmax[2] } else { bmin[2] };
        if p[0] * px + p[1] * py + p[2] * pz < p[3] {
            return true;
        }
    }
    false
}
