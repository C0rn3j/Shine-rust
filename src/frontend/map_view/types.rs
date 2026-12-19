use std::path::Path;
use crate::renderer::formats::effector::{parse_ui_effector_body, EffectorScriptIndex};
use crate::renderer::formats::resource::{
    normalize_archive_texture_name, wall_sequence_frame,
    PolyBlendSpec, ShaderColorMode, ShaderWave, TexCoordMod, TexGenMode, TreeSpec,
    VertDecay, WaveDeformSpec,
};
use crate::renderer::formats::slv::CollisionData;
use crate::renderer::formats::slv_geometry::Vertex;
use super::gl::*;
use super::loader::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SurfaceBlend {
    Opaque,
    Cutout,
    VertDecay(VertDecay),
    Alpha(f32),
    Additive,
    AdditiveAlpha,
    Sky,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SkyLightningSpec {
    pub(super) effector_name: String,
    pub(super) distance: [f32; 2],
    pub(super) delay: [f32; 2],
    pub(super) snd_delay: [f32; 2],
    pub(super) snd_volume: [f32; 2],
}

#[derive(Debug)]
pub(super) struct SkyLightningRuntime {
    pub(super) texture: u32,
    pub(super) depth: f32,
    pub(super) size: f32,
    pub(super) spec: SkyLightningSpec,
    pub(super) next_flash_time: f32,
    pub(super) flash_end_time: f32,
    pub(super) dir: [f32; 3],
    pub(super) distance: f32,
    pub(super) rng: u32,
    pub(super) pending_thunder: Vec<(f32, f32)>,
}

impl SkyLightningRuntime {
    pub(super) fn new(texture: u32, depth: f32, size: f32, spec: SkyLightningSpec) -> Self {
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

    pub(super) fn next_f32(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.rng >> 8) & 0xffff) as f32 / 65535.0
    }

    pub(super) fn update(&mut self, time: f32) -> Option<([f32; 3], f32)> {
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
pub(super) struct SkyPreview {
    pub(super) faces: [u32; 6],
    pub(super) cloud: u32,
    pub(super) speed: f32,
    pub(super) depth: f32,
    pub(super) size: f32,
    pub(super) gradient: SkyGradient,
    pub(super) lightning: Option<std::cell::RefCell<SkyLightningRuntime>>,
}

pub(super) fn parse_two_floats_after(tokens: &[String], name: &str) -> Option<[f32; 2]> {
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

pub(super) fn sky_lightning_script(tokens: &[String]) -> Option<SkyLightningSpec> {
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

pub(super) fn sky_lightning_bolt_layer(tokens: &[String]) -> Option<(Vec<u8>, f32, f32)> {
    let map = tokens.windows(3).find(|w| w[0] == "map" && w[1] == "=")?;
    let tex = normalize_archive_texture_name(map[2].as_bytes())?;
    let number = |name: &str| tokens.windows(3).find(|w| w[0] == name && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    Some((tex, number("cloudsdepth").unwrap_or(2048.0), number("cloudssize").unwrap_or(1.0)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SkyGradient {
    pub(super) point: [f32; 2],
    pub(super) zones: [f32; 2],
    pub(super) colors: [[f32; 3]; 4],
}

pub(super) fn sky_vector(tokens: &[String], name: &str) -> Option<[f32; 3]> {
    let at = tokens.iter().position(|v| v == name)?;
    let v = tokens.get(at + 1..at + 6)?;
    if v[0] != "(" || v[4] != ")" { return None; }
    let values = [v[1].parse::<f32>().ok()?, v[2].parse::<f32>().ok()?, v[3].parse::<f32>().ok()?];
    values.iter().all(|v| v.is_finite()).then_some(values)
}

// Script-driven preview, not the original sky tessellation or lighting model.
pub(super) fn sky_script(tokens: &[String]) -> Option<(Vec<u8>, Vec<u8>, SkyGradient, f32, f32, f32)> {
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
pub(super) fn sky_gradient_color(gradient: SkyGradient, x: f32, y: f32) -> [f32; 3] {
    let distance = (x - gradient.point[0]).hypot(y - gradient.point[1]);
    let [a, b] = gradient.zones;
    let (i, t) = if distance <= a { (0, distance / a) }
        else if distance <= b { (1, (distance - a) / (b - a)) }
        else { (2, ((distance - b) / (16384.0 - b).max(1.0)).clamp(0.0, 1.0)) };
    std::array::from_fn(|c| gradient.colors[i][c] * (1.0 - t) + gradient.colors[i + 1][c] * t)
}

// DrawSkyAndCloudLayers uses +/-16384 local XY and the scripted depth;
// TransformSkyLocalPointToWorld scales these coordinates by 1/16.
pub(super) fn cloud_preview_quad(depth: f32, size: f32, speed: f32, time: f32) -> [([f32; 3], [f32; 2]); 4] {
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

pub(super) fn additive_blend_factors(blend: SurfaceBlend) -> Option<(u32, u32)> {
    match blend {
        SurfaceBlend::Additive => Some((GL_ONE, GL_ONE)),
        SurfaceBlend::AdditiveAlpha => Some((GL_SRC_ALPHA, GL_ONE)),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub(super) struct WallExtraLayer {
    pub(super) texture_id: u32,
    pub(super) animation: Option<(Vec<u32>, f32)>,
    pub(super) blend: crate::renderer::formats::resource::WallEffectBlend,
    pub(super) tint: [f32; 4],
    pub(super) tc_mods: Vec<TexCoordMod>,
    pub(super) tex_gen: TexGenMode,
    pub(super) rgb_mode: ShaderColorMode,
    pub(super) alpha_mode: ShaderColorMode,
}

pub(super) struct PatchSource {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) control: Vec<Vertex>,
    pub(super) grid_width: usize,
    pub(super) grid_height: usize,
    pub(super) row_lod_errors: Vec<f32>,
    pub(super) col_lod_errors: Vec<f32>,
    pub(super) radius: f32,
}

#[derive(Clone, Debug)]
pub(super) struct PortalCamera {
    pub(super) target_origin: [f32; 3],
    pub(super) target_angles: [f32; 3],
    pub(super) rotate_speed: f32,
}

pub(super) struct LoadedSurface {
    pub(super) texture_id: u32,
    pub(super) decal_texture_id: u32,
    pub(super) animation: Option<std::sync::Arc<WallAnimation>>,
    pub(super) lightmap_id: u32,
    pub(super) detail_texture_id: u32,
    pub(super) blend: SurfaceBlend,
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u32>,
    pub(super) mover: Option<usize>,
    pub(super) rotator: Option<usize>,
    pub(super) breakable: Option<usize>,
    pub(super) flare: Option<SurfaceFlare>,
    pub(super) decay_material: usize,
    pub(super) decay_max_z: f32,
    pub(super) center: [f32; 3],
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) overlay: Option<SurfaceOverlay>,
    pub(super) additive_env_layers: Vec<SurfaceOverlay>,
    pub(super) extra_wall_layers: Vec<WallExtraLayer>,
    pub(super) wave_deform: Option<WaveDeformSpec>,
    pub(super) base_tc_mod: Option<([f32; 2], f32)>,
    pub(super) tc_mods: Vec<TexCoordMod>,
    pub(super) tex_gen: TexGenMode,
    pub(super) rgb_wave: Option<ShaderWave>,
    pub(super) alpha_wave: Option<ShaderWave>,
    pub(super) rgb_mode: ShaderColorMode,
    pub(super) alpha_mode: ShaderColorMode,
    pub(super) tint: [f32; 4],
    pub(super) lava_animation: bool,
    pub(super) tesla_layers: Option<TeslaSurfaceLayers>,
    pub(super) fog: Option<BspFogVolume>,
    pub(super) patch_source: Option<PatchSource>,
    pub(super) cull_mode: u8,
    pub(super) texture_info: usize,
    pub(super) is_mirror: bool,
    pub(super) portal_camera: Option<PortalCamera>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FogWaveKind {
    Sin,
    Square,
    Triangle,
    SawTooth,
    InverseSawTooth,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct FogWave {
    pub(super) kind: FogWaveKind,
    pub(super) level: f32,
    pub(super) amp: f32,
    pub(super) phase: f32,
    pub(super) freq: f32,
}

impl FogWave {
    pub(super) fn eval(self, time_sec: f32) -> f32 {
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
pub(super) struct BspFogVolume {
    pub(super) min: [f32; 3],
    pub(super) max: [f32; 3],
    pub(super) color: [f32; 3],
    pub(super) density: f32,
    pub(super) axis: i32,
    pub(super) fog_gen: Option<FogWave>,
}

impl BspFogVolume {
    pub(super) fn plane(&self) -> ([f32; 3], f32) {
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
    pub(super) fn alpha(self, eye: [f32; 3], point: [f32; 3], high_quality: bool, time_sec: f32) -> f32 {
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

pub(super) fn parse_fog_effector_parms(tokens: &[String]) -> Option<([f32; 3], f32, i32, Option<FogWave>)> {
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

pub(super) fn parse_bsp_fog_volumes(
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
pub(super) struct TeslaSurfaceLayers {
    pub(super) base_opaque: Option<u32>,
    pub(super) use_lightmap_env: bool,
    pub(super) electric: [u32; 2],
    pub(super) grid: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TeslaScriptSpec {
    pub(super) base_opaque: Option<&'static str>,
    pub(super) use_lightmap_env: bool,
    pub(super) electric: [&'static str; 2],
    pub(super) grid: Option<&'static str>,
}

// Exact shipped tesla0..tesla7 shapes; unknown modifiers must not enter this preview.
pub(super) fn tesla_script_spec(tokens: &[String]) -> Option<TeslaScriptSpec> {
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
pub(super) fn tesla_uv(uv: [f32; 2], position: [f32; 3], layer: usize, time: f32) -> [f32; 2] {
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

pub(super) fn tesla_brightness(layer: usize, time: f32) -> f32 {
    if !time.is_finite() { return 0.0; }
    if layer == 0 { (time * 5.0).rem_euclid(1.0) }
    else { (time * std::f32::consts::TAU).sin().mul_add(0.5, 0.0).clamp(0.0, 1.0) }
}

#[derive(Clone, Copy)]
pub(super) struct SurfaceOverlay {
    pub(super) texture_id: u32,
    pub(super) alpha: f32,
    pub(super) scale: [f32; 2],
    pub(super) additive: bool,
    pub(super) turbulence: bool,
    pub(super) rotate_deg_per_sec: f32,
    pub(super) scroll: [f32; 2],
}

pub(super) struct WallAnimation {
    pub(super) frames: Vec<u32>,
    pub(super) frame_seconds: f32,
}

impl LoadedSurface {
    pub(super) fn texture_at(&self, time: f32) -> u32 {
        animated_wall_texture(self.texture_id, self.animation.as_deref(), time)
    }

    pub(super) fn is_portal_surface(&self) -> bool {
        self.is_mirror || self.portal_camera.is_some()
    }
}

pub(super) fn animated_wall_texture(base: u32, animation: Option<&WallAnimation>, time: f32) -> u32 {
    let Some(animation) = animation else { return base };
    let frame = wall_sequence_frame(time, animation.frame_seconds, animation.frames.len())
        .and_then(|i| animation.frames.get(i)).copied().unwrap_or(0);
    if frame != 0 { return frame; }
    if base != 0 { return base; }
    animation.frames.iter().copied().find(|&id| id != 0).unwrap_or(0)
}

// Eye-space Z becomes more negative with distance. This is only a
// surface-level approximation: intersecting polygons cannot be ordered here.
pub(super) fn sort_back_to_front<T>(items: &mut [(f32, T)]) {
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
}

pub(super) fn surface_eye_depth(center: [f32; 3], rotator: Option<&RotatingBrush>,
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
pub(super) struct BreakFlash {
    pub(super) texture_id: u32,
    pub(super) center: [f32; 3],
    pub(super) color: [f32; 3],
    pub(super) scale: f32,
    pub(super) start_time: f32,
}

pub(super) const BREAK_FLASH_SECONDS: f32 = 0.12;

#[derive(Clone, Debug, Default)]
pub(super) struct ImpactAnimSet {
    pub(super) explode: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) plasma: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) smoke: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) blood: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) oil: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) beam_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) beam_mgun: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) beam_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) proj_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) proj_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) hb_fly_trail: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) hb_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) hb_wave: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) rocket_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) grenade_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) rocket_sprays: Vec<(ParticleSprayConfig, u32)>,
    pub(super) grenade_sprays: Vec<(ParticleSprayConfig, u32)>,
    pub(super) bullet_sparks: Vec<(ParticleSprayConfig, u32)>,
    pub(super) sonic_cloud: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) sonic_preshot: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) mark_bullet: u32,
    pub(super) mark_burn: u32,
    pub(super) mark_blood: Vec<u32>,
    pub(super) mark_oil: Vec<u32>,
    pub(super) mark_blood_flow: u32,
    pub(super) mark_oil_flow: u32,
    pub(super) mark_hb: u32,
    pub(super) mark_shadow: u32,
    pub(super) mark_wake: u32,
    pub(super) water_bubble: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) shock_wave: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) tele_out: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) player_spawn: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) screen_blood: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) blood_trail: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) pulser_ribbon: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) friend_sprite: Option<(PolyBlendSpec, Vec<u32>)>,
}

#[derive(Clone, Debug)]
pub(super) struct SurfaceMarkPoly {
    pub(super) mover: Option<usize>,
    pub(super) rotator: Option<usize>,
    pub(super) verts: Vec<([f32; 3], [f32; 2])>,
}

#[derive(Clone, Debug)]
pub(super) struct SurfaceMark {
    pub(super) origin: [f32; 3],
    pub(super) polygons: Vec<SurfaceMarkPoly>,
    pub(super) tex_id: u32,
    pub(super) color: [f32; 4],
    pub(super) spawn_time: f32,
    pub(super) lifetime: f32,
    pub(super) fade_alpha_only: bool,
}

/// Surface-oriented expanding ring spawned by HyperBlaster impact (`HBExpWave.ses`,
/// `ClientSpawnSpriteEffectAndSound` `0x10017e20`: media `0x28`, flags `0x272`,
/// `nSprite_kind = 2`, duration `0.25s`, start radius `1..5`, growth `7 u/frame` ≈ `420 u/s`).
#[derive(Clone, Debug)]
pub(super) struct ExpandingSurfaceWave {
    pub(super) origin: [f32; 3],
    pub(super) normal: [f32; 3],
    pub(super) rot_angle: f32,
    pub(super) tex_id: u32,
    pub(super) start_time: f32,
    pub(super) duration: f32,
    pub(super) start_radius: f32,
    pub(super) grow_per_sec: f32,
    pub(super) color: [f32; 4],
}

#[derive(Clone, Debug)]
pub(super) struct SunFlareRenderEntry {
    pub(super) texture: u32,
    pub(super) location: f32,
    pub(super) scale: f32,
    pub(super) color: [f32; 4],
}

#[derive(Clone, Debug)]
pub(super) struct MovingWorldEffect {
    pub(super) inst: PolyBlendInstance,
    pub(super) vel: Option<[f32; 3]>,
}

#[derive(Clone, Debug)]
pub(super) struct CurvedSpriteEffect {
    pub(super) p0: [f32; 3],
    pub(super) p3: [f32; 3],
    pub(super) p1: [f32; 3],
    pub(super) p2: [f32; 3],
    pub(super) v1: [f32; 3],
    pub(super) v2: [f32; 3],
    pub(super) start_time: f32,
    pub(super) duration: f32,
    pub(super) radius: f32,
    pub(super) radius_rate: f32,
    pub(super) color: [f32; 4],
    pub(super) frames: Vec<u32>,
    pub(super) blend_src: u32,
    pub(super) blend_dst: u32,
    pub(super) flags: u32,
    pub(super) u_scale: f32,
}

/// Direction table from `ShineEng.dll` `0x1016e15c..0x1016e3b4` (`ClientSpawnDirectionalMovingEffectObjects`).
/// 26 radial probe directions used by `VolumeBuhhTraceRadialSamples` (`0x10060cb0`,
/// table `0x10177298..0x101773d0` in `ShineEng.dll`).
pub(super) const VOLUME_BUHH_DIRS: [[f32; 3]; 26] = [
    [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0],
    [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [1.0, 1.0, 1.0], [-1.0, -1.0, -1.0],
    [-1.0, 1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, -1.0, 1.0],
    [-1.0, 1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, 0.0], [1.0, 0.0, 1.0],
    [0.0, 1.0, 1.0], [-1.0, 1.0, 0.0], [1.0, -1.0, 0.0], [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0], [0.0, -1.0, 1.0], [0.0, 1.0, -1.0], [-1.0, -1.0, 0.0],
    [-1.0, 0.0, -1.0], [0.0, -1.0, -1.0],
];

pub(super) const SHOCKWAVE_DIRS: [[f32; 3]; 50] = [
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
pub(super) struct PolyBlendInstance {
    pub(super) origin: [f32; 3],
    pub(super) end_origin: Option<[f32; 3]>,
    pub(super) spec: PolyBlendSpec,
    pub(super) frames: Vec<u32>,
    pub(super) start_time: f32,
    pub(super) is_sky: bool,
    pub(super) sky_sun_dir: bool,
    pub(super) attached_lift: Option<usize>,
    pub(super) attached_rotator: Option<usize>,
    pub(super) targetname: Option<String>,
    pub(super) enabled: bool,
    pub(super) fade_alpha: std::cell::Cell<f32>,
}

pub(super) unsafe fn draw_poly_blend_instance(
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

    let depth_fade = inst.fade_alpha.get();
    if depth_fade <= 0.001 {
        return;
    }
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

    color[0] *= depth_fade;
    color[1] *= depth_fade;
    color[2] *= depth_fade;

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
                let raw_perp = [
                    dir[1] * up[2] - dir[2] * up[1],
                    dir[2] * up[0] - dir[0] * up[2],
                    dir[0] * up[1] - dir[1] * up[0],
                ];
                let plen = (raw_perp[0] * raw_perp[0] + raw_perp[1] * raw_perp[1] + raw_perp[2] * raw_perp[2]).sqrt();
                let perp = if plen > 1e-4 {
                    [raw_perp[0] / plen, raw_perp[1] / plen, raw_perp[2] / plen]
                } else {
                    right
                };
                // `gfx/pulser_ray_side` is a horizontal beam stripe (u along beam length, v across width).
                glTexCoord2f(0.0, 0.0);
                glVertex3f(center[0] + perp[0] * w, center[1] + perp[1] * w, center[2] + perp[2] * w);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(center[0] - perp[0] * w, center[1] - perp[1] * w, center[2] - perp[2] * w);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(end[0] - perp[0] * h, end[1] - perp[1] * h, end[2] - perp[2] * h);
                glTexCoord2f(1.0, 0.0);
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
pub(super) struct TreeMesh {
    pub(super) origin: [f32; 3],
    pub(super) bark_tex: u32,
    pub(super) leaf_tex: u32,
    pub(super) bark_tris: Vec<([f32; 3], [f32; 2])>,
    pub(super) leaf_tris: Vec<([f32; 3], [f32; 2])>,
    pub(super) attached_lift: Option<usize>,
    pub(super) attached_rotator: Option<usize>,
}

pub(super) fn build_procedural_tree(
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
    pub(super) fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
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
    pub(super) fn xform_pt(m: &Mat4, p: [f32; 3], origin: [f32; 3], s: f32) -> [f32; 3] {
        [
            origin[0] + (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) * s,
            origin[1] + (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) * s,
            origin[2] + (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) * s,
        ]
    }
    pub(super) fn rot_axis_scale(ax: [f32; 2], angle_deg: f32, sc: f32) -> Mat4 {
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
    pub(super) fn emit_ring_quads(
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
    pub(super) fn emit_tip_leaves(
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
    pub(super) fn build_branch(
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
pub(super) struct SurfaceFlare {
    pub(super) texture_id: u32,
    pub(super) center: [f32; 3],
    pub(super) normal: [f32; 3],
    pub(super) offset: f32,
    pub(super) emit_point: bool,
    pub(super) scale: f32,
    pub(super) color: [f32; 3],
    pub(super) light_style: Option<i32>,
    pub(super) breakable_light_style: Option<i32>,
    pub(super) no_break: bool,
    pub(super) fade_start_time: f32,
    pub(super) fade_end_time: f32,
    pub(super) fade_alpha: std::cell::Cell<f32>,
    pub(super) attached_lift: Option<usize>,
    pub(super) attached_rotator: Option<usize>,
    pub(super) targetname: Option<String>,
    pub(super) enabled: bool,
}

#[derive(Clone, Debug)]
pub(super) struct TeleporterParticle {
    pub(super) origin: [f32; 3],
    pub(super) position: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) color: [f32; 4],
    pub(super) color_delta: [f32; 4],
    pub(super) size: f32,
    pub(super) size_delta: f32,
    pub(super) life_remaining: i32,
}

#[derive(Clone, Debug)]
pub(super) struct TeleporterSpray {
    pub(super) emitter_origin: [f32; 3],
    pub(super) particles: Vec<TeleporterParticle>,
    pub(super) rng: u32,
    pub(super) accum_dt: f32,
}

impl TeleporterSpray {
    pub(super) fn new(emitter_origin: [f32; 3], seed: u32) -> Self {
        Self {
            emitter_origin,
            particles: Vec::with_capacity(22),
            rng: seed.max(1),
            accum_dt: 0.0,
        }
    }

    pub(super) fn next_signed(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x & 0x7fff) as f32 / 16383.5) - 1.0
    }

    pub(super) fn spawn_one(&mut self) {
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
    pub(super) fn step(&mut self, dt: f32, time_sec: f32) {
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
pub(super) enum ParticleSprayMode {
    Points,
    Lines,
    PolySegs,
    Polygons,
    Beam,
}

#[derive(Clone, Debug)]
pub(super) struct ParticleStageConfig {
    pub(super) mode: ParticleSprayMode,
    pub(super) smooth: bool,
    pub(super) yaw: f32,
    pub(super) var_yaw: f32,
    pub(super) pitch: f32,
    pub(super) var_pitch: f32,
    pub(super) speed: f32,
    pub(super) var_speed: f32,
    pub(super) life: i32,
    pub(super) var_life: i32,
    pub(super) start_color: [f32; 4],
    pub(super) var_start_color: [f32; 4],
    pub(super) end_color: [f32; 4],
    pub(super) var_end_color: [f32; 4],
    pub(super) force: [f32; 3],
    pub(super) size: f32,
    pub(super) start_size: f32,
    pub(super) var_start_size: f32,
    pub(super) end_size: f32,
    pub(super) var_end_size: f32,
    pub(super) segm_offs: f32,
    pub(super) segms_max: usize,
}

impl Default for ParticleStageConfig {
    fn default() -> Self {
        Self {
            mode: ParticleSprayMode::Points,
            smooth: false,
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
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ParticleCollidePlane {
    pub(super) plane_axis: [f32; 3],
    pub(super) plane_offset: [f32; 3],
    pub(super) num_sparks: usize,
    pub(super) sparks: ParticleStageConfig,
}

#[derive(Clone, Debug)]
pub(super) struct ParticleSprayConfig {
    pub(super) mode: ParticleSprayMode,
    pub(super) smooth: bool,
    pub(super) start_pos: [f32; 3],
    pub(super) var_start_pos: [f32; 3],
    pub(super) total_particles: usize,
    pub(super) emits: i32,
    pub(super) var_emits: i32,
    pub(super) yaw: f32,
    pub(super) var_yaw: f32,
    pub(super) pitch: f32,
    pub(super) var_pitch: f32,
    pub(super) speed: f32,
    pub(super) var_speed: f32,
    pub(super) life: i32,
    pub(super) var_life: i32,
    pub(super) start_color: [f32; 4],
    pub(super) var_start_color: [f32; 4],
    pub(super) end_color: [f32; 4],
    pub(super) var_end_color: [f32; 4],
    pub(super) force: [f32; 3],
    pub(super) size: f32,
    pub(super) start_size: f32,
    pub(super) var_start_size: f32,
    pub(super) end_size: f32,
    pub(super) var_end_size: f32,
    pub(super) segm_offs: f32,
    pub(super) segms_max: usize,
    pub(super) collide_plane: Option<ParticleCollidePlane>,
    pub(super) emitter_life: Option<f32>,
    pub(super) texture_name: Option<Vec<u8>>,
    pub(super) blend_src: u32,
    pub(super) blend_dst: u32,
}

#[derive(Clone, Debug)]
pub(super) struct SprayParticle {
    pub(super) origin: [f32; 3],
    pub(super) position: [f32; 3],
    pub(super) prev_position: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) color: [f32; 4],
    pub(super) prev_color: [f32; 4],
    pub(super) color_delta: [f32; 4],
    pub(super) size: f32,
    pub(super) size_delta: f32,
    pub(super) life_remaining: i32,
    pub(super) is_spark: bool,
}

#[derive(Clone, Debug)]
pub(super) struct ParticleSprayInstance {
    pub(super) emitter_origin: [f32; 3],
    pub(super) entity_yaw_deg: f32,
    pub(super) config: ParticleSprayConfig,
    pub(super) texture_id: u32,
    pub(super) particles: Vec<SprayParticle>,
    pub(super) rng: u32,
    pub(super) accum_dt: f32,
    /// Seconds of emission left for one-shot bursts (`None` = emit forever).
    pub(super) emit_remaining: Option<f32>,
    /// Total lifetime particle emission cap (`Some(total_particles)` when `Life < 0`).
    pub(super) max_total_emits: Option<usize>,
    pub(super) emitted_total: usize,
    /// Orientation frame (forward, right, up) for sprays aimed along a surface normal.
    pub(super) basis: Option<[[f32; 3]; 3]>,
    /// Start time of an attached dynamic light (`dwEffects & 0x100` in `ClientUpdateAndQueueSnapshotObject`).
    pub(super) dlight_start_time: Option<f32>,
    pub(super) base_origin: [f32; 3],
    pub(super) attached_lift: Option<usize>,
    pub(super) attached_rotator: Option<usize>,
    pub(super) targetname: Option<String>,
    pub(super) enabled: bool,
}

impl ParticleSprayInstance {
    pub(super) fn new(emitter_origin: [f32; 3], entity_yaw_deg: f32, config: ParticleSprayConfig, seed: u32) -> Self {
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

    pub(super) fn finished(&self) -> bool {
        let done_emitting = self.emit_remaining.is_some_and(|r| r <= 0.0)
            || self.max_total_emits.is_some_and(|m| self.emitted_total >= m);
        done_emitting && self.particles.is_empty()
    }

    pub(super) fn next_signed(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x & 0x7fff) as f32 / 16383.5) - 1.0
    }

    pub(super) fn spawn_one(&mut self) {
        let primary_count = self.particles.iter().filter(|p| !p.is_spark).count();
        if primary_count >= self.config.total_particles {
            return;
        }
        let local_origin: [f32; 3] = std::array::from_fn(|i| {
            self.config.start_pos[i] + self.next_signed() * self.config.var_start_pos[i]
        });
        let origin = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| {
                f[i] * local_origin[0] + r[i] * local_origin[1] + u[i] * local_origin[2]
            }),
            None => {
                let (sy, cy) = self.entity_yaw_deg.to_radians().sin_cos();
                [
                    local_origin[0] * cy - local_origin[1] * sy,
                    local_origin[0] * sy + local_origin[1] * cy,
                    local_origin[2],
                ]
            }
        };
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
            is_spark: false,
        });
    }

    fn spawn_spark(&mut self, hit_pos: [f32; 3], stage: &ParticleStageConfig, max_sparks: usize) {
        let spark_count = self.particles.iter().filter(|p| p.is_spark).count();
        if spark_count >= max_sparks {
            return;
        }
        let pitch_deg = -(stage.pitch + self.next_signed() * stage.var_pitch);
        let base_yaw = if self.basis.is_some() { 0.0 } else { self.entity_yaw_deg };
        let yaw_deg = base_yaw + stage.yaw + self.next_signed() * stage.var_yaw;
        let (sp, cp) = pitch_deg.to_radians().sin_cos();
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        let speed = stage.speed + self.next_signed() * stage.var_speed;
        let local = [cp * cy * speed, cp * sy * speed, -sp * speed];
        let velocity = match self.basis {
            Some([f, r, u]) => std::array::from_fn(|i| f[i] * local[0] + r[i] * local[1] + u[i] * local[2]),
            None => local,
        };
        let life = (stage.life as f32 + self.next_signed() * stage.var_life as f32)
            .round()
            .max(1.0) as i32;
        let inv_life = 1.0 / life as f32;
        let start_color = std::array::from_fn(|i| {
            (stage.start_color[i] + self.next_signed() * stage.var_start_color[i])
                .clamp(0.0, 1.0)
        });
        let end_color: [f32; 4] = std::array::from_fn(|i| {
            (stage.end_color[i] + self.next_signed() * stage.var_end_color[i])
                .clamp(0.0, 1.0)
        });
        let color_delta = std::array::from_fn(|i| (end_color[i] - start_color[i]) * inv_life);
        let start_size = (stage.start_size + self.next_signed() * stage.var_start_size).max(0.0);
        let end_size = (stage.end_size + self.next_signed() * stage.var_end_size).max(0.0);
        let size_delta = (end_size - start_size) * inv_life;
        self.particles.push(SprayParticle {
            origin: hit_pos,
            position: hit_pos,
            prev_position: hit_pos,
            velocity,
            color: start_color,
            prev_color: start_color,
            color_delta,
            size: start_size,
            size_delta,
            life_remaining: life,
            is_spark: true,
        });
    }

    /// Fixed 60 Hz step matching `RendOGL` `SpawnParticleFromPool` + `UpdateParticleAndHandleCollision`.
    pub(super) fn step(&mut self, dt: f32) {
        const TICK_SEC: f32 = 1.0 / 60.0;
        self.accum_dt = (self.accum_dt + dt).min(0.25);
        while self.accum_dt >= TICK_SEC {
            self.accum_dt -= TICK_SEC;
            let mut pending_sparks: Vec<[f32; 3]> = Vec::new();
            let mut idx = 0;
            while idx < self.particles.len() {
                let p = &mut self.particles[idx];
                if p.life_remaining <= 0 {
                    self.particles.swap_remove(idx);
                    continue;
                }
                let force = if p.is_spark {
                    self.config
                        .collide_plane
                        .as_ref()
                        .map_or(self.config.force, |c| c.sparks.force)
                } else {
                    self.config.force
                };
                p.prev_position = p.position;
                for axis in 0..3 {
                    p.origin[axis] += p.velocity[axis];
                    p.velocity[axis] += force[axis];
                }
                p.position = p.origin;
                p.prev_color = p.color;
                for c in 0..4 {
                    p.color[c] += p.color_delta[c];
                }
                p.size = (p.size + p.size_delta).max(0.0);
                p.life_remaining -= 1;

                if !p.is_spark
                    && let Some(ref collide) = self.config.collide_plane
                {
                    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                    let plane_d = dot(collide.plane_offset, collide.plane_axis);
                    let prev_dist = dot(p.prev_position, collide.plane_axis) - plane_d;
                    let curr_dist = dot(p.position, collide.plane_axis) - plane_d;
                    if prev_dist >= 0.0 && curr_dist <= 0.0 {
                        let denom = prev_dist - curr_dist;
                        let hit_pos = if denom != 0.0 {
                            let t = (prev_dist - 0.1) / denom;
                            std::array::from_fn(|k| {
                                (p.prev_position[k] - p.position[k]) * t + p.position[k]
                            })
                        } else {
                            p.position
                        };
                        p.position = hit_pos;
                        p.life_remaining = 0;
                        for _ in 0..collide.num_sparks {
                            pending_sparks.push(hit_pos);
                        }
                    }
                }
                idx += 1;
            }
            if let Some(collide) = self.config.collide_plane.clone() {
                let max_sparks = self.config.total_particles * collide.num_sparks.max(1);
                for hit_pos in pending_sparks {
                    self.spawn_spark(hit_pos, &collide.sparks, max_sparks);
                }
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
            let mut primary_count = self.particles.iter().filter(|p| !p.is_spark).count();
            for _ in 0..emits {
                if primary_count >= self.config.total_particles {
                    break;
                }
                self.spawn_one();
                primary_count += 1;
            }
        }
    }
}

pub(super) fn parse_particle_spray_config(tokens: &[String]) -> Option<ParticleSprayConfig> {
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
        collide_plane: None,
        emitter_life: None,
        texture_name: effector.texture_name.clone(),
        blend_src,
        blend_dst,
    };

    pub(super) fn read_scalar(tokens: &[String], i: &mut usize) -> Option<f32> {
        if tokens.get(*i + 1).map(String::as_str) == Some("=") {
            *i += 2;
        } else {
            *i += 1;
        }
        tokens.get(*i)?.parse::<f32>().ok().filter(|v| v.is_finite())
    }
    pub(super) fn read_vec3(tokens: &[String], i: &mut usize) -> Option<[f32; 3]> {
        if tokens.get(*i + 1).map(String::as_str) != Some("(") {
            return None;
        }
        let x = tokens.get(*i + 2)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let y = tokens.get(*i + 3)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let z = tokens.get(*i + 4)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        *i += 5;
        Some([x, y, z])
    }
    pub(super) fn read_vec4(tokens: &[String], i: &mut usize) -> Option<[f32; 4]> {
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

    pub(super) fn parse_stage_block(st: &[String], open_idx: usize) -> (ParticleStageConfig, bool, usize) {
        let mut stage = ParticleStageConfig::default();
        let mut has_mode = false;
        let mut j = open_idx + 1;
        let mut depth = 1usize;
        while j < st.len() && depth > 0 {
            let pt = st[j].as_str();
            if pt == "(" { depth += 1; }
            else if pt == ")" { depth -= 1; }
            else if depth == 1 {
                if pt.eq_ignore_ascii_case("points") {
                    stage.mode = ParticleSprayMode::Points;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("lines") {
                    stage.mode = ParticleSprayMode::Lines;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("polysegs") {
                    stage.mode = ParticleSprayMode::PolySegs;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("polygons") {
                    stage.mode = ParticleSprayMode::Polygons;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("beam") {
                    stage.mode = ParticleSprayMode::Beam;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("smooth") {
                    stage.smooth = true;
                } else if pt.eq_ignore_ascii_case("yaw") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.yaw = v; }
                } else if pt.eq_ignore_ascii_case("varyaw") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_yaw = v; }
                } else if pt.eq_ignore_ascii_case("pitch") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.pitch = v; }
                } else if pt.eq_ignore_ascii_case("varpitch") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_pitch = v; }
                } else if pt.eq_ignore_ascii_case("speed") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.speed = v; }
                } else if pt.eq_ignore_ascii_case("varspeed") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_speed = v; }
                } else if pt.eq_ignore_ascii_case("life") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.life = v.round().max(1.0) as i32; }
                } else if pt.eq_ignore_ascii_case("varlife") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_life = v.round().max(0.0) as i32; }
                } else if pt.eq_ignore_ascii_case("startcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.start_color = v; }
                } else if pt.eq_ignore_ascii_case("varstartcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.var_start_color = v; }
                } else if pt.eq_ignore_ascii_case("endcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.end_color = v; }
                } else if pt.eq_ignore_ascii_case("varendcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.var_end_color = v; }
                } else if pt.eq_ignore_ascii_case("force") {
                    if let Some(v) = read_vec3(st, &mut j) { stage.force = v; }
                } else if pt.eq_ignore_ascii_case("size") {
                    if let Some(v) = read_scalar(st, &mut j) {
                        stage.size = v.max(0.5);
                        stage.start_size = v.max(0.0);
                        stage.end_size = v.max(0.0);
                    }
                } else if pt.eq_ignore_ascii_case("startsize") {
                    if let Some(v) = read_scalar(st, &mut j) {
                        stage.size = v.max(0.5);
                        stage.start_size = v.max(0.0);
                    }
                } else if pt.eq_ignore_ascii_case("varstartsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_start_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("endsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.end_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("varendsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_end_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("segmoffs") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.segm_offs = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("segmsmax") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.segms_max = v.round().max(1.0) as usize; }
                }
            }
            j += 1;
        }
        (stage, has_mode, j)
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
            let (stage, has_mode, next_i) = parse_stage_block(st, i + 1);
            if has_mode {
                has_supported_mode = true;
            }
            cfg.mode = stage.mode;
            cfg.smooth = stage.smooth;
            cfg.yaw = stage.yaw;
            cfg.var_yaw = stage.var_yaw;
            cfg.pitch = stage.pitch;
            cfg.var_pitch = stage.var_pitch;
            cfg.speed = stage.speed;
            cfg.var_speed = stage.var_speed;
            cfg.life = stage.life;
            cfg.var_life = stage.var_life;
            cfg.start_color = stage.start_color;
            cfg.var_start_color = stage.var_start_color;
            cfg.end_color = stage.end_color;
            cfg.var_end_color = stage.var_end_color;
            cfg.force = stage.force;
            cfg.size = stage.size;
            cfg.start_size = stage.start_size;
            cfg.var_start_size = stage.var_start_size;
            cfg.end_size = stage.end_size;
            cfg.var_end_size = stage.var_end_size;
            cfg.segm_offs = stage.segm_offs;
            cfg.segms_max = stage.segms_max;
            i = next_i;
            continue;
        } else if tok.eq_ignore_ascii_case("collide")
            && st.get(i + 1).is_some_and(|s| s.eq_ignore_ascii_case("plane"))
            && st.get(i + 2).map(String::as_str) == Some("(")
        {
            let mut plane = ParticleCollidePlane {
                plane_axis: [0.0, 0.0, -1.0],
                plane_offset: [0.0, 0.0, 0.0],
                num_sparks: 4,
                sparks: ParticleStageConfig::default(),
            };
            let mut j = i + 3;
            let mut depth = 1usize;
            while j < st.len() && depth > 0 {
                let ct = st[j].as_str();
                if ct == "(" { depth += 1; }
                else if ct == ")" { depth -= 1; }
                else if depth == 1 {
                    if ct.eq_ignore_ascii_case("planeaxis") {
                        if let Some(v) = read_vec3(st, &mut j) { plane.plane_axis = v; }
                    } else if ct.eq_ignore_ascii_case("planeoffs") {
                        if let Some(v) = read_vec3(st, &mut j) { plane.plane_offset = v; }
                    } else if ct.eq_ignore_ascii_case("numsparks") {
                        if let Some(v) = read_scalar(st, &mut j) { plane.num_sparks = v.round().max(0.0) as usize; }
                    } else if ct.eq_ignore_ascii_case("sparks") && st.get(j + 1).map(String::as_str) == Some("(") {
                        let (sparks_stage, _, next_j) = parse_stage_block(st, j + 1);
                        plane.sparks = sparks_stage;
                        j = next_j;
                        continue;
                    }
                }
                j += 1;
            }
            cfg.collide_plane = Some(plane);
            i = j;
            continue;
        }
        i += 1;
    }

    has_supported_mode.then_some(cfg)
}
#[derive(Clone, Debug)]
pub(super) struct LightStyleState {
    pub(super) style_index: i32,
    pub(super) targetname: Option<String>,
    pub(super) on: bool,
}

#[derive(Clone, Debug)]
pub(super) struct TargetSpeaker {
    pub(super) origin: [f32; 3],
    pub(super) noises: Vec<String>,
    pub(super) volume: f32,
    pub(super) attenuation: f32,
    pub(super) tradius: f32,
    pub(super) randomwait: f32,
    pub(super) spawnflags: u32,
    pub(super) next_play_time: f32,
    pub(super) last_index: Option<usize>,
    pub(super) rng: u32,
    pub(super) pvs_gated: bool,
}

#[derive(Clone, Debug)]
pub(super) struct BreakableBrush {
    pub(super) model: usize,
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) health: f32,
    pub(super) max_health: f32,
    pub(super) respawn_time: f32,
    pub(super) respawn_timer: f32,
    pub(super) debris_count: usize,
    pub(super) target: Option<String>,
    pub(super) sound_start: Option<String>,
    pub(super) broken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DebrisKind {
    Debris,
    Cartridge,
    Gib(usize),
    RobotGib(usize),
}

#[derive(Clone, Debug)]
pub(super) struct DebrisFragment {
    pub(super) kind: DebrisKind,
    pub(super) pos: [f32; 3],
    pub(super) vel: [f32; 3],
    pub(super) angles: [f32; 3],
    pub(super) avel: [f32; 3],
    pub(super) ttl: f32,
    pub(super) trail_accum: f32,
    pub(super) bounced_once: bool,
}

#[derive(Clone, Debug)]
pub(super) struct SmokeTrailPuff {
    pub(super) pos: [f32; 3],
    pub(super) radius: f32,
    pub(super) angle_rad: f32,
    pub(super) start_time: f32,
    pub(super) end_time: f32,
    pub(super) alpha: f32,
    pub(super) is_bubble: bool,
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
pub(super) const BOT_RESPAWN_DELAY: f32 = 2.0;
// ServerProcessClientMoveCommand passes this mask to player movement.
pub(super) const CONTENTS_SOLID_MASK: u32 = 0x0201_0103;
pub(super) const CONTENTS_LAVA: u32 = 0x8;
pub(super) const CONTENTS_SLIME: u32 = 0x10;
pub(super) const CONTENTS_WATER: u32 = 0x20;
pub(super) const CONTENTS_LIQUID_MASK: u32 = CONTENTS_LAVA | CONTENTS_SLIME | CONTENTS_WATER;
pub(super) const CONTENTS_LADDER: u32 = 0x2000_0000;
pub(super) const SURF_NODRAW: u32 = 0x80;

// ServerObjectGetCollisionModel builds a six-plane hull for non-BSP
// objects. Keep the native player's existing one-unit vertical inset for the
// moving box; the target uses its full standing bounds.
pub(super) fn trace_actor_box(start: [f32; 3], end: [f32; 3], feet: [f32; 3])
    -> Option<crate::renderer::formats::slv::BrushTrace>
{
    trace_box_against_actor(start, end, feet,
        [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0],
        [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0])
}

pub(super) fn trace_box_against_actor(start: [f32; 3], end: [f32; 3], feet: [f32; 3],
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

pub(super) fn nearest_projectile_actor(start: [f32; 3], end: [f32; 3], wall_fraction: f32,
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
pub(super) struct GravityTrigger {
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) gravity: f32,
    pub(super) active: bool,
    pub(super) targetname: Option<String>,
}

/// Preview of moving func_door brushes.
/// Timing and obstruction handling are approximations, not an engine port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct MoverSoundSet {
    pub(super) sound_start: Option<String>,
    pub(super) sound_run: Option<String>,
    pub(super) sound_stop: Option<String>,
    pub(super) sound_idle: Option<String>,
}

pub(super) fn parse_mover_sounds(ent: &ParsedEntity<'_>, use_door_defaults: bool) -> MoverSoundSet {
    // InitializeDoorEntityOnSpawn (0x1006f970) treats "none" (case-insensitive) as an explicit
    // silence override that suppresses the g_usedefaultMGMsounds fallback.
    let pick = |keys: &[&str], default: Option<&str>| -> Option<String> {
        if let Some(raw) = keys.iter().find_map(|k| ent.get(k)) {
            let trimmed = raw.trim();
            if trimmed.eq_ignore_ascii_case("none") {
                return None;
            }
            if let Some(sound) = normalize_speaker_sound(trimmed) {
                return Some(sound);
            }
        }
        use_door_defaults.then(|| default.map(str::to_string)).flatten()
    };
    let sound_start = pick(&["startsound", "sound_start"], Some("elevator/fast_platf_start.wav"));
    let sound_run = pick(&["runsound", "sound", "sound_run"], Some("elevator/fast_platf_go.wav"));
    let sound_stop = pick(&["stopsound", "sound_stop", "sound_end"], Some("elevator/fast_platf_end.wav"));
    let sound_idle = pick(&["staysound", "staisound", "sound_idle"], None);
    MoverSoundSet { sound_start, sound_run, sound_stop, sound_idle }
}

#[derive(Clone, Debug, Default)]
pub(super) struct AreaPortalGraph {
    pub(super) num_areas: usize,
    pub(super) connections: Vec<i32>,
    pub(super) area_flood: Vec<usize>,
}

impl AreaPortalGraph {
    pub(super) fn from_leaves(leaves: &[crate::renderer::formats::slv::Leaf]) -> Self {
        let num_areas = leaves.iter().map(|l| l.area).filter(|&a| a >= 0).max().map_or(0, |m| m as usize + 1);
        let mut graph = Self {
            num_areas,
            connections: vec![0; num_areas * num_areas],
            area_flood: vec![0; num_areas],
        };
        graph.rebuild_flood();
        graph
    }

    pub(super) fn rebuild_flood(&mut self) {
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

    pub(super) fn set_portal(&mut self, a: usize, b: usize, open: bool) {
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

    pub(super) fn areas_connected(&self, a: i32, b: i32) -> bool {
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

pub(super) fn collect_box_areas(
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
pub(super) struct TrainWaypoint {
    pub(super) pos: [f32; 3],
    pub(super) wait: f32,
    pub(super) teleport: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Lift {
    pub(super) targetname: Option<String>,
    pub(super) target: Option<String>,
    pub(super) spawnflags: u32,
    pub(super) first_node: i32,
    pub(super) initial_bounds_min: [f32; 3],
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) trigger_min: [f32; 3],
    pub(super) trigger_max: [f32; 3],
    pub(super) distance: f32,
    pub(super) direction: [f32; 3],
    pub(super) automatic: bool,
    pub(super) speed: f32,
    pub(super) offset: f32,
    pub(super) phase: LiftPhase,
    pub(super) sounds: MoverSoundSet,
    pub(super) waypoints: Vec<TrainWaypoint>,
    pub(super) waypoint_idx: usize,
    pub(super) waypoint_wait: f32,
    pub(super) portal_areas: Option<(usize, usize)>,
    pub(super) portal_open: bool,
}

impl Lift {
    pub(super) fn translation(&self) -> [f32; 3] {
        [
            (self.bounds_min[0] - self.initial_bounds_min[0]) + self.direction[0] * self.offset,
            (self.bounds_min[1] - self.initial_bounds_min[1]) + self.direction[1] * self.offset,
            (self.bounds_min[2] - self.initial_bounds_min[2]) + self.direction[2] * self.offset,
        ]
    }
}

// Preview: timing, pushing and damage are approximate.
#[derive(Clone, Debug)]
pub(super) struct RotatingBrush {
    pub(super) targetname: Option<String>,
    pub(super) origin: [f32; 3],
    pub(super) axis: [f32; 3],
    pub(super) speed: f32,
    pub(super) starts_on: bool,
    pub(super) active: bool,
    pub(super) base_angle: f32,
    pub(super) changed_at: f32,
    pub(super) damage: i32,
    pub(super) first_node: i32,
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) sounds: MoverSoundSet,
    pub(super) door_target_angle: Option<f32>,
    pub(super) door_wait: f32,
    pub(super) door_phase: LiftPhase,
    pub(super) door_angle: f32,
    pub(super) door_automatic: bool,
    pub(super) trigger_min: [f32; 3],
    pub(super) trigger_max: [f32; 3],
    pub(super) portal_areas: Option<(usize, usize)>,
    pub(super) portal_open: bool,
}

impl RotatingBrush {
    pub(super) fn angle(&self, time: f32) -> f32 {
        if self.door_target_angle.is_some() {
            return self.door_angle;
        }
        let elapsed = if self.active && time.is_finite() { (time - self.changed_at).max(0.0) } else { 0.0 };
        ((self.base_angle as f64 + elapsed as f64 * self.speed as f64) % 360.0) as f32
    }

    pub(super) fn toggle(&mut self, time: f32) {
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

    pub(super) fn transform_point(&self, p: [f32; 3], time: f32) -> [f32; 3] {
        let p = self.rotate_vector(p, time, false);
        std::array::from_fn(|i| self.origin[i] + p[i])
    }

    pub(super) fn rotate_vector(&self, p: [f32; 3], time: f32, inverse: bool) -> [f32; 3] {
        let angle = self.angle(time) * if inverse { -1.0 } else { 1.0 };
        let (s, c) = angle.to_radians().sin_cos();
        let [x, y, z] = self.axis;
        let dot = x*p[0] + y*p[1] + z*p[2];
        let cross = [y*p[2]-z*p[1], z*p[0]-x*p[2], x*p[1]-y*p[0]];
        std::array::from_fn(|i| p[i]*c + cross[i]*s + self.axis[i]*dot*(1.0-c))
    }

    pub(super) fn local_point(&self, p: [f32; 3], time: f32) -> [f32; 3] {
        self.rotate_vector(std::array::from_fn(|i| p[i] - self.origin[i]), time, true)
    }

    pub(super) fn rotate_point_by_delta(&self, p: [f32; 3], delta_deg: f32) -> [f32; 3] {
        let rel: [f32; 3] = std::array::from_fn(|i| p[i] - self.origin[i]);
        let (s, c) = delta_deg.to_radians().sin_cos();
        let [x, y, z] = self.axis;
        let dot = x * rel[0] + y * rel[1] + z * rel[2];
        let cross = [y * rel[2] - z * rel[1], z * rel[0] - x * rel[2], x * rel[1] - y * rel[0]];
        std::array::from_fn(|i| self.origin[i] + rel[i] * c + cross[i] * s + self.axis[i] * dot * (1.0 - c))
    }
}

#[derive(Clone, Debug)]
pub(super) struct RotatorTrigger {
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) targets: Vec<usize>,
    pub(super) inside: bool,
}

pub(super) fn rotator_box_contents(collision: &CollisionData, rot: &RotatingBrush,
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
pub(super) enum LiftPhase { Bottom, Up, Waiting(f32), Down }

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

impl PickupKind {
    /// Original `GetItemRespawnDurationById` (`0x10064760`) / `i_Respawn_*` cvar defaults.
    pub fn respawn_delay(&self) -> f32 {
        match self {
            PickupKind::Armor { .. } => 20.0,
            PickupKind::Health { amount, .. } => if *amount >= 100 { 120.0 } else { 30.0 },
            PickupKind::Ammo { .. } | PickupKind::Medipack => 30.0,
            PickupKind::Weapon { weapon_idx: 5, .. } => 10.0,
            PickupKind::Weapon { weapon_idx: 8, .. } => 90.0,
            PickupKind::Weapon { .. } => 30.0,
            PickupKind::Powerup(_) => 120.0,
        }
    }

    /// Original `CItemDef.field_0x40` max ammo capacities per weapon index.
    pub fn max_ammo_for_weapon(weapon_idx: usize) -> i32 {
        match weapon_idx {
            1 | 6 | 7 | 8 => 200,
            2 | 5 => 50,
            3 => 54,
            4 => 30,
            _ => 999,
        }
    }

    /// Original `CItemDef+0x28` simple-item effector / `iweapon/<name>` icon from `ShineEng.dll`
    /// (`0x10189c08` table, `NMG/HTT/Data/Effectors/Renderer/simpleitems.ses`).
    pub fn simple_icon_name(self) -> &'static str {
        match self {
            PickupKind::Weapon { weapon_idx: 0, .. } => "si_pistol",
            PickupKind::Weapon { weapon_idx: 1, .. } => "si_machinegun",
            PickupKind::Weapon { weapon_idx: 2, .. } => "si_shotgun",
            PickupKind::Weapon { weapon_idx: 3, .. } => "si_glauncher",
            PickupKind::Weapon { weapon_idx: 4, .. } => "si_rifle",
            PickupKind::Weapon { weapon_idx: 5, .. } => "si_rlauncher",
            PickupKind::Weapon { weapon_idx: 6, .. } => "si_hyperblaster",
            PickupKind::Weapon { weapon_idx: 7, .. } => "si_elektra",
            PickupKind::Weapon { weapon_idx: 8, .. } => "si_sonic",
            PickupKind::Weapon { .. } => "si_pistol",
            PickupKind::Ammo { weapon_idx: 1, .. } => "si_ammo_mg",
            PickupKind::Ammo { weapon_idx: 2, .. } => "si_ammo_sg",
            PickupKind::Ammo { weapon_idx: 3, .. } => "si_ammo_gl",
            PickupKind::Ammo { weapon_idx: 4, .. } => "si_ammo_sr",
            PickupKind::Ammo { weapon_idx: 5, .. } => "si_ammo_rl",
            PickupKind::Ammo { weapon_idx: 6, .. } => "si_ammo_hb",
            PickupKind::Ammo { weapon_idx: 7, .. } => "si_ammo_el",
            PickupKind::Ammo { .. } => "si_ammo_mg",
            PickupKind::Health { amount, .. } if amount >= 100 => "si_health_h",
            PickupKind::Health { amount, .. } if amount >= 50 => "si_health_l",
            PickupKind::Health { amount, .. } if amount >= 25 => "si_health_s",
            PickupKind::Health { .. } => "si_health_t",
            PickupKind::Medipack => "si_health_p",
            PickupKind::Armor { amount, .. } if amount >= 100 => "si_armor_2",
            PickupKind::Armor { .. } => "si_armor_1",
            PickupKind::Powerup(PowerupKind::Fatality) => "si_fatality",
            PickupKind::Powerup(PowerupKind::Boomer) => "si_boomerang",
            PickupKind::Powerup(PowerupKind::Protector) => "si_protector",
            PickupKind::Powerup(PowerupKind::Pack) => "si_health_p",
        }
    }

    /// World Z origin offset from `ORIENTS.ses` referenced by `simpleitems.ses`.
    pub fn simple_icon_z_offset(self) -> f32 {
        match self {
            PickupKind::Weapon { .. } => 0.0,                        // Orient '0'
            PickupKind::Ammo { weapon_idx: 1 | 2, .. } => 27.0,     // Orient '9'
            PickupKind::Armor { .. } => 38.0,                        // Orient '7'
            PickupKind::Ammo { .. }
            | PickupKind::Health { .. }
            | PickupKind::Medipack
            | PickupKind::Powerup(_) => 20.0,                        // Orient '6'
        }
    }
}

pub const SIMPLE_ITEM_ICON_NAMES: &[&str] = &[
    "si_pistol", "si_machinegun", "si_shotgun", "si_glauncher", "si_rifle",
    "si_rlauncher", "si_hyperblaster", "si_elektra", "si_sonic",
    "si_ammo_mg", "si_ammo_sg", "si_ammo_gl", "si_ammo_sr",
    "si_ammo_rl", "si_ammo_hb", "si_ammo_el",
    "si_health_t", "si_health_s", "si_health_l", "si_health_h", "si_health_p",
    "si_armor_1", "si_armor_2",
    "si_fatality", "si_boomerang", "si_protector",
];

pub(super) fn pickup_visual_yaw(kind: PickupKind, yaw: f32, time_sec: f32) -> f32 {
    if matches!(
        kind,
        PickupKind::Armor { .. }
            | PickupKind::Weapon { .. }
            | PickupKind::Powerup(PowerupKind::Fatality | PowerupKind::Boomer | PowerupKind::Protector)
    ) {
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
    pub(super) drop_to_floor: bool,
    /// Local collision bounds (`aMins` / `aMaxs`) computed on spawn matching
    /// `InitializeBaseItemEntityOnSpawn` (`0x10064440`) and subclass overrides.
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
}

// Approximate the original 0x100646a0 downward box trace with conservative
// world-brush overlap. Moving objects and curved patches are not traced yet.
#[cfg(test)]
pub(super) fn drop_pickup_to_world(collision: &CollisionData, first_node: i32, origin: [f32; 3],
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
    pub pistol_hspread: i32,
    pub pistol_vspread: i32,
    pub machinegun_hspread: i32,
    pub machinegun_vspread: i32,
    pub og_inaccuracy: bool,
    pub grenade_radius: f32,
    pub missile_radius: f32,
    pub rifle_delay: f32,
    pub sonic_shot_size: i32,
    pub sonic_life_time: f32,
    pub sonic_prepare_buhhh_time: f32,
    pub sonic_init_damage_radius: f32,
    pub sonic_max_shockwave_damage: f32,
    pub sonic_gamma_of_wind: f32,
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
            pistol_hspread: 600,
            pistol_vspread: 600,
            machinegun_hspread: 600,
            machinegun_vspread: 600,
            og_inaccuracy: true,
            grenade_radius: 180.0,
            missile_radius: 150.0,
            rifle_delay: 2.12,
            sonic_shot_size: 100,
            sonic_life_time: 3.0,
            sonic_prepare_buhhh_time: 0.7,
            sonic_init_damage_radius: 256.0,
            sonic_max_shockwave_damage: 150.0,
            sonic_gamma_of_wind: 0.95,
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

/// Surface flag that suppresses fall landing events in `ComputePlayerCrashLandDamage` (`0x10121b00`).
pub const SURF_NO_FALL_DAMAGE: u32 = 0x0100_0000;

/// Quantized landing impact speed matching `CPlayerMoveLocals::ComputePlayerCrashLandDamage` (`0x10121b00`).
/// Returns `Some((impact_speed * 0.1) as i32 as f32 * 10.0)` when impact exceeds `200.0`, or `None` if skipped.
pub fn compute_fall_impact_speed(
    prev_origin_z: f32,
    cur_origin_z: f32,
    prev_vel: [f32; 3],
    gravity: f32,
    ducked: bool,
    water_level: u8,
    ground_normal: [f32; 3],
    surface_flags: u32,
) -> Option<f32> {
    if surface_flags & SURF_NO_FALL_DAMAGE != 0 || water_level >= 3 {
        return None;
    }
    let vz = prev_vel[2];
    let accel = -gravity * 0.5;
    let disc = vz * vz - -(cur_origin_z - prev_origin_z) * accel * 4.0;
    if disc < 0.0 {
        return None;
    }
    let mut delta = if accel.abs() > 1e-6 {
        ((-vz - disc.sqrt()) / (accel + accel)) * (-gravity) + vz
    } else {
        vz
    };
    if ducked {
        delta *= 2.0;
    }
    match water_level {
        2 => delta *= 0.25,
        1 => delta *= 0.5,
        _ => {}
    }
    if -delta < 1.0 {
        return None;
    }
    let vx = prev_vel[0];
    let vy = prev_vel[1];
    let len = (vx * vx + vy * vy + delta * delta).sqrt();
    let (dx, dy, dz) = if len == 0.0 {
        (0.0, 0.0, 0.0)
    } else {
        let inv = 1.0 / len;
        (vx * inv, vy * inv, delta * inv)
    };
    let dot = (dx * ground_normal[0] + dy * ground_normal[1] + dz * ground_normal[2]).abs();
    let weighted = ((vx * 0.5) * (vx * 0.5) + (vy * 0.5) * (vy * 0.5) + delta * delta).sqrt();
    let impact_speed = weighted * (dot * 0.6 + 0.4);
    if impact_speed > 200.0 {
        let parm = (impact_speed * 0.1) as i32;
        Some(parm as f32 * 10.0)
    } else {
        None
    }
}

/// Fall damage formula matching `CalculateFallDamageFromSpeed` (`0x10114480`).
/// Arcade (`!tactical_mode`) is linear above `600.0`; Tactical (`tactical_mode`) is quadratic above `sqrt(330000)`.
pub fn calculate_fall_damage_from_speed(speed: f32, tactical_mode: bool) -> f32 {
    if tactical_mode {
        if speed * speed > 330_000.0 {
            (speed * speed - 330_000.0) * 0.00025
        } else {
            0.0
        }
    } else if speed > 600.0 {
        (speed - 550.0) * 0.04
    } else {
        0.0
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
                    "w_pistol_hspread" if iv >= 0 => out.pistol_hspread = iv,
                    "w_pistol_vspread" if iv >= 0 => out.pistol_vspread = iv,
                    "w_machinegun_damage" => out.damages[1] = iv,
                    "w_machinegun_kick" => out.kicks[1] = iv,
                    "w_machinegun_hspread" if iv >= 0 => out.machinegun_hspread = iv,
                    "w_machinegun_vspread" if iv >= 0 => out.machinegun_vspread = iv,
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
                    "w_sonicinitdamageradius" if fv > 0.0 => out.sonic_init_damage_radius = fv,
                    "w_sonicmaxshockwavedamage" if fv >= 0.0 => out.sonic_max_shockwave_damage = fv,
                    "w_sonic_gamma_of_wind" if fv >= 0.0 => out.sonic_gamma_of_wind = fv,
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
pub(super) fn hyperblaster_uses_arcade_damage_and_default_projectile_speed() {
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
pub(super) fn blaster_spawn_uses_view_right_and_rounds_world_coordinates() {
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
pub(super) fn blaster_lifetime_limits_last_step_and_preserves_other_weapon_defaults() {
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

/// Original `ClientCreateTimedMediaEffect` (`0x10007bb0`) / `ClientUpdateAndQueueSpriteEffects`
/// (`0x10014010`) state for air blood/oil hit sprites (`flags = 0x612`, `duration = 1.0s`,
/// initial half-extent `flRadius = 20.0`, `delta.z = 50.0`, `color = [0.988235; 3]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AirBloodSpriteState {
    pub(super) origin: [f32; 3],
    pub(super) radius: f32,
    pub(super) variant_idx: usize,
    pub(super) angle_rad: f32,
    pub(super) color: [f32; 4],
}

pub(super) fn evaluate_air_blood_sprite(
    origin: [f32; 3],
    ttl: f32,
    duration: f32,
    variant_count: usize,
    seed: u32,
) -> Option<AirBloodSpriteState> {
    if !ttl.is_finite() || !duration.is_finite() || ttl <= 0.0 || duration <= 0.0 || variant_count == 0 {
        return None;
    }
    let frac = ((duration - ttl) / duration).clamp(0.0, 1.0);
    let age = frac * duration;
    let variant_idx = ((frac * variant_count as f32).floor() as usize).min(variant_count - 1);
    let seed_u = (seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) >> 16) & 0x7fff;
    let angle_deg = ((seed_u as f32 * 3.051_851e-5) - 0.5) * 2.0 * 360.0;
    // OG flags&0x0010 adds +1.0 to flRadius per client frame (~60 u/s at 60 FPS).
    let radius = 20.0 + age * 60.0;
    Some(AirBloodSpriteState {
        origin: [origin[0], origin[1], origin[2] - frac * 50.0],
        radius,
        variant_idx,
        angle_rad: angle_deg.to_radians(),
        color: [0.988_235, 0.988_235, 0.988_235, (1.0 - frac).clamp(0.0, 1.0)],
    })
}

/// Approximate, deterministic hit particles; these are not original blood decals.
#[cfg(test)]
pub(super) fn blood_preview_particles(origin: [f32; 3], ttl: f32) -> Vec<[f32; 3]> {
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

pub(super) struct LoadedPickupModel {
    pub(super) mesh: crate::renderer::formats::smd::SmdModelData,
    pub(super) texture_id: u32,
    pub(super) lighting_diffuse: bool,
}

pub(super) struct LoadedFlagModel {
    pub(super) mesh: crate::renderer::formats::smd::SmdModelData,
    pub(super) color: [f32; 4],
    pub(super) chrome_texture_id: u32,
    pub(super) chrome_alpha: f32,
}

pub(super) struct LoadedBotModel {
    pub(super) model: LoadedPickupModel,
    pub(super) actions: Vec<crate::renderer::formats::sma::Action>,
    pub(super) weapon_bone: Option<usize>,
}

pub(super) fn player_weapon_bone(data: &Path, model: &[u8], bones: &[Vec<u8>]) -> Option<usize> {
    use crate::renderer::formats::sms_animation::{alias_basename, parse_named_bone_aliases, resolve_bone_alias};
    let descriptor = format!("{}.txt", std::str::from_utf8(model).ok()?);
    let text = std::fs::read_to_string(find_relative_file_ci(data, &["models", "players", &descriptor])?).ok()?;
    let alias = format!("{}.sms", alias_basename(&text)?);
    let text = std::fs::read_to_string(find_relative_file_ci(data, &["models", "players", &alias])?).ok()?;
    resolve_bone_alias(&parse_named_bone_aliases(&text).ok()?, bones, b"Weapon")
}

// Prefer the model's compiled actions; some shipped players only have the
// FileAnim text script named by their descriptor.
pub(super) fn player_animation_actions(data: &Path, model: &[u8]) -> Vec<crate::renderer::formats::sma::Action> {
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
pub(super) fn bot_locomotion_samples_shipped_player_actions() {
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
pub(super) fn bot_pistol_attachment_follows_shipped_weapon_alias() {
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
pub(super) fn shipped_players_load_actions_and_animate_without_compiled_sma() {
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
pub(super) fn bot_animation_sample(actions: &[crate::renderer::formats::sma::Action],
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

pub(super) fn bot_animation_slots(actions: &[crate::renderer::formats::sma::Action],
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
    let run_name: &[u8] = match active_weapon {
        1 => b"running_machinegun",
        2 => b"running_shotgun2",
        3 => b"running_glauncher",
        4 => b"running_rifle",
        5 => b"running_rlauncher",
        6 => b"running_blaster",
        7 | 8 => b"running_sonic",
        _ => b"running_pistol2",
    };
    let stay_name: &[u8] = match active_weapon {
        1 => b"staying_machinegun3",
        2 => b"staying_shotgun2",
        3 => b"staying_glauncher",
        4 => b"staying_rifle",
        5 => b"staying_rlauncher",
        6 => b"staying_blaster",
        7 | 8 => b"staying_sonic",
        _ => b"staying_pistol",
    };
    let name: &[u8] = if firing { fire_name } else if moving { run_name } else { stay_name };
    let fallback: &[u8] = if firing { b"firing_pistol" } else if moving { b"running_pistol2" } else { b"staying_pistol" };
    if let Some((action_index, action)) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(name))
        .or_else(|| actions.iter().enumerate().find(|(_, action)| action.name.eq_ignore_ascii_case(fallback)))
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

pub(super) fn bot_death_slot(actions: &[crate::renderer::formats::sma::Action], age: f32, variant: usize)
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
    pub(super) fire_burst_elapsed: f32,
    pub(super) fire_pause_remaining: f32,
    pub(super) fire_animation_remaining: f32,
    pub active_weapon: usize,
    pub crouching: bool,
    pub(super) pain_animation_remaining: f32,
    pub(super) death_variant: usize,
    pub(super) pending_voice: Option<BotVoice>,
    pub(super) gibbed_now: bool,
    pub(super) gibbed: bool,
    pub(super) drop_weapon_pending: bool,
    pub(super) water_level: u8,
    pub(super) air_timer: f32,
    pub(super) drown_tick_timer: f32,
    pub(super) underwater_sound_timer: f32,
    pub(super) step_sound_cooldown: f32,
    pub(super) bob_cycle: f32,
    pub(super) pain_voice_cooldown: f32,
    pub(super) patrol_index: usize,
    pub(super) stuck_time: f32,
    pub(super) patrol_target: Option<usize>,
    pub(super) patrol_previous: Option<usize>,
    pub(super) patrol_turn: usize,
    pub(super) strafe_side: bool,
    pub(super) strafe_timer: f32,
    pub(super) teleport_cooldown: f32,
    pub(super) jumppad_cooldown: f32,
    pub(super) hurt_cooldown: f32,
    pub(super) respawn_button_state: u8,
    pub(super) hit_location_damage: [i16; 4],
    pub(super) hit_location_bleed: [i8; 4],
    pub(super) bleed_drop_timer: f32,
    pub(super) bleed_accum: f32,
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
    BloodFlow,
    OilFlow,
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
    pub bot_kills: Vec<(usize, usize, usize)>,
    pub bot_env_deaths: Vec<usize>,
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

    /// Applies damage matching `ApplyEntityDamageAndKnockback` (`0x101131e0`),
    /// `PlayerDie` (`0x10116d40`, `flGib_health = -50.0` from `RespawnClientEntity` `0x10117a80`),
    /// and `CommitPlayerEntityRespawnState` (`PlayerExplode` `0x10116cb0`) for `cDeadflag == 1` corpses.
    pub(super) fn apply_raw_health_damage(&mut self, take: i32) {
        let previous = self.health;
        if previous <= 0 {
            if !self.gibbed && take > 0 {
                self.gibbed_now = true;
                self.gibbed = true;
            }
            return;
        }
        let raw_health = self.health - take;
        self.health = raw_health.max(0);
        if raw_health <= -50 {
            self.gibbed_now = true;
            self.gibbed = true;
        }
        if self.health == 0 {
            self.death_variant = (raw_health.unsigned_abs() as usize + self.deaths as usize) % 5;
            if self.active_weapon > 0 && self.active_weapon < 9 && self.ammo[self.active_weapon] > 0 {
                self.drop_weapon_pending = true;
            }
        } else if self.health < previous {
            self.pain_animation_remaining = 0.25;
        }
        self.queue_damage_voice(previous);
    }

    pub(super) fn apply_combat_damage(&mut self, damage: i32) {
        let absorbed = self.armor.min(damage / 2);
        self.armor -= absorbed;
        self.apply_raw_health_damage(damage - absorbed);
    }

    pub(super) fn queue_damage_voice(&mut self, previous_health: i32) {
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
        self.select_combat_weapon_with_elevation(distance, 0.0)
    }

    /// 3-profile weapon scoring mirroring `EvaluateBotFightingWeaponScores` (`0x100b9760`)
    /// and `SelectBotFightingWeapon` (`0x100bbd70`). Fixes the OG Elektra typo (`7` instead of `6`).
    pub fn select_combat_weapon_with_elevation(&self, distance: f32, dz: f32) -> usize {
        let d = distance.max(0.0);
        let z_ratio = if d > 1e-4 { dz / d } else { 0.0 };
        let hp = self.health as f32;

        let mut base_long = 0.0f32;
        let mut base_close = 0.0f32;
        let mut base_low = 0.0f32;
        if d < 512.0 {
            if hp <= 50.0 {
                base_low = 20.0;
            } else {
                base_close = hp;
            }
        } else if d < 1024.0 {
            base_long = 10.0;
            if hp < 20.0 {
                base_low = 30.0;
            }
        } else if hp >= 20.0 {
            base_long = 20.0;
        } else {
            base_low = 40.0;
        }
        if z_ratio > 0.0 { base_long += 10.0; }
        if z_ratio > 0.5 { base_long += 10.0; }
        if z_ratio > 0.7 { base_long += 10.0; }

        let (mut wep1, mut s1) = (0usize, -300.0f32);
        let (mut wep2, mut s2) = (0usize, -500.0f32);
        let (mut wep3, mut s3) = (0usize, -200.0f32);

        let mut consider = |w: usize, l: f32, c: f32, lo: f32| {
            let sl = base_long + l;
            let sc = base_close + c;
            let slo = base_low + lo;
            if sl > s1 { s1 = sl; wep1 = w; }
            if sc > s2 { s2 = sc; wep2 = w; }
            if slo > s3 { s3 = slo; wep3 = w; }
        };

        // Rifle (4)
        if self.owned_weapons[4] && self.ammo[4] > 0 {
            let ammo = self.ammo[4];
            let (mut l, mut c, mut lo) = if ammo > 5 { (30.0, 20.0, 20.0) } else { (20.0, 15.0, 10.0) };
            if d > 512.0 { l += 10.0; c += 5.0; lo += 10.0; }
            if d > 1024.0 { l += 20.0; }
            if d > 2048.0 { l += 40.0; }
            consider(4, l, c, lo);
        }
        // Shotgun (2)
        if self.owned_weapons[2] && self.ammo[2] > 0 {
            let ammo = self.ammo[2];
            let mut c = if d < 1024.0 { 20.0 } else { 10.0 };
            if ammo > 10 { c += 10.0; }
            let (mut l, mut lo) = (5.0, 2.0);
            if d < 512.0 { c += 30.0; lo = 22.0; l = 20.0; }
            if d < 200.0 { c += 30.0; }
            consider(2, l, c, lo);
        }
        // Supersonic (8, shares ammo[6])
        if self.owned_weapons[8] && self.ammo[6] >= 100 {
            let ammo = self.ammo[6] as f32;
            let mut l = if ammo > 200.0 { 30.0 } else { 20.0 };
            if d < 512.0 { l -= 30.0; }
            if d > 512.0 { l += 30.0; }
            if d > 1024.0 { l += 30.0; }
            if d > 2048.0 { l += 30.0; }
            let mut lo = if ammo > 200.0 { 35.0 } else { 25.0 };
            if ammo > 300.0 { lo += 10.0; }
            if d < 256.0 { lo -= 20.0; }
            if d > 256.0 { lo += 30.0; }
            if d > 512.0 { lo += 30.0; }
            if d > 1024.0 { lo += 30.0; }
            consider(8, l, f32::NEG_INFINITY, lo);
        }
        // Rocket Launcher (5): skip point-blank (< 150u) to avoid self-damage when pistol is available.
        if self.owned_weapons[5] && self.ammo[5] > 0 && d >= 150.0 {
            let ammo = self.ammo[5];
            let mut z = 0.0f32;
            if z_ratio > 0.0 { z += 10.0; }
            if z_ratio > 0.5 { z += 10.0; }
            if z_ratio > 0.7 { z += 10.0; }
            let mut lo = z + 15.0;
            let mut c = z + 20.0;
            let mut l = lo;
            if ammo > 5 { l += 15.0; lo += 5.0; c = 10.0; }
            if d < 150.0 {
                l -= 30.0;
                c -= 30.0;
            } else if d < 512.0 {
                l += 30.0;
                c += 30.0;
                lo += 50.0;
            } else if d < 1024.0 {
                l += 10.0;
                lo += 20.0;
            } else {
                l -= 20.0;
            }
            consider(5, l, c, lo);
        }
        // Grenade Launcher (3)
        if self.owned_weapons[3] && self.ammo[3] > 0 {
            let ammo = self.ammo[3];
            let mut z = 0.0f32;
            if z_ratio < 0.0 {
                z = if d > 200.0 { -60.0 } else { -10.0 };
            }
            if z_ratio > 0.0 { z += 30.0; }
            if z_ratio > 0.5 { z += 30.0; }
            if z_ratio > 0.7 { z += 30.0; }
            let mut l = z + 15.0;
            let mut lo = z + 35.0;
            if ammo > 5 { l += 5.0; lo += 15.0; }
            if d < 256.0 {
                l += 10.0; lo += 15.0;
            } else if d < 512.0 {
                lo += 15.0;
            } else if d >= 1024.0 {
                l -= 20.0; lo -= 15.0;
            } else {
                l -= 10.0;
            }
            consider(3, l, z, lo);
        }
        // Machinegun (1)
        if self.owned_weapons[1] && self.ammo[1] > 0 {
            let ammo = self.ammo[1];
            let (mut l, mut c) = if ammo > 15 { (20.0, 50.0) } else { (15.0, 40.0) };
            if ammo > 50 { l += 15.0; c += 20.0; }
            if d < 256.0 { l += 20.0; c += 20.0; }
            else if d < 512.0 { l += 10.0; c += 10.0; }
            consider(1, l, c, 5.0);
        }
        // Hyperblaster (6)
        if self.owned_weapons[6] && self.ammo[6] > 0 {
            let ammo = self.ammo[6];
            let (mut l, mut c, mut lo) = if ammo > 15 { (30.0, 20.0, 10.0) } else { (15.0, 10.0, 5.0) };
            if ammo > 50 { l += 10.0; c += 5.0; lo += 25.0; }
            if ammo > 100 { l += 10.0; c += 5.0; }
            if d < 256.0 { l += 20.0; c += 20.0; lo += 15.0; }
            else if d < 512.0 { l += 10.0; c += 10.0; lo += 25.0; }
            consider(6, l, c, lo);
        }
        // Elektra (7): fixed OG bug where winner ID was written as 6 instead of 7.
        if self.owned_weapons[7] && self.ammo[7] > 0 {
            let ammo = self.ammo[7];
            let (mut l, mut c, mut lo) = if ammo > 15 { (30.0, 15.0, 10.0) } else { (15.0, 0.0, 5.0) };
            if ammo > 50 { l += 10.0; c += 45.0; lo += 25.0; }
            if ammo > 100 { l += 10.0; c += 25.0; }
            consider(7, l + d.min(2000.0) * 0.04, c, lo);
        }

        let (mut best_w, mut best_s) = (wep1, s1);
        if s2 > best_s { best_w = wep2; best_s = s2; }
        if s3 > best_s { best_w = wep3; }
        best_w
    }

    pub(super) fn take_pickup(&mut self, kind: PickupKind) {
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

pub(super) struct HeldWeaponModel {
    pub(super) triangles: Vec<([f32; 3], [f32; 2])>,
    pub(super) flash_triangles: Vec<([f32; 3], [f32; 2])>,
    pub(super) flash_texture_id: u32,
    pub(super) flash_blend: (u32, u32),
    pub(super) view: Option<ViewWeaponModel>,
    pub(super) attachment: Option<crate::renderer::formats::smd::SmdModelData>,
    pub(super) texture_id: u32,
}

pub(super) struct ViewWeaponModel {
    pub(super) mesh: crate::renderer::formats::smd::SmdModelData,
    pub(super) action: Option<crate::renderer::formats::sma::Action>,
    pub(super) groups: Vec<ViewWeaponGroup>,
}

pub(super) struct ViewWeaponGroup {
    pub(super) texture: u32,
    pub(super) chrome_texture: u32,
    pub(super) corners: Vec<(u16, u16)>,
}

// Recognize only the shipped chrome pass; unsupported effectors remain
// base-texture-only rather than being treated as arbitrary environment maps.
pub(super) fn view_weapon_chrome_layer(tokens: &[String]) -> bool {
    let expected = ["layer", "1", "(", "map", "=", "env/chrome", "texgen", "=",
        "spheremapenvironment", "blend", "src_alpha one_minus_src_alpha",
        "alphagen", "fixed", "(", "0.2", ")", ")"];
    tokens.windows(expected.len()).any(|window|
        window.iter().map(String::as_str).eq(expected))
}

#[cfg(test)]
#[test]
pub(super) fn shipped_weapon_chrome_layers_are_recognized_without_false_base_matches() {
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
pub(super) const VIEW_WEAPON_FRAMES: [(u16, u16, u16); 9] = [
    (50, 50, 60), (20, 20, 23), (150, 20, 35), (100, 20, 30),
    (60, 20, 25), (75, 20, 75), (20, 34, 46), (101, 30, 50), (101, 20, 60),
];

// ClientQueueFirstPersonWeaponModel adds this to the configured vertical gun
// offset when the (horizontal) v_fov is above 90 degrees. Native's FOV is
// currently vertical, so convert it to the equivalent horizontal angle.
pub(super) fn view_weapon_fov_drop(vertical_fov: f32, aspect: f32) -> f32 {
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

pub(super) fn view_weapon_frame(weapon: usize, fire_elapsed: Option<f32>, frame_time: f32, shotgun_reload: bool) -> Option<(u16, u16, f32)> {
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
pub(super) fn machinegun_view_animation_starts_then_loops() {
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
pub(super) fn hyperblaster_view_animation_loops_across_shots() {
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
pub(super) fn elektra_view_animation_starts_then_loops_without_resetting() {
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
pub(super) fn rifle_fire_transitions_to_slow_post_fire_frames() {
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
pub(super) fn grenade_fire_transitions_to_post_fire_even_without_ammo() {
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
pub(super) fn view_weapon_animation_clock_uses_idle_and_bounded_fire_ranges() {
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
pub(super) fn shotgun_fire_track_uses_asset_frame_timing() {
    assert_eq!(view_weapon_frame(2, Some(0.125), 0.05, false), Some((22, 23, 0.5)));
}

#[cfg(test)]
#[test]
pub(super) fn shotgun_cycle_transitions_to_reload_only_with_ammo() {
    let (fire_end, reload_end) = shotgun_cycle_times(0.033);
    assert_eq!(view_weapon_frame(2, Some(fire_end), 0.033, true), Some((70, 71, 0.0)));
    let (frame, _, _) = view_weapon_frame(2, Some(fire_end + 0.033 + 9.5 * 0.033 * 0.8), 0.033, true).unwrap();
    assert_eq!(frame, 80);
    assert_eq!(view_weapon_frame(2, Some(fire_end), 0.033, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(reload_end + 0.001), 0.033, true), Some((150, 150, 0.0)));
}

#[cfg(test)]
#[test]
pub(super) fn weapon_cadences_follow_descriptor_event_estimates() {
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
pub(super) fn weapon_cadence_events_match_selected_engine_when_available() {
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
pub(super) fn rocket_smd_aligns_along_x_after_rigid_pose() {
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
pub(super) fn view_weapon_high_fov_adjustment_uses_horizontal_angle() {
    let vertical_4_3 = (2.0 * (0.75f32).atan()).to_degrees();
    assert!(view_weapon_fov_drop(vertical_4_3, 4.0 / 3.0).abs() < 0.001);
    assert!((view_weapon_fov_drop(90.0, 1.0) - 0.0).abs() < 0.001);
    assert!(view_weapon_fov_drop(90.0, 16.0 / 9.0) < -3.0);
    assert_eq!(view_weapon_fov_drop(f32::NAN, 1.0), 0.0);
}

#[cfg(test)]
#[test]
pub(super) fn view_weapon_ranges_match_selected_engine_descriptors_when_available() {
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

pub(super) fn view_weapon_posed_matrices(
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

pub(super) fn view_weapon_pose(model: &ViewWeaponModel, weapon: usize, fire_elapsed: Option<f32>, shotgun_reload: bool) -> Option<Vec<[f32; 3]>> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = view_weapon_frame(weapon, fire_elapsed, action.frame_time?, shotgun_reload)?;
    model.mesh.skeleton.as_ref()?.animated_rigid_vertices(
        model.mesh.rigid_source_vertices.as_deref()?, action, frame, next, fraction).ok()
}

pub(super) fn release_weapon_frame(weapon: usize, elapsed: f32, frame_time: f32) -> Option<(u16, u16, f32)> {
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

pub(super) fn switch_weapon_frame(weapon: usize, is_draw: bool, elapsed: f32, frame_time: f32) -> Option<(u16, u16, f32)> {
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

pub(super) fn switch_weapon_pose(model: &ViewWeaponModel, weapon: usize, is_draw: bool, elapsed: f32) -> Option<Vec<[f32; 3]>> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = switch_weapon_frame(weapon, is_draw, elapsed, action.frame_time?)?;
    model.mesh.skeleton.as_ref()?.animated_rigid_vertices(
        model.mesh.rigid_source_vertices.as_deref()?, action, frame, next, fraction).ok()
}

pub(super) fn release_weapon_pose(model: &ViewWeaponModel, weapon: usize, elapsed: f32) -> Option<Vec<[f32; 3]>> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = release_weapon_frame(weapon, elapsed, action.frame_time?)?;
    model.mesh.skeleton.as_ref()?.animated_rigid_vertices(
        model.mesh.rigid_source_vertices.as_deref()?, action, frame, next, fraction).ok()
}

#[test]
pub(super) fn elektra_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(7, 0.0, 0.05), Some((50, 51, 0.0)));
    assert_eq!(release_weapon_frame(7, 0.125, 0.05), Some((52, 53, 0.5)));
    assert_eq!(release_weapon_frame(7, 0.5, 0.05), Some((101, 101, 0.0)));
    assert_eq!(release_weapon_frame(7, f32::NAN, 0.05), None);
}

#[test]
pub(super) fn machinegun_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(1, 0.0, 0.05), Some((24, 25, 0.0)));
    assert_eq!(release_weapon_frame(1, 0.125, 0.05), Some((26, 27, 0.5)));
    assert_eq!(release_weapon_frame(1, 0.31, 0.05), Some((20, 20, 0.0)));
    assert_eq!(release_weapon_frame(0, 0.0, 0.05), None);
}

#[test]
pub(super) fn hyperblaster_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(6, 0.0, 0.05), Some((170, 171, 0.0)));
    assert_eq!(release_weapon_frame(6, 0.125, 0.05), Some((172, 173, 0.5)));
    assert_eq!(release_weapon_frame(6, 1.51, 0.05), Some((20, 20, 0.0)));
}

pub(super) fn viewmodel_bob(time: f32, horizontal_speed: f32, on_ground: bool) -> (f32, f32) {
    if !on_ground || !time.is_finite() || !horizontal_speed.is_finite() || horizontal_speed < 10.0 {
        return (0.0, 0.0);
    }
    let amplitude = (horizontal_speed / 200.0).clamp(0.0, 1.0) * 0.25;
    ((time * 2.2).cos() * amplitude, (time * 4.4).sin() * amplitude)
}

#[cfg(any(target_os = "emscripten", test))]
/// Emscripten `LEGACY_GL_EMULATION` workaround: computes `GL_SPHERE_MAP` texture
/// coordinates on the CPU under the active `-90°` X-axis rotation and `offset` translation.
pub(super) fn viewmodel_sphere_map_uv(pos: [f32; 3], normal: [f32; 3], offset: [f32; 3]) -> [f32; 2] {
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
pub(super) fn viewmodel_sphere_map_uv_centers_camera_facing_normal() {
    let uv = viewmodel_sphere_map_uv([0.0, 10.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 0.0]);
    assert!((uv[0] - 0.5).abs() < 1e-6 && (uv[1] - 0.5).abs() < 1e-6);
}

/// Viewmodel bob angles matching `ClientCalculateViewWeaponTransform` (`0x10014650`).
pub(super) fn viewmodel_bob_angles(time: f32, horizontal_speed: f32, on_ground: bool, active_weapon: usize) -> [f32; 3] {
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
pub(super) fn viewmodel_bob_requires_grounded_horizontal_movement() {
    for time in [0.0, 0.5, 1.0, 12.0] {
        assert_eq!(viewmodel_bob(time, 0.0, true), (0.0, 0.0));
        assert_eq!(viewmodel_bob(time, 200.0, false), (0.0, 0.0));
    }
    assert_ne!(viewmodel_bob(0.5, 200.0, true), (0.0, 0.0));
    assert_eq!(viewmodel_bob(f32::NAN, 200.0, true), (0.0, 0.0));
}

pub(super) fn held_weapon_triangles(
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

pub(super) fn effector_surface_material(name: &str, scripts: &EffectorScriptIndex) -> SurfaceMaterial {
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
