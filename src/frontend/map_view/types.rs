use std::path::Path;
use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::{
    wall_sequence_frame,
    PolyBlendSpec, ShaderColorMode, ShaderWave, TexCoordMod, TexGenMode, TreeSpec,
    VertDecay, WaveDeformSpec,
};
use crate::renderer::formats::slv::CollisionData;
use crate::renderer::formats::slv_geometry::Vertex;
use super::gl::*;
use super::loader::*;
pub(super) use super::particles::*;
pub(super) use super::sky::*;
pub use super::view_weapon::*;
pub use super::weapon_rules::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SurfaceBlend {
    Opaque,
    Cutout,
    VertDecay(VertDecay),
    Alpha(f32),
    Additive,
    AdditiveAlpha,
    Sky,
    FogOnly,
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
    pub(super) after_lightmap: bool,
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
    pub(super) depth_write: bool,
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
            FogWaveKind::Sin => {
                let cycles = f64::from(time_sec) * f64::from(self.freq) + f64::from(self.phase);
                let index = (cycles * 1024.0).round_ties_even() as i64 & 1023;
                super::WAVE_SINE[index as usize]
            }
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
    pub(super) texture_depth_scale: f32,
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

    // The camera, clip plane and animated density are constant across
    // every triangle and both blend passes of a surface.
    pub(super) fn prepare(self, eye: [f32; 3], time_sec: f32) -> FogView {
        let (normal, dist) = self.plane();
        let density = self.fog_gen.map_or(self.density, |w| w.eval(time_sec)).max(1.0);
        FogView {
            eye, normal, dist, density,
            texture_depth_scale: self.texture_depth_scale,
            eye_distance: dot3(eye, normal) - dist,
            density_factor: 2.0 / (density * density),
        }
    }

    #[cfg(test)]
    pub(super) fn alpha(self, eye: [f32; 3], point: [f32; 3], high_quality: bool, time_sec: f32) -> f32 {
        self.prepare(eye, time_sec).alpha(point, high_quality)
    }
}

pub(super) struct FogView {
    eye: [f32; 3],
    normal: [f32; 3],
    dist: f32,
    density: f32,
    texture_depth_scale: f32,
    eye_distance: f32,
    density_factor: f32,
}

impl FogView {
    // RendOGL 0x2000f870 doubles density for FogNoTess; 0x20044670
    // uses forward depth and the fraction inside the volume.
    pub(super) fn uv(&self, forward: [f32; 3], p: [f32; 3]) -> [f32; 2] {
        let eye = self.eye;
        let depth = dot3(forward, [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]]);
        let e = self.eye_distance;
        let v = dot3(p, self.normal) - self.dist;
        let t = if e < 0.0 {
            if v < 1.0 { 0.03125 } else { 0.03125 + 0.96875 * v / (v - e) }
        } else if v >= 0.0 {
            // Sample row 30 at its center. Blending with row 31 adds
            // one alpha level to the LiquidFog02 front face (161 vs 160).
            30.5 / 32.0
        } else { 0.03125 };
        [depth * self.texture_depth_scale / (16.0 * self.density) + 1.0 / 512.0, t]
    }

    // Matches RendOGL ComputeBatchVertexFogFactors (0x20044410, r_FogNoTess == 0)
    // when high_quality is true, and the fast sqrt/LookupFogFactor approximation
    // when high_quality is false.
    pub(super) fn alpha(&self, point: [f32; 3], high_quality: bool) -> f32 {
        let eye = self.eye;
        let d_eye = self.eye_distance;
        let d_vert = dot3(point, self.normal) - self.dist;
        // 0x20044591 includes points on the plane. A ray from inside
        // still crosses fog before reaching the boundary.
        if d_vert < 0.0 || (d_vert == 0.0 && (!high_quality || d_eye <= 0.0)) {
            return 0.0;
        }
        let squared = (point[0] - eye[0]).powi(2)
            + (point[1] - eye[1]).powi(2)
            + (point[2] - eye[2]).powi(2);
        if high_quality {
            // 0x200445d5 indexes the sqrt table with bits 8..23.
            // For normal distances, clearing the low byte gives the
            // same sqrt input without allocating the 256 KiB table.
            let length = f32::from_bits(squared.to_bits() & !0xff).sqrt();
            let density_factor = self.density_factor;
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
            ((fraction * squared.sqrt() / self.density).clamp(0.0, 1.0)).sqrt()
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
    let mut depth_scales = std::collections::HashMap::new();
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
        // BSP fog stores byte RGB. Truncate before interpolation so a
        // script channel of 0.5 reaches the blend stage as 127/255.
        let color = color.map(|c| (c * 255.0).trunc() / 255.0);
        // SFog records retain the distance at load time. The UV denominator
        // includes the first FogNoTess doubling; each subsequent use of the
        // same effector halves texture depth without changing earlier volumes.
        let texture_depth_scale = *depth_scales.entry(name.to_ascii_lowercase())
            .and_modify(|scale| *scale *= 0.5).or_insert(1.0);
        Some(BspFogVolume { min, max, color, density, texture_depth_scale, axis, fog_gen })
    }).collect()
}

#[cfg(test)]
mod fog_only_tests {
    use super::*;

    #[test]
    fn fog_orange_pit_alpha_matches_rendogl() {
        let fog = BspFogVolume {
            min: [480.0, -1584.0, -615.0],
            max: [1200.0, -1168.0, -384.0],
            color: [0.8, 0.2, 0.0],
            density: 280.0,
            texture_depth_scale: 1.0,
            axis: 1,
            fog_gen: None,
        };
        let eye = [866.0, -1315.0, -209.0];
        let pit_top = [866.0, -1315.0, -384.0];
        let pit_bottom = [866.0, -1315.0, -615.0];
        assert_eq!(fog.alpha(eye, pit_top, false, 0.0), 0.0);
        assert_eq!(fog.alpha(eye, pit_top, true, 0.0), 0.0);
        assert_eq!(fog.alpha(pit_bottom, pit_top, true, 0.0), 231.0 * (2.0 / (280.0 * 280.0)) * 231.0 * 0.5);
        assert_eq!(fog.alpha(pit_top, pit_top, true, 0.0), 0.0);
        let a_low = fog.alpha(eye, pit_bottom, false, 0.0);
        let a_high = fog.alpha(eye, pit_bottom, true, 0.0);
        assert!(a_low > 0.85 && a_low <= 1.0, "expected strong orange fog at pit bottom, got {a_low}");
        assert!(a_high > 0.60 && a_high <= 1.0, "expected strong high-q orange fog at pit bottom, got {a_high}");
    }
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
        (None, false, "none", "NoLightmap LMRes = 2 LFType = Color LFPerPixel LFScale = 1"),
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
    // Scale precedes turbulence in both electric layers.
    let scaled = [if layer == 0 { uv[0] } else { uv[0] * 0.5 }, uv[1] * 0.5];
    let [u, v] = crate::renderer::formats::resource::turbulent_uv(scaled, position, 0.1, time);
    let scroll = if layer == 0 { time } else { -time };
    let offset = scroll - scroll.ceil();
    if layer == 0 { return [u + offset, v + offset]; }
    // RotateVertexTexcoords truncates -180 degrees/sec in 1024 slots per turn.
    let index = ((-f64::from(time) * 512.0) as i64 & 1023) as usize;
    let s = f64::from(super::WAVE_SINE[index]);
    let c = f64::from(super::WAVE_SINE[(index + 256) & 1023]);
    let du = (0.5 - c * 0.5 + s * 0.5) as f32;
    let dv = (0.5 - s * 0.5 - c * 0.5) as f32;
    let (u, v) = (f64::from(u), f64::from(v));
    [
        (u * c - v * s + f64::from(du)) as f32 + offset,
        (v * c + u * s + f64::from(dv)) as f32 + offset,
    ]
}

pub(super) fn tesla_brightness(layer: usize, time: f32) -> f32 {
    if !time.is_finite() { return 0.0; }
    let freq = if layer == 0 { 5.0 } else { 1.0 };
    let index = ((f64::from(time) * freq * 1024.0).round_ties_even() as i64 & 1023) as usize;
    let value = if layer == 0 { index as f32 / 1024.0 }
        else { (super::WAVE_SINE[index] * 0.5).max(0.0) };
    // ApplyRgbGenWaveformToBatchColors writes unsigned bytes.
    (value * 255.0).trunc() / 255.0
}

#[test]
fn tesla_material_phase_wraps_and_quantizes_color() {
    assert_eq!(tesla_brightness(0, 0.5), 127.0 / 255.0);
    assert_eq!(tesla_brightness(1, 0.75), 0.0);
    let sample = |t| tesla_uv([0.25, 0.75], [0.0, 256.0, 0.0], 0, t);
    assert_eq!(sample(0.0), [0.25, super::WAVE_SINE[256].mul_add(0.1, 0.375)]);
    assert_eq!(sample(0.0), sample(2048.0));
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

impl WallExtraLayer {
    pub(super) fn texture_at(&self, time: f32) -> u32 {
        let Some((frames, seconds)) = &self.animation else { return self.texture_id };
        wall_sequence_frame(time, *seconds, frames.len())
            .map_or(self.texture_id, |i| frames[i])
    }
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
    pub(super) blood: Vec<u32>,
    pub(super) oil: Vec<u32>,
    pub(super) beam_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) beam_mgun: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) beam_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) proj_blaster: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) proj_sonic: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) rocket_glow: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) rocket_glow_offset: [f32; 3],
    pub(super) hb_fly_trail: Option<(PolyBlendSpec, Vec<u32>, Vec<TexCoordMod>)>,
    pub(super) hb_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) hb_wave: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) rocket_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) grenade_exp: Vec<(PolyBlendSpec, Vec<u32>)>,
    pub(super) rocket_sprays: Vec<(ParticleSprayConfig, u32)>,
    pub(super) grenade_sprays: Vec<(ParticleSprayConfig, u32)>,
    pub(super) bullet_sparks: Vec<(ParticleSprayConfig, u32)>,
    pub(super) sonic_cloud: Option<(ParticleSprayConfig, u32)>,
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
    pub(super) mark_wake_layers: Vec<crate::renderer::formats::resource::WallEffectLayer>,
    /// OG `Player.ses` Layer `1` damage overlay textures: `[Blood/bloodlevel1, Blood/bloodlevel2]`.
    pub(super) blood_overlay: [u32; 2],
    /// OG `Player.ses` robot (`lr300`) damage overlay procedures:
    /// `[Sparks::LightningBlue256_01, Sparks::LightningBlue256_02]`.
    pub(super) robot_damage_overlay: [u32; 2],
    pub(super) water_bubble: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) shock_wave: Option<ShockWaveMaterial>,
    pub(super) tele_out: Option<(ParticleSprayConfig, u32)>,
    pub(super) player_spawn: Option<(ParticleSprayConfig, u32)>,
    pub(super) screen_blood: Option<(PolyBlendSpec, Vec<u32>)>,
    pub(super) blood_trail: [Option<u32>; 2],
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
    pub(super) flow: Option<PoolGrowth>,
    pub(super) origin: [f32; 3],
    pub(super) polygons: Vec<SurfaceMarkPoly>,
    pub(super) tex_id: u32,
    pub(super) color: [f32; 4],
    pub(super) spawn_time: f32,
    pub(super) lifetime: f32,
    pub(super) fade_alpha_only: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PoolGrowth {
    pub(super) normal: [f32; 3],
    pub(super) angle: f32,
    pub(super) radius: f32,
    pub(super) last_time: Option<f32>,
}

impl PoolGrowth {
    pub(super) const DURATION: f32 = 1.5;
    pub(super) const INITIAL_RADIUS: f32 = 4.0;
    pub(super) const GROWTH_PER_FRAME: f32 = 1.0;

    // ClientSpawnVectorSpriteEffect (0x10011860) / ClientUpdateAndQueueSpriteEffects (0x10014010):
    // flags 0x2012, initial radius 4.0, +((flags >> 4) & 0xf) = +1.0 per client frame.
    pub(super) fn step(&mut self, now: f32) -> f32 {
        if self.last_time != Some(now) {
            self.radius += Self::GROWTH_PER_FRAME;
            self.last_time = Some(now);
        }
        self.radius
    }
}

/// Surface-oriented expanding ring spawned by HyperBlaster impact (`HBExpWave.ses`,
/// `ClientSpawnSpriteEffectAndSound` `0x10017e20`: media `0x28`, flags `0x272`,
/// `nSprite_kind = 2`, duration `0.25s`, start radius `1..5`, growth nibble `7` = `+7 u/frame`).
#[derive(Clone, Debug)]
pub(super) struct ExpandingSurfaceWave {
    pub(super) origin: [f32; 3],
    pub(super) normal: [f32; 3],
    pub(super) rot_angle: f32,
    pub(super) tex_id: u32,
    pub(super) start_time: f32,
    pub(super) duration: f32,
    pub(super) radius: f32,
    pub(super) grow_per_frame: f32,
    pub(super) last_step_time: Option<f32>,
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
pub(super) enum MovingWorldEffect {
    BloodTrail(BloodTrail),
    ShockWave(ShockWave),
}

#[derive(Clone, Debug)]
pub(super) struct BloodTrail {
    pub(super) sprite: AirBloodSprite,
    pub(super) origin: [f32; 3],
    pub(super) start: f32,
    pub(super) oil: bool,
    pub(super) seed: u32,
}

impl BloodTrail {
    pub(super) const LIFE: f32 = 2.0;
    pub(super) const INTERVAL: f32 = 0.15;

    pub(super) fn state(&self, now: f32) -> Option<AirBloodSpriteState> {
        let mut state = self.sprite.evaluate(now, self.origin, Self::LIFE - (now - self.start), Self::LIFE, 1, self.seed)?;
        // BloodTrail0/1 specify RgbGen FromClient, unlike the hit sprites.
        state.color[..3].fill(f32::from((0.988_235 * 255.0) as u8) / 255.0);
        Some(state)
    }
}

#[derive(Clone, Debug)]
pub(super) struct ShockWaveMaterial {
    pub(super) texture: u32,
    pub(super) blend: (u32, u32),
    pub(super) mods: Vec<TexCoordMod>,
}

#[derive(Clone, Debug)]
pub(super) struct ShockWave {
    pub(super) pos: [f32; 3],
    pub(super) traj_base: [f32; 3],
    pub(super) traj_start: f32,
    pub(super) prev_origin: [f32; 3],
    pub(super) velocity: [f32; 3],
    pub(super) orient_dir: [f32; 3],
    pub(super) start: f32,
    pub(super) age: f32,
    pub(super) bounces: u8,
    pub(super) last_step_time: Option<f32>,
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
    pub(super) alt_color: [f32; 4],
    pub(super) u_start: f32,
    pub(super) u_end: f32,
    pub(super) last_step_time: Option<f32>,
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

pub(super) fn push_capped<T>(items: &mut Vec<T>, cap: usize, item: T) {
    if items.len() >= cap {
        items.remove(0);
    }
    items.push(item);
}

#[inline]
pub fn lcg_next(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *seed
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DeterministicRngMode {
    Off,
    Const(f32),
    MsvcLcg,
}

static MSVC_LCG_STATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

thread_local! {
    static DETERMINISTIC_RNG_TLS: std::cell::Cell<Option<(DeterministicRngMode, u32)>> =
        const { std::cell::Cell::new(None) };
}

/// Thread-local deterministic RNG override for unit tests (avoids racing global state).
pub(crate) struct ScopedDeterministicRng(Option<(DeterministicRngMode, u32)>);

impl ScopedDeterministicRng {
    pub(crate) fn constant(value: i32) -> Self {
        let val = ((value & 0x7fff) as f32) / 32767.0;
        let prev = DETERMINISTIC_RNG_TLS.with(|slot| slot.replace(Some((DeterministicRngMode::Const(val), 0))));
        Self(prev)
    }

    pub(crate) fn lcg(seed: u32) -> Self {
        let prev = DETERMINISTIC_RNG_TLS.with(|slot| slot.replace(Some((DeterministicRngMode::MsvcLcg, seed))));
        Self(prev)
    }
}

impl Drop for ScopedDeterministicRng {
    fn drop(&mut self) {
        let prev = self.0;
        DETERMINISTIC_RNG_TLS.with(|slot| slot.set(prev));
    }
}

/// Optional deterministic RNG override via `SHINE_AI_DETERMINISTIC`:
/// - `1`, `true`, or `const` => `const:16383` (`16383.0 / 32767.0 ≈ 0.499985`), matching
///   `Shine.exe` under `SHINE_DETERMINISTIC_RNG=const:16383`.
/// - `const:<N>` => `((N & 0x7fff) as f32) / 32767.0`.
/// - `lcg` or `lcg:<seed>` => pinned MSVC-compatible LCG (`state * 214013 + 2531011`),
///   matching `src/win32_bridge/deterministic.rs`.
pub(crate) fn deterministic_rng_mode() -> DeterministicRngMode {
    static MODE: std::sync::OnceLock<DeterministicRngMode> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let Ok(raw) = std::env::var("SHINE_AI_DETERMINISTIC") else {
            return DeterministicRngMode::Off;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "0" || trimmed.eq_ignore_ascii_case("false") {
            return DeterministicRngMode::Off;
        }
        if trimmed == "1"
            || trimmed.eq_ignore_ascii_case("true")
            || trimmed.eq_ignore_ascii_case("const")
        {
            return DeterministicRngMode::Const(16383.0 / 32767.0);
        }
        if let Some(rest) = trimmed
            .strip_prefix("const:")
            .or_else(|| trimmed.strip_prefix("CONST:"))
        {
            if let Ok(val) = rest.trim().parse::<i32>() {
                return DeterministicRngMode::Const(((val & 0x7fff) as f32) / 32767.0);
            }
            return DeterministicRngMode::Off;
        }
        if trimmed.eq_ignore_ascii_case("lcg") {
            MSVC_LCG_STATE.store(1, std::sync::atomic::Ordering::Relaxed);
            return DeterministicRngMode::MsvcLcg;
        }
        if let Some(rest) = trimmed
            .strip_prefix("lcg:")
            .or_else(|| trimmed.strip_prefix("LCG:"))
        {
            let seed = rest.trim().parse::<u32>().unwrap_or(1);
            MSVC_LCG_STATE.store(seed, std::sync::atomic::Ordering::Relaxed);
            return DeterministicRngMode::MsvcLcg;
        }
        DeterministicRngMode::Off
    })
}

fn msvc_lcg_next_i32() -> i32 {
    use std::sync::atomic::Ordering;
    let mut prev = MSVC_LCG_STATE.load(Ordering::Relaxed);
    loop {
        let next = prev.wrapping_mul(214_013).wrapping_add(2_531_011);
        match MSVC_LCG_STATE.compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return ((next >> 16) & 0x7fff) as i32,
            Err(actual) => prev = actual,
        }
    }
}

/// Returns an OG `rand()`-compatible integer in `0..=32767` honoring `SHINE_AI_DETERMINISTIC`
/// and thread-local `ScopedDeterministicRng`.
#[inline]
pub(crate) fn lcg_rand_i32(seed: &mut u32) -> i32 {
    let tls_val = DETERMINISTIC_RNG_TLS.with(|slot| match slot.get() {
        Some((DeterministicRngMode::Const(v), _)) => {
            Some(Some((v * 32767.0).round() as i32 & 0x7fff))
        }
        Some((DeterministicRngMode::MsvcLcg, s)) => {
            let next = s.wrapping_mul(214_013).wrapping_add(2_531_011);
            slot.set(Some((DeterministicRngMode::MsvcLcg, next)));
            Some(Some(((next >> 16) & 0x7fff) as i32))
        }
        Some((DeterministicRngMode::Off, _)) => Some(None),
        None => None,
    });
    if let Some(override_val) = tls_val {
        return match override_val {
            Some(v) => v,
            None => ((lcg_next(seed) >> 16) & 0x7fff) as i32,
        };
    }
    match deterministic_rng_mode() {
        DeterministicRngMode::Const(v) => (v * 32767.0).round() as i32 & 0x7fff,
        DeterministicRngMode::MsvcLcg => msvc_lcg_next_i32(),
        DeterministicRngMode::Off => ((lcg_next(seed) >> 16) & 0x7fff) as i32,
    }
}

#[inline]
pub fn lcg_unit_f32(seed: &mut u32) -> f32 {
    let tls_val = DETERMINISTIC_RNG_TLS.with(|slot| match slot.get() {
        Some((DeterministicRngMode::Const(v), _)) => Some(Some(v)),
        Some((DeterministicRngMode::MsvcLcg, s)) => {
            let next = s.wrapping_mul(214_013).wrapping_add(2_531_011);
            slot.set(Some((DeterministicRngMode::MsvcLcg, next)));
            Some(Some(((next >> 16) & 0x7fff) as f32 / 32767.0))
        }
        Some((DeterministicRngMode::Off, _)) => Some(None),
        None => None,
    });
    if let Some(override_val) = tls_val {
        return match override_val {
            Some(v) => v,
            None => ((lcg_next(seed) >> 16) & 0x7fff) as f32 / 32767.0,
        };
    }
    match deterministic_rng_mode() {
        DeterministicRngMode::Const(v) => v,
        DeterministicRngMode::MsvcLcg => msvc_lcg_next_i32() as f32 / 32767.0,
        DeterministicRngMode::Off => ((lcg_next(seed) >> 16) & 0x7fff) as f32 / 32767.0,
    }
}

#[inline]
pub(super) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(super) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(super) fn len3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

#[inline]
pub(super) fn normalize3_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let len = len3(v);
    if len > 1e-4 { [v[0] / len, v[1] / len, v[2] / len] } else { fallback }
}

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

impl PolyBlendInstance {
    pub(super) fn simple(origin: [f32; 3], spec: PolyBlendSpec, frames: Vec<u32>, start_time: f32) -> Self {
        Self {
            origin,
            end_origin: None,
            spec,
            frames,
            start_time,
            is_sky: false,
            sky_sun_dir: false,
            attached_lift: None,
            attached_rotator: None,
            targetname: None,
            enabled: true,
            fade_alpha: std::cell::Cell::new(1.0),
        }
    }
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
                // UpdateTextureLayerAnimatedFrame (0x200407c0): ftol((global_time - start_time) / frame_time) + offset.
                let mut raw = ((f64::from(time_sec) - f64::from(inst.start_time))
                    / f64::from(inst.spec.frame_seconds))
                    .trunc() as isize
                    + (orient_idx as isize * 2);
                if raw < 0 {
                    raw = 0;
                }
                if inst.spec.loop_anim {
                    inst.frames[(raw as usize) % inst.frames.len()]
                } else if (raw as usize) < inst.frames.len() {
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
            if inst.spec.is_beam && let Some(end) = inst.end_origin {
                glBegin(GL_QUADS);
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
                glEnd();
            } else {
                // EmitSpriteQuadVertices (0x2002f950): billboard lateral_axis is left (-cam_right).
                let ax_r = if orient.billboard {
                    [-right[0], -right[1], -right[2]]
                } else {
                    orient.right
                };
                let ax_u = if orient.billboard { up } else { orient.up };
                let rx = [ax_r[0] * w, ax_r[1] * w, ax_r[2] * w];
                let uy = [ax_u[0] * h, ax_u[1] * h, ax_u[2] * h];
                let corners = [
                    (
                        [center[0] + rx[0] + uy[0], center[1] + rx[1] + uy[1], center[2] + rx[2] + uy[2]],
                        (0.0, 0.0),
                    ),
                    (
                        [center[0] - rx[0] + uy[0], center[1] - rx[1] + uy[1], center[2] - rx[2] + uy[2]],
                        (1.0, 0.0),
                    ),
                    (
                        [center[0] - rx[0] - uy[0], center[1] - rx[1] - uy[1], center[2] - rx[2] - uy[2]],
                        (1.0, 1.0),
                    ),
                    (
                        [center[0] + rx[0] - uy[0], center[1] + rx[1] - uy[1], center[2] + rx[2] - uy[2]],
                        (0.0, 1.0),
                    ),
                ];
                // g_anPoly_blend_quad_indices (0x200a0530): [3, 0, 2, 2, 0, 1].
                glBegin(GL_TRIANGLES);
                for idx in [3, 0, 2, 2, 0, 1] {
                    let (v, (u, vt)) = corners[idx];
                    glTexCoord2f(u, vt);
                    glVertex3f(v[0], v[1], v[2]);
                }
                glEnd();
            }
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
    let mut next_f = || -> f32 { (lcg_next(&mut seed) >> 8) as f32 / ((1u32 << 24) as f32) };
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

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct CoronaOcclusion {
    frame: u64,
    visible: bool,
    transition: f32,
}

impl CoronaOcclusion {
    // RendOGL 2002bc20 / 20076e10. A missed submission resets visibility.
    pub(super) fn alpha(&mut self, frame: u64, now: f32, visible: bool, speed: f32) -> f32 {
        if self.frame.wrapping_add(1) != frame || self.frame == 0 || now < self.transition {
            self.visible = false;
            self.transition = now - 2.0;
        }
        self.frame = frame;
        if visible != self.visible {
            self.visible = visible;
            self.transition = now - 0.001;
        }
        let elapsed = (now - self.transition) * speed.max(0.0);
        (if visible { elapsed } else { 1.0 - elapsed }).clamp(0.0, 1.0)
    }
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
    pub(super) occlusion: std::cell::Cell<CoronaOcclusion>,
    pub(super) attached_lift: Option<usize>,
    pub(super) attached_rotator: Option<usize>,
    pub(super) targetname: Option<String>,
    pub(super) enabled: bool,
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
    pub(super) targetname: Option<String>,
    pub(super) loop_active: bool,
}

#[derive(Clone, Debug)]
pub(super) struct BreakableBrush {
    pub(super) model: usize,
    pub(super) first_node: i32,
    pub(super) origin: [f32; 3],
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

impl BreakableBrush {
    pub(super) fn local_point(&self, point: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| point[i] - self.origin[i])
    }

    pub(super) fn intersects(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        !self.broken && (0..3).all(|i| max[i] >= self.bounds_min[i] && min[i] <= self.bounds_max[i])
    }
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
    pub(super) restitution: f32,
}

#[derive(Clone, Debug)]
pub(super) struct SmokeTrailPuff {
    pub(super) pos: [f32; 3],
    pub(super) radius: f32,
    pub(super) grow_per_frame: f32,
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
    OilTrail,
}

pub const PLAYER_RADIUS: f32 = 16.0;
// Default standing bounds in ShineEng 0x101221a0: [-16,-16,0]..[16,16,64].
pub const PLAYER_HEIGHT: f32 = 64.0;
pub const PLAYER_EYE_HEIGHT: f32 = 48.0;
// ShineEng 0x10116dc1 sets the death deadline to server time + 2 seconds;
// ServerProcessClientMoveCommand tests current time strictly after it.
pub(super) const BOT_RESPAWN_DELAY: f32 = 2.0;
// ServerProcessClientMoveCommand passes this mask to player movement.
pub(super) const CONTENTS_SOLID_MASK: u32 = crate::renderer::formats::slv::PLAYER_MOVE_MASK;
pub(super) const CONTENTS_LAVA: u32 = 0x8;
pub(super) const CONTENTS_SLIME: u32 = 0x10;
pub(super) const CONTENTS_WATER: u32 = 0x20;
pub(super) const CONTENTS_LIQUID_MASK: u32 = CONTENTS_LAVA | CONTENTS_SLIME | CONTENTS_WATER;
pub(super) const CONTENTS_LADDER: u32 = 0x2000_0000;
/// Skip ground friction when standing on this surface (OG PlayerApplyMovementFriction 0x1011f9f0).
pub(super) const SURF_SLICK: u32 = 0x02;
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
    pub bypass_armor: bool,
    pub next_touch: std::cell::Cell<f32>,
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
    pub(super) submodel: usize,
    pub(super) demo_translation: Option<[f32; 3]>,
    pub(super) targetname: Option<String>,
    pub(super) target: Option<String>,
    pub(super) spawnflags: u32,
    pub(super) first_node: i32,
    pub(super) initial_bounds_min: [f32; 3],
    pub(super) bounds_min: [f32; 3],
    pub(super) bounds_max: [f32; 3],
    pub(super) trigger_min: [f32; 3],
    pub(super) trigger_max: [f32; 3],
    pub(super) extra_triggers: Vec<([f32; 3], [f32; 3])>,
    pub(super) wait: f32,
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
    /// Single-precision server time, leg deadline and integrated brush origin.
    pub(super) train_time: f32,
    pub(super) train_leg: Option<(f32, [f32; 3])>,
    pub(super) correction: Option<(f32, f32)>,
    /// Single-precision door/plat mover timing (`StepMoverTowardTarget` `0x10073870`).
    pub(super) door_time: f32,
    pub(super) door_leg: Option<(f32, f32)>,
    pub(super) door_correction: Option<(f32, f32)>,
    /// Next time this lift's trigger may fire (`0x1007006a` / `0x1011a410`).
    pub(super) trigger_cooldown_until: f32,
    pub(super) trigger_cooldown_sec: f32,
    /// Block/crush damage from `dmg` keyvalue (OG `func_train` defaults to 100.0 unless spawnflags & 4).
    pub(super) damage: f32,
    /// Cooldown until next blocked damage tick (OG `HandleTrainBlockedDamage`: 0.5s).
    pub(super) damage_cooldown: f32,
    pub(super) portal_areas: Option<(usize, usize)>,
    pub(super) portal_open: bool,
}

impl Lift {
    pub(super) fn displacement(&self) -> [f32; 3] {
        self.demo_translation.unwrap_or_else(|| self.direction.map(|d| d * self.offset))
    }

    pub(super) fn translation(&self) -> [f32; 3] {
        if let Some(t) = self.demo_translation { return t; }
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
    pub(super) submodel: usize,
    pub(super) targetname: Option<String>,
    pub(super) origin: [f32; 3],
    pub(super) axis: [f32; 3],
    pub(super) speed: f32,
    pub(super) starts_on: bool,
    pub(super) active: bool,
    pub(super) base_angle: f32,
    pub(super) changed_at: f32,
    pub(super) simulation_time: Option<f32>,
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
        self.angle_at(self.simulation_time.unwrap_or(time))
    }

    pub(super) fn angle_at(&self, time: f32) -> f32 {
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
        self.changed_at = self.simulation_time.unwrap_or(time);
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
    pub crush_damage: i32,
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

    /// Original `ShineEng.dll` entity classname corresponding to this pickup kind.
    pub fn og_classname(&self) -> &'static str {
        match self {
            PickupKind::Medipack => "item_medipack",
            PickupKind::Health { amount, overheal } => {
                if *overheal || *amount >= 100 {
                    "item_health_mega"
                } else if *amount >= 25 {
                    "item_health_large"
                } else if *amount >= 10 {
                    "item_health"
                } else {
                    "item_health_small"
                }
            }
            PickupKind::Armor { max_armor, .. } => {
                if *max_armor >= 200 {
                    "item_armor_body"
                } else if *max_armor >= 100 {
                    "item_armor_combat"
                } else {
                    "item_armor_jacket"
                }
            }
            PickupKind::Weapon { weapon_idx, .. } => match weapon_idx {
                1 => "weapon_machinegun",
                2 => "weapon_shotgun",
                3 => "weapon_grenadelauncher",
                4 => "weapon_railgun",
                5 => "weapon_rocketlauncher",
                6 => "weapon_hyperblaster",
                7 => "weapon_elektra",
                8 => "weapon_supersonic",
                _ => "weapon_pistol",
            },
            PickupKind::Ammo { weapon_idx, .. } => match weapon_idx {
                1 | 7 => "ammo_bullets",
                2 => "ammo_shells",
                3 => "ammo_grenades",
                4 => "ammo_slugs",
                5 => "ammo_rockets",
                6 | 8 => "ammo_cells",
                _ => "ammo_other",
            },
            PickupKind::Powerup(PowerupKind::Protector) => "item_protector",
            PickupKind::Powerup(PowerupKind::Boomer) => "item_boomer",
            PickupKind::Powerup(PowerupKind::Fatality) => "item_fatality",
            PickupKind::Powerup(PowerupKind::Pack) => "item_pack",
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
    if matches!(kind, PickupKind::Weapon { .. }) {
        // EffectLab shotgun: 2038 ms -> 358.2421875°, 2188 ms -> 24.609375°.
        let milliseconds = (time_sec * 1000.0) as u64;
        return (yaw + (milliseconds & 2047) as f32 * (360.0 / 2048.0)) % 360.0;
    }
    if matches!(
        kind,
        PickupKind::Armor { .. }
            | PickupKind::Powerup(PowerupKind::Fatality | PowerupKind::Boomer | PowerupKind::Protector)
    ) {
        (yaw + time_sec * 90.0) % 360.0
    } else {
        yaw
    }
}

#[derive(Clone, Debug)]
pub struct PickupItem {
    pub(crate) entity_slot: Option<usize>,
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
}

#[derive(Debug)]
pub(super) struct DominationClock {
    elapsed: f32,
    next_poll: f32,
    deadlines: [f32; 2],
}

impl Default for DominationClock {
    fn default() -> Self {
        Self { elapsed: 0.0, next_poll: 5.0, deadlines: [0.0; 2] }
    }
}

impl DominationClock {
    /// One scheduled think for the whole list (0x1006bb30, 0x10007910).
    pub(super) fn step(&mut self, dt: f32, points: &[DominationPoint], scores: &mut [i32; 2]) {
        if !dt.is_finite() || dt <= 0.0 || points.is_empty() { return; }
        self.elapsed += dt;
        if self.elapsed + 0.001 < self.next_poll { return; }
        self.next_poll = self.elapsed + 0.1;
        let mut owned = [0usize; 2];
        for point in points {
            match point.owner_team {
                1 => owned[0] += 1,
                2 => owned[1] += 1,
                _ => {}
            }
        }
        for (i, count) in owned.into_iter().enumerate() {
            // Losing every point leaves even an expired deadline armed.
            if count == 0 || self.deadlines[i] >= self.elapsed { continue; }
            if self.deadlines[i] != 0.0 {
                scores[i] = scores[i].saturating_add(1);
            }
            self.deadlines[i] = self.elapsed + 2.0 * points.len() as f32 / count as f32;
        }
    }
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub clock: super::projectile::ProjectileClock,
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
    /// Rounded `[pitch_deg, yaw_deg]` captured from spawn velocity (`InitializeGrenadeProjectile` 0x1005e9e0).
    pub launch_angles: Option<[f32; 2]>,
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
            // GrenadeFuseThink (0x1005ec70): detonate after g_cvar_w_grenade_delay (2.2s).
            3 => 2.2,
            // InitializeBlasterProjectile schedules detonation at server time + 60.
            6 | 8 => 60.0,
            // ExpireProjectileAfter60Seconds (0x1005f470), checked every 0.1 s.
            5 => 60.0,
            _ => 4.0,
        }
    }

    /// Advance the blaster only as far as its expiry, even for a long update.
    pub fn blaster_step_time(&mut self, dt: f32) -> (f32, bool) {
        let step = dt.max(0.0).min(self.ttl.max(0.0));
        self.ttl = (self.ttl - step).max(0.0);
        (step, self.ttl <= 0.0)
    }

    /// Reflects grenade velocity across `normal` with `0.65` restitution and returns whether
    /// it settles, matching `EntityMoveTrajectoryWithCollision` (`0x1004bb30`) for `dwFlags & 0x800000`.
    pub fn bounce_grenade(vel: &mut [f32; 3], normal: [f32; 3]) -> bool {
        let vn = vel[0] * normal[0] + vel[1] * normal[1] + vel[2] * normal[2];
        for i in 0..3 {
            vel[i] = (vel[i] - 2.0 * vn * normal[i]) * 0.65;
        }
        let speed = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
        if normal[2] > 0.2 && speed < 40.0 {
            *vel = [0.0; 3];
            true
        } else {
            false
        }
    }
}

#[test]
pub(super) fn grenade_bounce_matches_og_restitution_and_speed_settle() {
    // Shallow floor bounce keeps moving when 3D speed >= 40 even though vel.z < 40.
    let mut vel = [400.0, 0.0, -50.0];
    assert!(!Projectile::bounce_grenade(&mut vel, [0.0, 0.0, 1.0]));
    assert!((vel[0] - 260.0).abs() < 1e-4);
    assert!((vel[1] - 0.0).abs() < 1e-4);
    assert!((vel[2] - 32.5).abs() < 1e-4);

    // Slow hit on upward-facing surface (normal.z > 0.2) settles.
    let mut slow_floor = [20.0, 0.0, -30.0];
    assert!(Projectile::bounce_grenade(&mut slow_floor, [0.0, 0.0, 1.0]));
    assert_eq!(slow_floor, [0.0; 3]);

    // Slow hit on wall (normal.z <= 0.2) does not settle.
    let mut slow_wall = [-20.0, 0.0, 0.0];
    assert!(!Projectile::bounce_grenade(&mut slow_wall, [1.0, 0.0, 0.0]));
    assert!((slow_wall[0] - 13.0).abs() < 1e-4);

    // Slow hit on sloped surface (0.2 < normal.z <= 0.7) settles when 3D speed < 40.
    let inv = std::f32::consts::FRAC_1_SQRT_2;
    let mut slow_slope = [0.0, 0.0, -30.0];
    assert!(Projectile::bounce_grenade(&mut slow_slope, [inv, 0.0, inv]));
    assert_eq!(slow_slope, [0.0; 3]);
}

#[test]
pub(super) fn blaster_lifetime_limits_last_step_and_preserves_other_weapon_defaults() {
    assert_eq!(Projectile::initial_lifetime(6), 60.0);
    assert_eq!(Projectile::initial_lifetime(3), 2.2);
    assert_eq!(Projectile::initial_lifetime(5), 60.0);
    let mut projectile = Projectile { clock: Default::default(), weapon_idx: 6, pos: [0.0; 3], vel: [0.0; 3],
        gravity: 0.0, bounce: false, color: [0.0; 3], ttl: 60.0, in_water: false, spawn_time: 0.0, next_trail_time: 0.0, owner_bot: None, launch_angles: None };
    assert_eq!(projectile.blaster_step_time(59.5), (59.5, false));
    assert_eq!(projectile.blaster_step_time(1.0), (0.5, true));
    assert_eq!(projectile.blaster_step_time(1.0), (0.0, true));
}

#[derive(Clone, Debug)]
pub struct ImpactEffect {
    pub(crate) sprite: AirBloodSprite,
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
    pub(super) angle_deg: f32,
    pub(super) color: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AirBloodSprite {
    last_frame: std::cell::Cell<Option<(f32, f32)>>,
    pub(crate) angle_deg: Option<f32>,
}

impl AirBloodSprite {
    // ClientUpdateAndQueueSpriteEffects (0x10014010): flags 0x612 add
    // one unit before drawing, independent of the elapsed time.
    pub(crate) fn step(&self, now: f32) -> f32 {
        let previous = match self.last_frame.get() {
            Some((time, radius)) if time == now => return radius,
            Some((_, radius)) => radius,
            None => 20.0,
        };
        let radius = previous + 1.0;
        self.last_frame.set(Some((now, radius)));
        radius
    }

    pub(super) fn evaluate(
        &self,
        now: f32,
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
        let variant_idx = ((frac * variant_count as f32).floor() as usize).min(variant_count - 1);
        let angle_deg = self.angle_deg.unwrap_or_else(|| {
            let mut seed = seed;
            let seed_u = (lcg_next(&mut seed) >> 16) & 0x7fff;
            ((seed_u as f32 * 3.051_851e-5) - 0.5) * 2.0 * 360.0
        });
        let alpha = ((1.0 - frac) * 255.0) as u8;
        Some(AirBloodSpriteState {
            origin: [origin[0], origin[1], origin[2] - frac * 50.0],
            radius: self.step(now),
            variant_idx,
            angle_deg,
            color: [1.0, 1.0, 1.0, f32::from(alpha) / 255.0],
        })
    }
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
    pub(super) cull_mode: u8,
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
    /// Per-vertex alias group index (`0..8`) from the model's `FileAlias` SMS `Group`/`Bone` declarations.
    pub(super) vertex_group: Vec<Option<usize>>,
    /// True for robotic models (`lr300`), which use electric damage overlays instead of blood.
    pub(super) is_robotic: bool,
}

pub(super) fn player_alias_groups(data: &Path, model: &[u8], bones: &[Vec<u8>]) -> Vec<Option<usize>> {
    player_alias_groups_layered(&crate::engine::custom_maps::DataLayers::single(data.to_path_buf()), model, bones)
}

pub(super) fn player_alias_groups_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
    bones: &[Vec<u8>],
) -> Vec<Option<usize>> {
    use crate::renderer::formats::sms_animation::{alias_basename, parse_bone_groups};
    let Some(model_str) = std::str::from_utf8(model).ok() else { return vec![None; bones.len()]; };
    let descriptor = format!("{model_str}.txt");
    let Some(text) = layers.find_relative_file_ci(&["models", "players", &descriptor])
        .and_then(|p| std::fs::read_to_string(p).ok())
    else {
        return vec![None; bones.len()];
    };
    let Some(alias_name) = alias_basename(&text).map(|a| format!("{a}.sms")) else {
        return vec![None; bones.len()];
    };
    let Some(alias_text) = layers.find_relative_file_ci(&["models", "players", &alias_name])
        .and_then(|p| std::fs::read_to_string(p).ok())
    else {
        return vec![None; bones.len()];
    };
    parse_bone_groups(&alias_text, bones)
        .map(|(_, mapping)| mapping)
        .unwrap_or_else(|_| vec![None; bones.len()])
}

/// Map a hit position on a player/bot bounding box to the OG bone alias group index
/// (`0`=RLeg, `1`=LLeg, `2`=Pelvis, `3`=Chest, `4`=Head, `5`=RHand, `6`=LHand).
/// Uses OG `RespawnClientEntity` (`0x10117a80`) `PLAYER_HEIGHT = 64.0` / `nViewheight = 55`
/// thresholds (`< 30.0` legs, `30.0..=51.0` torso/pelvis/arms, `> 51.0` head) so that
/// straight-ahead shots at `ShineNative`'s `PLAYER_EYE_HEIGHT` (`48.0`) hit Chest, not Head.
pub fn hit_group_for_bot_hit(
    hit_pos: [f32; 3],
    feet: [f32; 3],
    yaw_deg: f32,
    view_height: f32,
) -> usize {
    let dz = hit_pos[2] - feet[2];
    let yaw_rad = yaw_deg.to_radians();
    let (sy, cy) = yaw_rad.sin_cos();
    // Local lateral axis (right = forward x up = [sy, -cy, 0] for entity yaw facing [cy, sy, 0]).
    let dx = hit_pos[0] - feet[0];
    let dy = hit_pos[1] - feet[1];
    let right = dx * sy - dy * cy;
    let og_view_height = view_height.max(55.0);
    let leg_top = 30.0 * (og_view_height / 55.0);
    let pelvis_top = 36.0 * (og_view_height / 55.0);
    let chest_top = og_view_height - 4.0;
    if dz < leg_top {
        if right >= 0.0 { 0 } else { 1 } // RLeg / LLeg
    } else if dz < pelvis_top {
        2 // Pelvis
    } else if dz > chest_top {
        4 // Head
    } else if right > 8.0 {
        5 // RHand
    } else if right < -8.0 {
        6 // LHand
    } else {
        3 // Chest
    }
}

pub(super) fn player_weapon_bone(data: &Path, model: &[u8], bones: &[Vec<u8>]) -> Option<usize> {
    player_weapon_bone_layered(&crate::engine::custom_maps::DataLayers::single(data.to_path_buf()), model, bones)
}

pub(super) fn player_weapon_bone_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
    bones: &[Vec<u8>],
) -> Option<usize> {
    use crate::renderer::formats::sms_animation::{alias_basename, parse_named_bone_aliases, resolve_bone_alias};
    let descriptor = format!("{}.txt", std::str::from_utf8(model).ok()?);
    let text = std::fs::read_to_string(layers.find_relative_file_ci(&["models", "players", &descriptor])?).ok()?;
    let alias = format!("{}.sms", alias_basename(&text)?);
    let text = std::fs::read_to_string(layers.find_relative_file_ci(&["models", "players", &alias])?).ok()?;
    resolve_bone_alias(&parse_named_bone_aliases(&text).ok()?, bones, b"Weapon")
}

// Prefer the model's compiled actions; some shipped players only have the
// FileAnim text script named by their descriptor.
pub(super) fn player_animation_actions(data: &Path, model: &[u8]) -> Vec<crate::renderer::formats::sma::Action> {
    player_animation_actions_layered(&crate::engine::custom_maps::DataLayers::single(data.to_path_buf()), model)
}

pub(super) fn player_animation_actions_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
) -> Vec<crate::renderer::formats::sma::Action> {
    use crate::renderer::formats::{sma::parse_actions, sms_animation::{animation_basename, parse_player_actions}};
    let Ok(name) = std::str::from_utf8(model) else { return Vec::new() };
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Vec::new();
    }
    let compiled = format!("{name}.sma");
    if let Some(actions) = layers.find_relative_file_ci(&["models", "players", &compiled])
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| parse_actions(&bytes).ok())
        .filter(|actions| !actions.is_empty())
    {
        return actions;
    }
    let descriptor = format!("{name}.txt");
    let Some(text) = layers.find_relative_file_ci(&["models", "players", &descriptor])
        .and_then(|path| std::fs::read_to_string(path).ok()) else { return Vec::new() };
    let Some(basename) = animation_basename(&text) else { return Vec::new() };
    let script = format!("{basename}.sms");
    layers.find_relative_file_ci(&["models", "players", &script])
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
        assert_eq!((end.frame, end.next_frame, end.fraction), (41, 41, 0.0));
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
#[cfg(test)]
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

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) struct BotAnimParams {
    pub(super) velocity: [f32; 3],
    pub(super) yaw_deg: f32,
    pub(super) aim_pitch_deg: f32,
    pub(super) time_sec: f32,
    pub(super) fire_age: Option<f32>,
    pub(super) aiming: bool,
    pub(super) active_weapon: usize,
    pub(super) switch_remaining: f32,
    #[allow(dead_code)]
    pub(super) pain_remaining: f32,
    pub(super) on_ground: bool,
    pub(super) crouching: bool,
    pub(super) water_level: u8,
}

/// Returns the OG `ShineEng.dll` `ClientSelectLocomotionAnimation` (`0x10011370`)
/// direction octant (`0`=fwd, `1..=3`=strafe left, `4`=back, `5..=7`=strafe right)
/// and hip yaw override (`+30.0°` for `1..=3` via `ClientStartRunningWithPositiveHipOffset`
/// `0x100112b0`, `-30.0°` for `5..=7` via `ClientStartRunningWithNegativeHipOffset` `0x100111f0`).
pub(super) fn bot_move_direction_and_hip_yaw(velocity: [f32; 3], body_yaw_deg: f32) -> (i32, f32) {
    let vel_yaw = velocity[1].atan2(velocity[0]).to_degrees();
    let rel = (vel_yaw - body_yaw_deg + 22.5).rem_euclid(360.0);
    let octant = (rel / 45.0).floor() as i32;
    let hip_yaw = match octant {
        1..=3 => 30.0,
        5..=7 => -30.0,
        _ => 0.0,
    };
    (octant, hip_yaw)
}

/// OG `ShineEng.dll` per-weapon 3rd-person firing action name and loop end frame
/// (`g_sAnimDesc_CL3P_Firing_*_Loop` at `0x1016d3c8..0x1016d4e0`).
pub(super) fn weapon_fire_anim_spec(weapon: usize) -> (&'static [u8], u16) {
    match weapon {
        1 => (b"firing_machinegun", 25),
        2 => (b"firing_shotgun2", 10),
        3 => (b"firing_glauncher", 40),
        4 => (b"firing_rifle", 15),
        5 => (b"firing_rlauncher", 14),
        6 => (b"firing_blaster", 3),
        7 | 8 => (b"firing_sonic", 20),
        _ => (b"firing_pistol", 5),
    }
}

/// OG `ShineEng.dll` per-weapon 3rd-person running action name and loop end frame
/// (`g_sAnimDesc_CL3P_Running_*_Loop` at `0x1016d120..0x1016d238`).
pub(super) fn weapon_run_anim_spec(weapon: usize) -> (&'static [u8], u16) {
    match weapon {
        1 => (b"running_machinegun", 29),
        2 => (b"running_shotgun2", 29),
        3 => (b"running_glauncher", 29),
        4 => (b"running_rifle", 29),
        5 => (b"running_rlauncher", 29),
        6 => (b"running_blaster", 29),
        7 | 8 => (b"running_sonic", 29),
        _ => (b"running_pistol2", 20),
    }
}

/// OG `ShineEng.dll` per-weapon 3rd-person standing action name (`0x1016cea0..0x1016cfb8`).
pub(super) fn weapon_stay_anim_name(weapon: usize) -> &'static [u8] {
    match weapon {
        1 => b"staying_machinegun3",
        2 => b"staying_shotgun2",
        3 => b"staying_glauncher",
        4 => b"staying_rifle",
        5 => b"staying_rlauncher",
        6 => b"staying_blaster",
        7 | 8 => b"staying_sonic",
        _ => b"staying_pistol",
    }
}

/// OG `ShineEng.dll` per-weapon 3rd-person switching action name and total end frame
/// (`g_sAnimDesc_CL3P_Switch_*_Holster`/`Draw` at `0x1016c878..0x1016cad0`).
pub(super) fn weapon_switch_anim_spec(weapon: usize) -> (&'static [u8], u16) {
    match weapon {
        1 => (b"switching_machinegun", 60),
        2 => (b"switching_shotgun2", 35),
        3 => (b"switching_glauncher", 65),
        4 => (b"switching_rifle", 70),
        5 => (b"switching_rlauncher", 39),
        6 => (b"switching_blaster", 80),
        7 | 8 => (b"switching_sonic", 60),
        _ => (b"switching_pistol", 20),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LegAnimState {
    Staying,
    Running,
    WalkBack,
    Jumping,
    Swimming,
    StepLeft,
    StepRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UpperAnimState {
    Staying,
    Running,
    Aiming,
    Firing,
    Switching,
}

#[derive(Clone, Copy, Debug)]
struct LiveClip {
    action_name: &'static [u8],
    fallback_name: &'static [u8],
    start_frame: u16,
    end_frame: u16,
    frame_time_scale: f32,
    looping: bool,
    frame: f32,
}

impl LiveClip {
    fn new(
        action_name: &'static [u8],
        fallback_name: &'static [u8],
        start_frame: u16,
        end_frame: u16,
        frame_time_scale: f32,
        looping: bool,
    ) -> Self {
        Self {
            action_name,
            fallback_name,
            start_frame,
            end_frame,
            frame_time_scale,
            looping,
            frame: f32::from(start_frame),
        }
    }

    fn advance(&mut self, dt: f32) -> bool {
        if !dt.is_finite() || dt <= 0.0 || self.end_frame <= self.start_frame {
            return !self.looping;
        }
        // Shipped player actions use FrameTime = 0.033s (30.303 Hz).
        let step_time = 0.033 * self.frame_time_scale.max(0.05);
        self.frame += dt / step_time;
        let span = f32::from(self.end_frame - self.start_frame);
        if self.looping {
            self.frame = f32::from(self.start_frame) + (self.frame - f32::from(self.start_frame)).rem_euclid(span);
            false
        } else if self.frame >= f32::from(self.end_frame) {
            self.frame = f32::from(self.end_frame);
            true
        } else {
            false
        }
    }

    fn to_pose_slot(
        self,
        actions: &[crate::renderer::formats::sma::Action],
        blend_mode: u32,
    ) -> Option<crate::renderer::formats::sma::PoseSlot> {
        let (action_index, action) = actions.iter().enumerate()
            .find(|(_, a)| a.name.eq_ignore_ascii_case(self.action_name))
            .or_else(|| actions.iter().enumerate().find(|(_, a)| a.name.eq_ignore_ascii_case(self.fallback_name)))?;
        let max_key = action.tracks.iter().flat_map(|t| t.keys.iter()).map(|k| k.frame).max().unwrap_or(0);
        let max_end = self.end_frame.min(max_key);
        let clamped_start = self.start_frame.min(max_end);
        let f = self.frame.clamp(f32::from(clamped_start), f32::from(max_end));
        let cur = f.floor() as u16;
        let next = if cur >= max_end {
            if self.looping && max_end > clamped_start { clamped_start } else { max_end }
        } else {
            cur + 1
        };
        let frac = if cur >= max_end && !self.looping { 0.0 } else { f.fract() };
        Some(crate::renderer::formats::sma::PoseSlot {
            action_index,
            frame: cur,
            next_frame: next,
            flags: 8,
            blend_mode,
            fraction: frac,
            first: i32::from(clamped_start),
            last: i32::from(max_end),
            mode6_progress: None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PlayerAnimInput {
    pub(super) velocity: [f32; 3],
    pub(super) yaw_deg: f32,
    pub(super) aim_pitch_deg: f32,
    pub(super) active_weapon: usize,
    pub(super) aiming: bool,
    pub(super) fired: bool,
    pub(super) switching: bool,
    pub(super) switch_progress: Option<f32>,
    pub(super) on_ground: bool,
    pub(super) jumped: bool,
    pub(super) crouching: bool,
    pub(super) water_level: u8,
}

/// Stateful per-actor third-person animation controller matching OG `ShineEng.dll`
/// (`0x100104f0..0x10011650`) with smooth crossfade transitions, hysteresis against
/// knockback/boundary flickers, and smoothed bone rotation overrides.
#[derive(Clone, Debug)]
pub(super) struct PlayerAnimState {
    pub(super) replay_slots: Option<Vec<crate::renderer::formats::sma::PoseSlot>>,
    leg_state: LegAnimState,
    leg_clip: LiveClip,
    leg_prev: Option<(LiveClip, f32, f32)>,
    upper_state: UpperAnimState,
    upper_weapon: usize,
    upper_clip: LiveClip,
    upper_prev: Option<(LiveClip, f32, f32)>,
    legs_yaw: f32,
    initialized: bool,
    off_ground_time: f32,
    jump_elapsed: f32,
    pending_leg: Option<(LegAnimState, f32)>,
    smooth_waist_fire: f32,
    smooth_waist_pitch: f32,
    smooth_hip_yaw: f32,
}

impl Default for PlayerAnimState {
    fn default() -> Self {
        Self::new(0, 0.0)
    }
}

impl PlayerAnimState {
    pub(super) fn new(weapon: usize, yaw_deg: f32) -> Self {
        Self {
            replay_slots: None,
            leg_state: LegAnimState::Staying,
            leg_clip: Self::clip_for_leg(LegAnimState::Staying),
            leg_prev: None,
            upper_state: UpperAnimState::Staying,
            upper_weapon: weapon,
            upper_clip: Self::clip_for_upper(UpperAnimState::Staying, weapon),
            upper_prev: None,
            legs_yaw: yaw_deg,
            initialized: false,
            off_ground_time: 0.0,
            jump_elapsed: 0.0,
            pending_leg: None,
            smooth_waist_fire: 0.0,
            smooth_waist_pitch: 0.0,
            smooth_hip_yaw: 0.0,
        }
    }

    pub(super) fn reset(&mut self, weapon: usize, yaw_deg: f32) {
        *self = Self::new(weapon, yaw_deg);
        self.initialized = true;
    }

    #[cfg(test)]
    pub(super) fn leg_state(&self) -> LegAnimState {
        self.leg_state
    }

    #[cfg(test)]
    pub(super) fn upper_state(&self) -> UpperAnimState {
        self.upper_state
    }

    #[cfg(test)]
    pub(super) fn is_leg_crossfading(&self) -> bool {
        self.leg_prev.is_some()
    }

    #[cfg(test)]
    pub(super) fn leg_frame(&self) -> f32 {
        self.leg_clip.frame
    }

    fn clip_for_leg(state: LegAnimState) -> LiveClip {
        match state {
            LegAnimState::Staying => LiveClip::new(b"staying_legs", b"staying_legs", 0, 40, 2.0, true),
            LegAnimState::Running => LiveClip::new(b"running_legs", b"running_legs", 0, 29, 0.75, true),
            LegAnimState::WalkBack => LiveClip::new(b"walkback_legs", b"running_legs", 0, 40, 1.0, true),
            LegAnimState::Jumping => LiveClip::new(b"jumping_legs", b"staying_legs", 5, 34, 0.8, false),
            LegAnimState::Swimming => LiveClip::new(b"swim_3_baked_45grade", b"running_legs", 0, 30, 1.0, true),
            LegAnimState::StepLeft => LiveClip::new(b"steparoundleft3_legs", b"staying_legs", 0, 30, 0.5, false),
            LegAnimState::StepRight => LiveClip::new(b"steparoundright3_legs", b"staying_legs", 0, 30, 0.5, false),
        }
    }

    fn clip_for_upper(state: UpperAnimState, weapon: usize) -> LiveClip {
        match state {
            UpperAnimState::Staying => {
                let name = weapon_stay_anim_name(weapon);
                LiveClip::new(name, b"staying_pistol", 0, 5, 1.0, true)
            }
            UpperAnimState::Running => {
                let (name, end) = weapon_run_anim_spec(weapon);
                LiveClip::new(name, b"running_pistol2", 0, end, 0.75, true)
            }
            UpperAnimState::Aiming => {
                let (name, _) = weapon_fire_anim_spec(weapon);
                LiveClip::new(name, b"firing_pistol", 0, 0, 1.0, true)
            }
            UpperAnimState::Firing => {
                let (name, end) = weapon_fire_anim_spec(weapon);
                LiveClip::new(name, b"firing_pistol", 0, end, 0.8, false)
            }
            UpperAnimState::Switching => {
                let (name, end) = weapon_switch_anim_spec(weapon);
                LiveClip::new(name, b"switching_pistol", 0, end, 1.0, false)
            }
        }
    }

    fn transition_leg(&mut self, next: LegAnimState, blend_dur: f32) {
        if self.leg_state == next {
            return;
        }
        self.leg_prev = Some((self.leg_clip, 0.0, blend_dur.max(0.01)));
        self.leg_state = next;
        self.leg_clip = Self::clip_for_leg(next);
        if next == LegAnimState::Jumping {
            self.jump_elapsed = 0.0;
        }
        self.pending_leg = None;
    }

    fn transition_upper(&mut self, next: UpperAnimState, weapon: usize, blend_dur: f32, force_restart: bool) {
        if !force_restart && self.upper_state == next && self.upper_weapon == weapon {
            return;
        }
        if blend_dur > 0.0 {
            self.upper_prev = Some((self.upper_clip, 0.0, blend_dur));
        } else {
            self.upper_prev = None;
        }
        self.upper_state = next;
        self.upper_weapon = weapon;
        self.upper_clip = Self::clip_for_upper(next, weapon);
    }

    pub(super) fn step(&mut self, input: PlayerAnimInput, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        if !self.initialized {
            self.legs_yaw = input.yaw_deg;
            self.upper_weapon = input.active_weapon;
            self.upper_clip = Self::clip_for_upper(self.upper_state, input.active_weapon);
            self.initialized = true;
        }

        if input.on_ground {
            self.off_ground_time = 0.0;
        } else {
            self.off_ground_time += dt;
        }

        // Advance active leg clip and crossfade.
        let leg_done = self.leg_clip.advance(dt);
        if let Some((ref mut prev, ref mut elapsed, dur)) = self.leg_prev {
            prev.advance(dt);
            *elapsed += dt;
            if *elapsed >= dur {
                self.leg_prev = None;
            }
        }
        if self.leg_state == LegAnimState::Jumping {
            self.jump_elapsed += dt;
        }

        let horiz_speed = input.velocity[0].hypot(input.velocity[1]);
        let was_moving = matches!(self.leg_state, LegAnimState::Running | LegAnimState::WalkBack);
        let moving = if was_moving { horiz_speed > 10.0 } else { horiz_speed > 15.0 };

        // Compute desired locomotion state with angular hysteresis around octant 4 (180°).
        let desired_ground_leg = if moving {
            let vel_yaw = input.velocity[1].atan2(input.velocity[0]).to_degrees();
            let rel = (vel_yaw - input.yaw_deg).rem_euclid(360.0);
            let back_offset = (rel - 180.0).abs();
            let walk_back = if self.leg_state == LegAnimState::WalkBack {
                back_offset < 32.0
            } else {
                back_offset < 22.5
            };
            if walk_back { LegAnimState::WalkBack } else { LegAnimState::Running }
        } else {
            LegAnimState::Staying
        };

        // Determine target leg state (matching OG `ClientUpdatePlayerModelAnimation` 0x10011650):
        // - Swimming overrides everything when submerged.
        // - Jumping ONLY triggers on a genuine jump or sustained fall (> 0.22s off ground),
        //   never from brief bullet knockback bumps.
        // - Standing/Running/WalkBack changes are debounced (~0.09s) so 1-2 frame knockback
        //   spikes cannot make the animation blink.
        if input.water_level >= 3 {
            self.transition_leg(LegAnimState::Swimming, 0.16);
            self.legs_yaw = input.yaw_deg;
        } else if input.jumped
            || (!input.on_ground
                && self.leg_state != LegAnimState::Jumping
                && (input.velocity[2] > 140.0 || self.off_ground_time > 0.22))
        {
            self.transition_leg(LegAnimState::Jumping, 0.12);
            self.legs_yaw = input.yaw_deg;
        } else if self.leg_state == LegAnimState::Jumping {
            if (input.on_ground && self.jump_elapsed >= 0.08) || leg_done {
                self.transition_leg(desired_ground_leg, 0.14);
            }
            self.legs_yaw = input.yaw_deg;
        } else if matches!(self.leg_state, LegAnimState::StepLeft | LegAnimState::StepRight) {
            if moving {
                self.transition_leg(desired_ground_leg, 0.14);
                self.legs_yaw = input.yaw_deg;
            } else if leg_done {
                self.transition_leg(LegAnimState::Staying, 0.14);
            }
        } else if desired_ground_leg != self.leg_state {
            // Debounce sudden direction/speed reversals (e.g. bullet knockback).
            let debounce = if self.leg_state == LegAnimState::Swimming { 0.0 } else { 0.09 };
            if debounce == 0.0 {
                self.transition_leg(desired_ground_leg, 0.16);
            } else {
                match self.pending_leg {
                    Some((cand, elapsed)) if cand == desired_ground_leg => {
                        if elapsed + dt >= debounce {
                            self.transition_leg(desired_ground_leg, 0.16);
                        } else {
                            self.pending_leg = Some((cand, elapsed + dt));
                        }
                    }
                    _ => {
                        self.pending_leg = Some((desired_ground_leg, dt));
                    }
                }
            }
        } else {
            self.pending_leg = None;
            if self.leg_state == LegAnimState::Staying {
                let mut dyaw = (input.yaw_deg - self.legs_yaw).rem_euclid(360.0);
                if dyaw > 180.0 {
                    dyaw -= 360.0;
                }
                if dyaw >= 45.0 {
                    self.legs_yaw = input.yaw_deg;
                    self.transition_leg(LegAnimState::StepLeft, 0.12);
                } else if dyaw <= -45.0 {
                    self.legs_yaw = input.yaw_deg;
                    self.transition_leg(LegAnimState::StepRight, 0.12);
                }
            } else {
                self.legs_yaw = input.yaw_deg;
            }
        }

        // Advance upper-body clip and crossfade.
        let upper_done = self.upper_clip.advance(dt);
        if let Some((ref mut prev, ref mut elapsed, dur)) = self.upper_prev {
            prev.advance(dt);
            *elapsed += dt;
            if *elapsed >= dur {
                self.upper_prev = None;
            }
        }

        if input.switching {
            self.transition_upper(UpperAnimState::Switching, input.active_weapon, 0.10, false);
            if let Some(prog) = input.switch_progress {
                let span = f32::from(self.upper_clip.end_frame.saturating_sub(self.upper_clip.start_frame));
                self.upper_clip.frame = f32::from(self.upper_clip.start_frame) + prog.clamp(0.0, 1.0) * span;
            }
        } else if input.fired {
            let blend = if matches!(self.upper_state, UpperAnimState::Firing | UpperAnimState::Aiming)
                && self.upper_weapon == input.active_weapon
            {
                0.04
            } else {
                0.08
            };
            self.transition_upper(UpperAnimState::Firing, input.active_weapon, blend, true);
        } else if self.upper_state == UpperAnimState::Firing && self.upper_weapon == input.active_weapon && !upper_done {
            // Let the active weapon's full firing animation play out cleanly.
        } else if input.aiming {
            self.transition_upper(UpperAnimState::Aiming, input.active_weapon, 0.12, false);
        } else if self.leg_state == LegAnimState::Running {
            self.transition_upper(UpperAnimState::Running, input.active_weapon, 0.16, false);
        } else {
            self.transition_upper(UpperAnimState::Staying, input.active_weapon, 0.16, false);
        }

        // Smooth bone rotation overrides (`Waist`, `Neck`, `L_hip`, `R_hip`).
        // OG `ClientSelectWeaponAnimationForMovement` (0x100110f0): Waist +32.76° is ONLY
        // applied during `running_legs` (`AF_TAG_RUNNING`), because `staying_legs`,
        // `walkback_legs`, and `jumping_legs` already rotate `_pelvis` by +32.76°.
        let waist_fire_target = if self.leg_state == LegAnimState::Running
            && (matches!(self.upper_state, UpperAnimState::Firing | UpperAnimState::Aiming) || input.crouching)
        {
            32.76
        } else {
            0.0
        };
        let waist_pitch_target = if input.aim_pitch_deg.is_finite() && input.aim_pitch_deg.abs() > 0.01 {
            input.aim_pitch_deg.clamp(-75.0, 75.0) * 0.75
        } else {
            0.0
        };
        let hip_yaw_target = if self.leg_state == LegAnimState::Running
            && input.on_ground
            && input.water_level < 3
            && horiz_speed > 10.0
        {
            let (_, hy) = bot_move_direction_and_hip_yaw(input.velocity, input.yaw_deg);
            hy
        } else {
            0.0
        };
        let slew = 1.0 - (-dt * 14.0).exp();
        self.smooth_waist_fire += (waist_fire_target - self.smooth_waist_fire) * slew;
        self.smooth_waist_pitch += (waist_pitch_target - self.smooth_waist_pitch) * slew;
        self.smooth_hip_yaw += (hip_yaw_target - self.smooth_hip_yaw) * slew;
    }

    pub(super) fn bone_rotations(&self, bone_names: &[Vec<u8>]) -> Vec<(usize, [f32; 3])> {
        let mut rotations = Vec::new();
        if (self.smooth_waist_fire.abs() > 0.05 || self.smooth_waist_pitch.abs() > 0.05)
            && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist"))
        {
            rotations.push((idx, [self.smooth_waist_fire, self.smooth_waist_pitch, 0.0]));
        }
        if self.smooth_waist_pitch.abs() > 0.05
            && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Neck"))
        {
            rotations.push((idx, [0.0, 0.0, self.smooth_waist_pitch]));
        }
        if self.smooth_hip_yaw.abs() > 0.05 {
            for hip_aliases in [
                [b"LeftHip".as_slice(), b"L_hip".as_slice()],
                [b"RightHip".as_slice(), b"R_hip".as_slice()],
            ] {
                if let Some(idx) = bone_names.iter().position(|n| {
                    hip_aliases.iter().any(|alias| n.eq_ignore_ascii_case(alias))
                }) {
                    rotations.push((idx, [0.0, self.smooth_hip_yaw, 0.0]));
                }
            }
        }
        rotations
    }

    pub(super) fn pose_slots(
        &self,
        actions: &[crate::renderer::formats::sma::Action],
    ) -> Option<(
        crate::renderer::formats::sma::PoseSlot,
        Option<(crate::renderer::formats::sma::PoseSlot, f32)>,
        Option<crate::renderer::formats::sma::PoseSlot>,
        Option<(crate::renderer::formats::sma::PoseSlot, f32)>,
    )> {
        let legs_cur = self.leg_clip.to_pose_slot(actions, 0)?;
        let legs_prev = self.leg_prev.and_then(|(clip, elapsed, dur)| {
            let t = (elapsed / dur.max(0.001)).clamp(0.0, 1.0);
            clip.to_pose_slot(actions, 0).map(|slot| (slot, t))
        });
        let upper_cur = self.upper_clip.to_pose_slot(actions, 1);
        let upper_prev = self.upper_prev.and_then(|(clip, elapsed, dur)| {
            let t = (elapsed / dur.max(0.001)).clamp(0.0, 1.0);
            clip.to_pose_slot(actions, 1).map(|slot| (slot, t))
        });
        Some((legs_cur, legs_prev, upper_cur, upper_prev))
    }
}

/// OG `ShineEng.dll` bone rotation overrides matching:
/// - `ClientSelectWeaponAnimationForMovement` (`0x100110f0`) / `UpdatePlayerUpperBodyWeaponAnim` (`0x101162b0`):
///   `Waist` `aAngles[0] = 32.76` ONLY during `running_legs` (`AF_TAG_RUNNING`) when firing/aiming/crouching.
/// - `ClientUpdateWaistAndTorsoAim` (`0x10010270`) / `UpdatePlayerTorsoAndWaistAim` (`0x101151f0`):
///   `Waist` `aAngles[1]` and `Neck` `aAngles[2]` pitch tracking (`* 0.75`).
/// - `ClientStartRunningWithPositiveHipOffset` (`0x100112b0`) / `Negative` (`0x100111f0`):
///   `LeftHip` / `RightHip` `aAngles[1] = ±30.0` when strafing.
#[cfg(test)]
pub(super) fn bot_bone_rotation_overrides(
    bone_names: &[Vec<u8>],
    params: &BotAnimParams,
) -> Vec<(usize, [f32; 3])> {
    let mut rotations = Vec::new();
    let speed = params.velocity[0].hypot(params.velocity[1]);
    let moving = speed > 5.0;
    let (octant, hip_yaw) = if moving {
        bot_move_direction_and_hip_yaw(params.velocity, params.yaw_deg)
    } else {
        (0, 0.0)
    };
    let is_running_legs = params.water_level < 3
        && (params.on_ground || params.velocity[2].abs() <= 20.0)
        && moving
        && octant != 4;
    let firing_or_aiming = params.fire_age.is_some() || params.aiming;
    let waist_pitch = if params.aim_pitch_deg.is_finite() && params.aim_pitch_deg.abs() > 0.01 {
        params.aim_pitch_deg * 0.75
    } else {
        0.0
    };
    let waist_fire = if is_running_legs && (firing_or_aiming || params.crouching) {
        32.76
    } else {
        0.0
    };
    if (waist_fire != 0.0 || waist_pitch != 0.0)
        && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist"))
    {
        rotations.push((idx, [waist_fire, waist_pitch, 0.0]));
    }
    if waist_pitch != 0.0
        && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Neck"))
    {
        rotations.push((idx, [0.0, 0.0, waist_pitch]));
    }
    if is_running_legs && params.on_ground && hip_yaw != 0.0 {
        for hip_aliases in [
            [b"LeftHip".as_slice(), b"L_hip".as_slice()],
            [b"RightHip".as_slice(), b"R_hip".as_slice()],
        ] {
            if let Some(idx) = bone_names.iter().position(|n| {
                hip_aliases.iter().any(|alias| n.eq_ignore_ascii_case(alias))
            }) {
                rotations.push((idx, [0.0, hip_yaw, 0.0]));
            }
        }
    }
    rotations
}

#[cfg(test)]
pub(super) fn bot_animation_slots_full(
    actions: &[crate::renderer::formats::sma::Action],
    params: &BotAnimParams,
) -> Option<Vec<crate::renderer::formats::sma::PoseSlot>> {
    use crate::renderer::formats::sma::PoseSlot;
    if !params.time_sec.is_finite() || params.velocity.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let speed = params.velocity[0].hypot(params.velocity[1]);
    let moving = speed > 5.0;
    let leg_name: &[u8] = if params.water_level >= 3 {
        b"swim_3_baked_45grade"
    } else if !params.on_ground && params.velocity[2].abs() > 20.0 {
        b"jumping_legs"
    } else if moving {
        let (octant, _) = bot_move_direction_and_hip_yaw(params.velocity, params.yaw_deg);
        if octant == 4 { b"walkback_legs" } else { b"running_legs" }
    } else {
        b"staying_legs"
    };
    let (base_index, base) = actions.iter().enumerate()
        .find(|(_, a)| a.name.eq_ignore_ascii_case(leg_name))
        .or_else(|| {
            let fb: &[u8] = if moving { b"running_legs" } else { b"staying_legs" };
            actions.iter().enumerate().find(|(_, a)| a.name.eq_ignore_ascii_case(fb))
        })?;
    let frame_time = base.frame_time.filter(|v| v.is_finite() && *v > 0.0)?;
    // OG `ShineEng.dll` slot frame-time multipliers:
    // - `running_legs` loop (`0x100105f0`): `* 0.75`
    // - `jumping_legs` main (`0x10010970`): `* 0.8`
    // - `staying_legs` loop (`0x10010540`): `* 2.0`
    let base_scale = match leg_name {
        b"running_legs" => 0.75,
        b"jumping_legs" => 0.8,
        b"staying_legs" => 2.0,
        _ => 1.0,
    };
    let last = base.tracks.iter().flat_map(|t| t.keys.iter()).map(|k| k.frame).max()?;
    let (frame, next_frame, fraction) = if last == 0 {
        (0u16, 0u16, 0.0f32)
    } else {
        let f = (f64::from(params.time_sec.max(0.0)) / (f64::from(frame_time) * base_scale))
            .rem_euclid(f64::from(last));
        let cur = f.floor() as u16;
        (cur, cur + 1, f.fract() as f32)
    };
    let mut slots = vec![PoseSlot {
        action_index: base_index, frame, next_frame, fraction,
        flags: 8, blend_mode: 0, first: 0, last: 0, mode6_progress: None,
    }];
    let firing = params.fire_age.is_some_and(|age| age.is_finite() && age >= 0.0);
    let switching = params.switch_remaining.is_finite() && params.switch_remaining > 0.0;
    let (switch_name, switch_end) = weapon_switch_anim_spec(params.active_weapon);
    let (fire_name, fire_end) = weapon_fire_anim_spec(params.active_weapon);
    let (run_name, run_end) = weapon_run_anim_spec(params.active_weapon);
    let stay_name = weapon_stay_anim_name(params.active_weapon);
    let (name, fallback, spec_last): (&[u8], &[u8], u16) = if switching {
        (switch_name, stay_name, switch_end)
    } else if firing || params.aiming {
        (fire_name, b"firing_pistol", fire_end)
    } else if leg_name == b"running_legs" {
        (run_name, b"running_pistol2", run_end)
    } else {
        (stay_name, b"staying_pistol", 5)
    };
    if let Some((action_index, action)) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(name))
        .or_else(|| actions.iter().enumerate().find(|(_, action)| action.name.eq_ignore_ascii_case(fallback)))
    {
        let max_key = action.tracks.iter().flat_map(|t| t.keys.iter()).map(|k| k.frame).max().unwrap_or(0);
        let last = spec_last.min(max_key).max(1);
        if let Some(ft) = action.frame_time.filter(|v| v.is_finite() && *v > 0.0) {
            let frame = if firing {
                (f64::from(params.fire_age.unwrap()) / (f64::from(ft) * 0.8))
                    .min(f64::from(last) - 0.000001)
            } else if switching {
                (f64::from((0.35 - params.switch_remaining).max(0.0)) / f64::from(ft))
                    .min(f64::from(last) - 0.000001)
            } else if params.aiming {
                0.0
            } else {
                let upper_scale = if leg_name == b"running_legs" { 0.75 } else { 1.0 };
                (f64::from(params.time_sec.max(0.0)) / (f64::from(ft) * upper_scale))
                    .rem_euclid(f64::from(last))
            };
            let current = frame.floor() as u16;
            slots.push(PoseSlot {
                action_index, frame: current, next_frame: (current + 1).min(max_key),
                fraction: frame.fract() as f32, flags: 8, blend_mode: 1,
                first: 0, last: i32::from(last), mode6_progress: None,
            });
        }
    }
    Some(slots)
}

#[cfg(test)]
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
    // Matches ShineEng.dll death descriptor tables at 0x10189798 / 0x1016d528 / 0x1016d600.
    const DEATH_ACTIONS: [(&[u8], u16); 6] = [
        (b"death_head_hit", 61),
        (b"death_abdomen_hit", 61),
        (b"back_death1", 41),
        (b"blow_jump_back", 41),
        (b"blow_jump_front2", 41),
        (b"twist_death4", 34),
    ];
    let (preferred, preferred_last) = DEATH_ACTIONS[variant % DEATH_ACTIONS.len()];
    let (action_index, action, last) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(preferred))
        .map(|(idx, action)| (idx, action, preferred_last))
        .or_else(|| {
            actions.iter().enumerate()
                .find(|(_, action)| action.name.eq_ignore_ascii_case(b"death_abdomen_hit"))
                .map(|(idx, action)| (idx, action, 61))
        })?;
    let frame_time = action.frame_time.filter(|v| v.is_finite() && *v > 0.0)?;
    let frame = (f64::from(age) / f64::from(frame_time)).min(f64::from(last));
    let current = frame.floor() as u16;
    Some(PoseSlot { action_index, frame: current, next_frame: (current + 1).min(last),
        fraction: frame.fract() as f32, flags: 8, blend_mode: 0,
        first: 0, last: i32::from(last), mode6_progress: None })
}

/// Per-bot item memory mirroring OG `ShineEng.dll` `C_ItemState`.
#[derive(Clone, Debug, Default)]
pub(super) struct BotItemState {
    /// `C_ItemState` float slot 3: simulation time when bot last visited/picked up the item.
    /// Zero-initialized at match start so `now - last_visited` starts at `now` and caps at `300.0s`.
    pub(super) last_visited: f32,
    /// `C_ItemState` byte slot `(4, 3)`: consecutive nav-stuck fail count (`-50.0` each).
    pub(super) fail_count: i8,
    /// `C_ItemState` ring buffer at `+0x70` (up to 8 failed/blocked positions).
    pub(super) bad_positions: Vec<[f32; 3]>,
    pub(super) bad_cursor: usize,
}

impl BotItemState {
    pub(super) fn record_bad_position(&mut self, pos: [f32; 3]) {
        if self.bad_positions.iter().any(|p| {
            let dx = p[0] - pos[0];
            let dy = p[1] - pos[1];
            let dz = p[2] - pos[2];
            dx.abs() <= 64.0 && dy.abs() <= 64.0 && dz.abs() <= 64.0 && dx * dx + dy * dy + dz * dz <= 4096.0
        }) {
            return;
        }
        if self.bad_positions.len() < 8 {
            self.bad_cursor = self.bad_positions.len();
            self.bad_positions.push(pos);
        } else {
            self.bad_cursor = (self.bad_cursor + 1) % 8;
            self.bad_positions[self.bad_cursor] = pos;
        }
    }

    pub(super) fn is_bad_position(&self, pos: [f32; 3]) -> bool {
        self.bad_positions.iter().any(|p| {
            let dx = p[0] - pos[0];
            let dy = p[1] - pos[1];
            let dz = p[2] - pos[2];
            dx * dx + dy * dy + dz * dz < 4096.0
        })
    }
}

pub(super) fn item_state_key(origin: [f32; 3]) -> [i32; 3] {
    [origin[0].round() as i32, origin[1].round() as i32, origin[2].round() as i32]
}

/// Per-enemy belief state mirroring OG `C_EnemyState` (`0x100a4ba0`/`0x100a50e0`/`0x100a5210`).
#[derive(Clone, Debug)]
pub(super) struct BotEnemyState {
    pub(super) last_seen_pos: [f32; 3],
    pub(super) last_visible_time: f32,
    pub(super) visible_now: bool,
    pub(super) estimated_hp: f32,
    pub(super) attacker_target: Option<Option<usize>>,
    pub(super) attacker_expire_time: f32,
}

impl Default for BotEnemyState {
    fn default() -> Self {
        Self {
            last_seen_pos: [0.0; 3],
            last_visible_time: -100.0,
            visible_now: false,
            estimated_hp: 100.0,
            attacker_target: None,
            attacker_expire_time: 0.0,
        }
    }
}

/// Extra per-bot AI runtime state added to mirror remaining OG `ShineEng.dll` callbacks
/// (`OriginControl`, `Landing`, `SlimPolish`, `Say`, `Combat`, `C_EnemyState`, `CTF`/`DOM`).
#[derive(Clone, Debug, Default)]
pub(super) struct BotAiRuntimeState {
    /// `AICallback_OriginControl_Think` (`0x100baa90`) 0.3s anti-stuck watchdog.
    pub(super) origin_ctrl_timer: f32,
    pub(super) origin_ctrl_last_pos: [i32; 3],
    pub(super) origin_ctrl_stationary_ticks: u32,
    pub(super) origin_ctrl_stuck_ticks: u32,
    /// `AICallback_S_Landing` (`0x100c5b50`) / `Landing_Check` (`0x100bafe0`).
    pub(super) landing_active: bool,
    pub(super) landing_target: Option<[f32; 3]>,
    pub(super) landing_timeout: f32,
    /// `AICallback_SlimPolish_Think` (`0x100c0a20`) 0.5s timer.
    pub(super) slim_polish_timer: f32,
    /// `AICallback_Say_Init` (`0x100c3e10`) / `Say_event_entry` (`0x100c42a0`).
    pub(super) say_bank: crate::engine::bot_logic::BotSayBank,
    pub(super) say_last_time: f32,
    pub(super) say_burst_count: u32,
    /// Spawn/reset timestamp for `enemy_unseen_time` in `R_*_BaseGetItem`.
    pub(super) spawn_time: f32,
    /// `AICallback_S_TakeItem` (`0x100c46a0:83`) / `TakeItem_Check` (`0x100b7520:115`) 30.0s deadline.
    pub(super) take_item_timeout: f32,
    /// `OB_Fighting` -> `{Duel, Pros, Evas}` sub-objective state (`0x100b8f20`..`0x100be8f0`).
    pub(super) combat_submode: Option<crate::engine::bot_logic::CombatSubMode>,
    pub(super) combat_start_dist: f32,
    pub(super) combat_submode_timer: f32,
    pub(super) combat_evas_active: bool,
    pub(super) combat_strafe_flip_timer: f32,
    pub(super) combat_pros_staleness: f32,
    /// `C_EnemyState` belief memory keyed by enemy ID (`None` = human player).
    pub(super) enemy_states: std::collections::HashMap<Option<usize>, BotEnemyState>,
    /// `CTF_Carrier_Check` (`0x10094650`) / `ASS_Carrier_Check` (`0x1009d3d0`) nav-stuck counter (`0..=20`).
    pub(super) carrier_stuck_count: i32,
    /// `C_EnemyState` timestamp for current pending `S_CheckAttack` turn target.
    pub(super) last_attacker_alert_pos: Option<[f32; 3]>,
    /// Per-bot cache mapping static point bit-keys (`[x,y,z].to_bits()`) to nearest refpoint index.
    pub(super) nearest_rp_cache: std::collections::HashMap<[u32; 3], usize>,
    pub(super) nearest_rp_cache_graph_len: usize,
    /// Independent `DOM_OB_FREE_WALKER_Think` (`0x100995b0`, 1.5s) /
    /// `DOM_OB_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`, 1.0s) cadence timer.
    /// Initialized to `0.05s` on spawn/respawn (`DOM_OB_Main_Think` schedules first think at `now + 0.05`).
    pub(super) dom_think_initialized: bool,
    pub(super) dom_think_timer: f32,
    /// Tracks whether `pCurrent_waypoint` has been initialized after spawn/respawn.
    /// Under `--legacy-og-bugs`, simulates OG `RespawnClientEntity` (`0x10117a80`) leaving
    /// `pCurrent_waypoint == NULL` on the first `OB_FindItem` think (`RefreshBotVisibleWaypoints`
    /// `0x100e2610` leaves `nVisible_waypoint_count == 0`).
    pub(super) spawn_waypoint_initialized: bool,
    /// Launch edge position from OG `FindBotJumpPathToTarget` (`0x100e0500`, `CHANGE_BY_POINT_AND_JUMP`).
    pub(super) nav_jump_point: Option<[f32; 3]>,
    /// Tracks whether `CTF_OB_BaseDefender` has already been entered for the current role assignment
    /// (matches OG `Create objective CTF_OB_BaseDefender (0)` setting `pMain_objective = BaseDefender`).
    pub(super) ctf_base_defender_active: bool,
    /// Per-bot `EE_*` (`0x1009fcf0..0x100a4760`) ambient / Easter Egg state machine.
    pub(super) ee: crate::engine::ee_logic::BotEeState,
    /// Temporary `CSVPIdealBotObject::nHullRadius` override set by `EE_*` callbacks.
    pub(super) ee_hull_radius_override: Option<f32>,
    /// Temporary `CSVPIdealBotObject::nHullMinZ` offset (`[-32, 32]`) set by `EE_*` callbacks.
    pub(super) ee_hull_min_z_offset: f32,
    /// Temporary `FL_NO_KNOCKBACK` flag set by `EE_*` play callbacks.
    pub(super) ee_no_knockback: bool,
}

/// Approximate native actor; the original instruction graph is not executed.
pub struct BotActor {
    pub roster: crate::engine::bot_logic::BotRosterEntry,
    pub logic: Vec<crate::engine::bot_logic::LogicEntity>,
    pub ideal_profile: crate::engine::bot_logic::BotIdealProfile,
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
    /// Cached `FL_PARTIALGROUND` (`0x400`) ledge-edge flag updated via `BotUpdatePartialGroundFlag` (`0x10067a80`).
    pub partial_ground: bool,
    pub knockback_time: f32,
    pub landing_time: f32,
    pub fire_cooldown: f32,
    pub(super) fire_burst_elapsed: f32,
    pub(super) fire_pause_remaining: f32,
    pub(super) fire_animation_remaining: f32,
    pub(super) aiming: bool,
    pub(super) aim_pitch: f32,
    pub(super) switch_animation_remaining: f32,
    pub(super) reload_sound_timer: Option<(usize, &'static str, f32)>,
    pub(super) hyperblaster_stop_timer: Option<f32>,
    pub active_weapon: usize,
    pub crouching: bool,
    pub(super) pain_animation_remaining: f32,
    pub(super) anim: PlayerAnimState,
    pub(super) death_variant: usize,
    pub(super) death_raw_health: i32,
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
    /// 3-slot ring buffer of recently visited Domination control point indices
    /// (`AICallback_DOM_ATTACK_ENEMY_POINTS_Think` `0x1009b150` slots 0..2, cursor slot 7).
    pub(super) dom_recent_points: [Option<usize>; 3],
    pub(super) dom_recent_cursor: usize,
    pub(super) dom_active_point: Option<usize>,
    /// Last DOM control point that failed with `NO_TRACE` (`DOM_OB_Main` slot 6) plus
    /// bot position at failure so disconnected islands do not retry at 30 Hz from the same spot.
    pub(super) dom_last_failed_point: Option<(usize, [f32; 3])>,
    /// Last-known visible enemy eye position and seconds elapsed since LOS was lost
    /// (`AICallback_RLAUNCHER_Fire_Check_1` `0x100b30a0`: 0.6s; `HYPERBLASTER` `0x100b0e60`: 0.3s).
    pub(super) last_enemy_pos: Option<[f32; 3]>,
    pub(super) last_enemy_lost_time: f32,
    /// OG `CTF_OB_BaseDefender` state (`0x10094ef0` / `0x10095130`): when `true`, the
    /// defender is returning to own flag stand; once inside 250u it releases to `OB_FindItem`
    /// and re-checks every 2.0s whether distance exceeds 450u.
    pub(super) ctf_defend_returning: bool,
    pub(super) ctf_defend_timer: f32,
    /// Cached refpoint origin for `CTF_OB_CarrierDefender` (`0x100954e0` / `0x10095670`),
    /// refreshed on a 1.0s cadence instead of chasing the carrier's live position every frame.
    pub(super) ctf_carrier_defend_target: Option<[f32; 3]>,
    /// Per-bot `C_ItemState` memory keyed by quantized item origin.
    pub(super) item_states: std::collections::HashMap<[i32; 3], BotItemState>,
    /// Per-bot `RefreshBotVisibleWaypoints` (`0x100e2610`) 256-node / 32-hop BFS cache.
    pub(super) visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache,
    /// Last pickup target currently being pursued (for `C_ItemState` stuck recording).
    pub(super) active_pickup_target: Option<[f32; 3]>,
    /// OG `AICallback_FindItem_Think` (`0x100b7c90`) think cooldown (`4.0s` between re-evals,
    /// `0.0s` immediately on pickup/nav-stuck per `AICallback_FindItem_event_entry` `0x100b86b0`).
    pub(super) find_item_think_timer: f32,
    /// Stored navigation waypoint path mirroring OG `ReconstructWaypointPathDescriptors`
    /// (`0x10108610`): `pPathResult+0x28` (up to 64 entries), cursor `+0x528`, target.
    pub(super) active_nav_path: Vec<[f32; 3]>,
    pub(super) nav_path_cursor: usize,
    pub(super) nav_path_target: Option<[f32; 3]>,
    /// OG `AICallback_Walk_GetTargetsFild` (`0x100bb610`) recent cluster history (max `min(n/3, 8)`).
    pub(super) walk_recent_clusters: Vec<usize>,
    /// OG `AICallback_S_Walk` (`0x100c5be0`) `15.0s` objective timeout.
    pub(super) walk_timeout: f32,
    /// OG `AICallback_R_Fighting` (`0x100c26d0`) committed enemy target and time since switch.
    pub(super) combat_target: Option<Option<usize>>,
    pub(super) combat_target_elapsed: f32,
    /// OG `AICallback_FightingPros_GetTargetsFild` (`0x100bd5e0`) cached tactical waypoint and
    /// remaining hold time so 30 Hz stepping does not oscillate across a Voronoi midpoint
    /// (`konst`) or a `24u` arrival ring (`leonova`). `Some((None, rem))` marks arrival while
    /// advancing toward the enemy for the remainder of the hold.
    pub(super) fighting_pros_target: Option<(Option<[f32; 3]>, f32)>,
    pub(super) ai: BotAiRuntimeState,
    pub(super) strafe_side: bool,
    pub(super) deviation: super::deviation::DeviationState,
    pub(super) teleport_cooldown: f32,
    pub(super) jumppad_cooldown: f32,
    pub(super) hurt_cooldown: f32,
    pub(super) respawn_button_state: u8,
    pub(super) hit_location_damage: [i16; 4],
    pub(super) hit_location_bleed: [i8; 4],
    pub(super) bleed_drop_timer: f32,
    pub(super) bleed_accum: f32,
    /// Per-alias-group accumulated damage (`CEntity + 0x208`, clamped to `[0.0, 100.0]`).
    pub(super) body_group_damage: [f32; 8],
    /// Per-alias-group blood/damage level (`CEntity + 0x334` `aMod_group_efs[8]`: `0`, `1`, or `2`).
    pub(super) body_group_levels: [u8; 8],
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
    pub player_damage_hits: Vec<[f32; 3]>,
    pub shots: Vec<([f32; 3], usize)>,
    pub shot_yaws: Vec<f32>,
    pub spawns: Vec<[f32; 3]>,
    pub projectiles: Vec<Projectile>,
    pub surface_sounds: Vec<(&'static str, [f32; 3])>,
    pub bot_kills: Vec<(usize, usize, usize)>,
    pub bot_env_deaths: Vec<usize>,
    pub bot_chat: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotVoice { Pain(i32), Death, Drown, Gurp }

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
            self.death_raw_health = raw_health;
            self.death_variant = (raw_health.unsigned_abs() as usize + self.deaths as usize) % 6;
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
        let take = (damage - absorbed).max(0);
        self.add_body_damage(take as f32, None);
        self.apply_raw_health_damage(take);
    }

    /// Mirrors `OGLSmdModel::AddAllSmdBoneGroupValues` (`0x2001c470`) and
    /// `OGLSmdModel::AddSmdBoneGroupValue` (`0x2001c3b0`):
    /// accumulates damage per alias group in `[0.0, 100.0]` and maps
    /// `< 30.0 -> 0`, `30.0..50.0 -> 1`, `>= 50.0 -> 2`.
    /// Passing `group = None` updates all alias groups (OG `hitgroup == -2`).
    pub(super) fn add_body_damage(&mut self, delta: f32, group: Option<usize>) {
        apply_body_group_damage(&mut self.body_group_damage, &mut self.body_group_levels, delta, group);
    }

    /// Mirrors `RespawnClientEntity` (`0x10117a80`) clearing `CEntity + 0x208..` and `aMod_group_efs`.
    pub(super) fn reset_body_damage(&mut self) {
        self.body_group_damage = [0.0; 8];
        self.body_group_levels = [0; 8];
    }
}

/// Mirrors `OGLSmdModel::AddAllSmdBoneGroupValues` (`0x2001c470`) and
/// `OGLSmdModel::AddSmdBoneGroupValue` (`0x2001c3b0`):
/// accumulates damage per alias group in `[0.0, 100.0]` and maps
/// `< 30.0 -> 0`, `30.0..50.0 -> 1`, `>= 50.0 -> 2`.
/// Passing `group = None` updates all alias groups (OG `hitgroup == -2`).
pub fn apply_body_group_damage(
    damage_accum: &mut [f32; 8],
    levels: &mut [u8; 8],
    delta: f32,
    group: Option<usize>,
) {
    if delta <= 0.0 || !delta.is_finite() {
        return;
    }
    let apply = |dmg: &mut f32, lvl: &mut u8| {
        *dmg = (*dmg + delta).clamp(0.0, 100.0);
        *lvl = if *dmg >= 50.0 {
            2
        } else if *dmg >= 30.0 {
            1
        } else {
            0
        };
    };
    match group {
        Some(i) if i < damage_accum.len() => apply(&mut damage_accum[i], &mut levels[i]),
        _ => {
            for i in 0..damage_accum.len() {
                apply(&mut damage_accum[i], &mut levels[i]);
            }
        }
    }
}

impl BotActor {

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
        self.select_combat_weapon_with_rules(distance, dz, 100)
    }

    /// 3-profile weapon scoring with configurable `w_sonic_shot_size`.
    pub fn select_combat_weapon_with_rules(
        &self,
        distance: f32,
        dz: f32,
        sonic_shot_size: i32,
    ) -> usize {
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
                base_close = ((hp - 50.0) * 10.0 + 70.0) as i32 as f32;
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
        let sonic_sz = sonic_shot_size.max(1) as f32;
        let sonic_cells = self.ammo[6] as f32;
        if self.owned_weapons[8] && sonic_cells > sonic_sz {
            let mut l = if sonic_cells > sonic_sz * 2.0 { 30.0 } else { 20.0 };
            if d < 512.0 { l -= 30.0; }
            if d > 512.0 { l += 30.0; }
            if d > 1024.0 { l += 30.0; }
            if d > 2048.0 { l += 30.0; }
            let mut lo = if sonic_cells > sonic_sz * 2.0 { 35.0 } else { 25.0 };
            if sonic_cells > sonic_sz * 3.0 { lo += 10.0; }
            if d < 256.0 { lo -= 20.0; }
            if d > 256.0 { lo += 30.0; }
            if d > 512.0 { lo += 30.0; }
            if d > 1024.0 { lo += 30.0; }
            consider(8, l, f32::NEG_INFINITY, lo);
        }
        // Rocket Launcher (5)
        if self.owned_weapons[5] && self.ammo[5] > 0 {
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

        let (mut best_w, mut win_s) = (wep2, base_close);
        if win_s < base_long { best_w = wep1; win_s = base_long; }
        if win_s < base_low { best_w = wep3; }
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
                let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                self.ammo[slot] = self.ammo[slot].saturating_add(ammo_amount).min(cap);
            }
            PickupKind::Ammo { weapon_idx, amount } if weapon_idx < 9 => {
                let slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                self.ammo[slot] = self.ammo[slot].saturating_add(amount).min(cap);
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceMaterialSounds {
    pub footsteps: [String; 2],
    pub jump: String,
}

impl From<SurfaceMaterial> for SurfaceMaterialSounds {
    fn from(mat: SurfaceMaterial) -> Self {
        let steps = mat.footstep_sounds();
        Self {
            footsteps: [steps[0].to_string(), steps[1].to_string()],
            jump: mat.jump_sound().to_string(),
        }
    }
}

/// Parse `DeclareMaterial '<Name>' ( FootSound = ... RFootSound = ... HitSound = ... )`
/// entries from `.Effector 'Materials'` (including custom-map overrides like `Snow`,
/// `Dirty`, or `Pol`).
pub(super) fn parse_declared_material_sounds(
    scripts: &EffectorScriptIndex,
) -> std::collections::HashMap<String, SurfaceMaterialSounds> {
    let mut out = std::collections::HashMap::new();
    let Some(tokens) = scripts.get("Materials") else {
        return out;
    };
    let mut i = 0usize;
    while i < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("declarematerial")
            && let Some(mat_name) = tokens.get(i + 1)
            && tokens.get(i + 2).map(String::as_str) == Some("(")
        {
            let body_start = i + 3;
            let mut depth = 1usize;
            let mut j = body_start;
            while j < tokens.len() && depth > 0 {
                match tokens[j].as_str() {
                    "(" => depth += 1,
                    ")" => depth -= 1,
                    _ => {}
                }
                j += 1;
            }
            if depth != 0 {
                break;
            }
            let body = &tokens[body_start..j - 1];
            let mut foot_l: Option<String> = None;
            let mut foot_r: Option<String> = None;
            let mut hit: Option<String> = None;
            for w in body.windows(3) {
                if w[1] != "=" {
                    continue;
                }
                let val = w[2].replace('\\', "/");
                if w[0].eq_ignore_ascii_case("footsound") {
                    foot_l = Some(val);
                } else if w[0].eq_ignore_ascii_case("rfootsound") {
                    foot_r = Some(val);
                } else if w[0].eq_ignore_ascii_case("hitsound") {
                    hit = Some(val);
                }
            }
            let default_sounds = SurfaceMaterialSounds::from(SurfaceMaterial::from_material_name(mat_name));
            let l = foot_l.unwrap_or_else(|| default_sounds.footsteps[0].clone());
            let r = foot_r.unwrap_or_else(|| l.clone());
            let jump = hit.unwrap_or(default_sounds.jump);
            out.insert(
                mat_name.to_ascii_lowercase(),
                SurfaceMaterialSounds {
                    footsteps: [l, r],
                    jump,
                },
            );
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

pub(super) fn effector_surface_material_name(name: &str, scripts: &EffectorScriptIndex) -> Option<String> {
    let tokens = scripts
        .get(name)
        .or_else(|| scripts.get(&format!("{name}_bump")))?;
    crate::renderer::formats::effector::parse_ui_effector_body(tokens)
        .ok()
        .and_then(|eff| eff.material)
}

pub(super) fn effector_surface_material(name: &str, scripts: &EffectorScriptIndex) -> SurfaceMaterial {
    effector_surface_material_name(name, scripts)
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
