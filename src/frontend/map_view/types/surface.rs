//! Surface blends, fog volumes, tesla overlays, wall animations, and eye-depth sorting.

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::{
    wall_sequence_frame, ShaderColorMode, ShaderWave, TexCoordMod, TexGenMode, VertDecay,
    WaveDeformSpec,
};
use crate::renderer::formats::slv::CollisionData;
use crate::renderer::formats::slv_geometry::Vertex;
use super::super::gl::*;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::map_view) enum SurfaceBlend {
    Opaque,
    Cutout,
    VertDecay(VertDecay),
    Alpha(f32),
    Additive,
    AdditiveAlpha,
    Sky,
    FogOnly,
}

pub(in crate::frontend::map_view) fn additive_blend_factors(blend: SurfaceBlend) -> Option<(u32, u32)> {
    match blend {
        SurfaceBlend::Additive => Some((GL_ONE, GL_ONE)),
        SurfaceBlend::AdditiveAlpha => Some((GL_SRC_ALPHA, GL_ONE)),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct WallExtraLayer {
    pub(in crate::frontend::map_view) after_lightmap: bool,
    pub(in crate::frontend::map_view) texture_id: u32,
    pub(in crate::frontend::map_view) animation: Option<(Vec<u32>, f32)>,
    pub(in crate::frontend::map_view) blend: crate::renderer::formats::resource::WallEffectBlend,
    pub(in crate::frontend::map_view) tint: [f32; 4],
    pub(in crate::frontend::map_view) tc_mods: Vec<TexCoordMod>,
    pub(in crate::frontend::map_view) tex_gen: TexGenMode,
    pub(in crate::frontend::map_view) rgb_mode: ShaderColorMode,
    pub(in crate::frontend::map_view) alpha_mode: ShaderColorMode,
}

pub(in crate::frontend::map_view) struct PatchSource {
    pub(in crate::frontend::map_view) width: usize,
    pub(in crate::frontend::map_view) height: usize,
    pub(in crate::frontend::map_view) control: Vec<Vertex>,
    pub(in crate::frontend::map_view) grid_width: usize,
    pub(in crate::frontend::map_view) grid_height: usize,
    pub(in crate::frontend::map_view) row_lod_errors: Vec<f32>,
    pub(in crate::frontend::map_view) col_lod_errors: Vec<f32>,
    pub(in crate::frontend::map_view) radius: f32,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct PortalCamera {
    pub(in crate::frontend::map_view) target_origin: [f32; 3],
    pub(in crate::frontend::map_view) target_angles: [f32; 3],
    pub(in crate::frontend::map_view) rotate_speed: f32,
}

pub(in crate::frontend::map_view) struct LoadedSurface {
    pub(in crate::frontend::map_view) effector_rank: u32,
    pub(in crate::frontend::map_view) texture_id: u32,
    pub(in crate::frontend::map_view) decal_texture_id: u32,
    pub(in crate::frontend::map_view) animation: Option<std::sync::Arc<WallAnimation>>,
    pub(in crate::frontend::map_view) lightmap_id: u32,
    pub(in crate::frontend::map_view) detail_texture_id: u32,
    pub(in crate::frontend::map_view) blend: SurfaceBlend,
    pub(in crate::frontend::map_view) depth_write: bool,
    pub(in crate::frontend::map_view) vertices: Vec<Vertex>,
    pub(in crate::frontend::map_view) indices: Vec<u32>,
    pub(in crate::frontend::map_view) mover: Option<usize>,
    pub(in crate::frontend::map_view) rotator: Option<usize>,
    pub(in crate::frontend::map_view) breakable: Option<usize>,
    pub(in crate::frontend::map_view) flare: Option<SurfaceFlare>,
    pub(in crate::frontend::map_view) decay_material: usize,
    pub(in crate::frontend::map_view) decay_max_z: f32,
    pub(in crate::frontend::map_view) center: [f32; 3],
    pub(in crate::frontend::map_view) bounds_min: [f32; 3],
    pub(in crate::frontend::map_view) bounds_max: [f32; 3],
    pub(in crate::frontend::map_view) overlay: Option<SurfaceOverlay>,
    pub(in crate::frontend::map_view) additive_env_layers: Vec<SurfaceOverlay>,
    pub(in crate::frontend::map_view) extra_wall_layers: Vec<WallExtraLayer>,
    pub(in crate::frontend::map_view) wave_deform: Option<WaveDeformSpec>,
    pub(in crate::frontend::map_view) base_tc_mod: Option<([f32; 2], f32)>,
    pub(in crate::frontend::map_view) tc_mods: Vec<TexCoordMod>,
    pub(in crate::frontend::map_view) tex_gen: TexGenMode,
    pub(in crate::frontend::map_view) rgb_wave: Option<ShaderWave>,
    pub(in crate::frontend::map_view) alpha_wave: Option<ShaderWave>,
    pub(in crate::frontend::map_view) rgb_mode: ShaderColorMode,
    pub(in crate::frontend::map_view) alpha_mode: ShaderColorMode,
    pub(in crate::frontend::map_view) tint: [f32; 4],
    pub(in crate::frontend::map_view) lava_animation: bool,
    pub(in crate::frontend::map_view) tesla_layers: Option<TeslaSurfaceLayers>,
    pub(in crate::frontend::map_view) fog: Option<BspFogVolume>,
    pub(in crate::frontend::map_view) patch_source: Option<PatchSource>,
    pub(in crate::frontend::map_view) cull_mode: u8,
    pub(in crate::frontend::map_view) texture_info: usize,
    pub(in crate::frontend::map_view) is_mirror: bool,
    pub(in crate::frontend::map_view) is_world_leaf_surface: bool,
    pub(in crate::frontend::map_view) shared_lava_source: bool,
    pub(in crate::frontend::map_view) portal_camera: Option<PortalCamera>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::map_view) enum FogWaveKind {
    Sin,
    Square,
    Triangle,
    SawTooth,
    InverseSawTooth,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::map_view) struct FogWave {
    pub(in crate::frontend::map_view) kind: FogWaveKind,
    pub(in crate::frontend::map_view) level: f32,
    pub(in crate::frontend::map_view) amp: f32,
    pub(in crate::frontend::map_view) phase: f32,
    pub(in crate::frontend::map_view) freq: f32,
}

impl FogWave {
    pub(in crate::frontend::map_view) fn eval(self, time_sec: f32) -> f32 {
        let t = (time_sec * self.freq + self.phase).rem_euclid(1.0);
        let s = match self.kind {
            FogWaveKind::Sin => {
                let cycles = f64::from(time_sec) * f64::from(self.freq) + f64::from(self.phase);
                let index = (cycles * 1024.0).round_ties_even() as i64 & 1023;
                super::super::WAVE_SINE[index as usize]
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
pub(in crate::frontend::map_view) struct BspFogVolume {
    pub(in crate::frontend::map_view) min: [f32; 3],
    pub(in crate::frontend::map_view) max: [f32; 3],
    pub(in crate::frontend::map_view) color: [f32; 3],
    pub(in crate::frontend::map_view) density: f32,
    pub(in crate::frontend::map_view) texture_depth_scale: f32,
    pub(in crate::frontend::map_view) axis: i32,
    pub(in crate::frontend::map_view) fog_gen: Option<FogWave>,
}

impl BspFogVolume {
    pub(in crate::frontend::map_view) fn plane(&self) -> ([f32; 3], f32) {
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
    pub(in crate::frontend::map_view) fn prepare(self, eye: [f32; 3], time_sec: f32) -> FogView {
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
    pub(in crate::frontend::map_view) fn alpha(self, eye: [f32; 3], point: [f32; 3], high_quality: bool, time_sec: f32) -> f32 {
        self.prepare(eye, time_sec).alpha(point, high_quality)
    }
}

pub(in crate::frontend::map_view) struct FogView {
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
    pub(in crate::frontend::map_view) fn uv(&self, forward: [f32; 3], p: [f32; 3]) -> [f32; 2] {
        let eye = self.eye;
        let depth = dot3(forward, [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]]);
        let e = self.eye_distance;
        let v = dot3(p, self.normal) - self.dist;
        let t = if e < 0.0 {
            if v < 1.0 { 0.03125 } else { 0.03125 + 0.96875 * v / (v - e) }
        } else if v >= 0.0 {
            0.96875
        } else { 0.03125 };
        [depth * self.texture_depth_scale / (16.0 * self.density) + 1.0 / 512.0, t]
    }

    // Matches RendOGL ComputeBatchVertexFogFactors (0x20044410, r_FogNoTess == 0)
    // when high_quality is true, and the fast sqrt/LookupFogFactor approximation
    // when high_quality is false.
    pub(in crate::frontend::map_view) fn alpha(&self, point: [f32; 3], high_quality: bool) -> f32 {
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

pub(in crate::frontend::map_view) fn parse_fog_effector_parms(tokens: &[String]) -> Option<([f32; 3], f32, i32, Option<FogWave>)> {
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

pub(in crate::frontend::map_view) fn parse_bsp_fog_volumes(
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
pub(in crate::frontend::map_view) struct TeslaSurfaceLayers {
    pub(in crate::frontend::map_view) base_opaque: Option<u32>,
    pub(in crate::frontend::map_view) use_lightmap_env: bool,
    pub(in crate::frontend::map_view) electric: [u32; 2],
    pub(in crate::frontend::map_view) grid: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::map_view) struct TeslaScriptSpec {
    pub(in crate::frontend::map_view) base_opaque: Option<&'static str>,
    pub(in crate::frontend::map_view) use_lightmap_env: bool,
    pub(in crate::frontend::map_view) electric: [&'static str; 2],
    pub(in crate::frontend::map_view) grid: Option<&'static str>,
}

// Exact shipped tesla0..tesla7 shapes; unknown modifiers must not enter this preview.
pub(in crate::frontend::map_view) fn tesla_script_spec(tokens: &[String]) -> Option<TeslaScriptSpec> {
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
pub(in crate::frontend::map_view) fn tesla_uv(uv: [f32; 2], position: [f32; 3], layer: usize, time: f32) -> [f32; 2] {
    // Scale precedes turbulence in both electric layers.
    let scaled = [if layer == 0 { uv[0] } else { uv[0] * 0.5 }, uv[1] * 0.5];
    let [u, v] = crate::renderer::formats::resource::turbulent_uv(scaled, position, 0.1, time);
    let scroll = if layer == 0 { time } else { -time };
    let offset = scroll - scroll.ceil();
    if layer == 0 { return [u + offset, v + offset]; }
    // RotateVertexTexcoords truncates -180 degrees/sec in 1024 slots per turn.
    let index = ((-f64::from(time) * 512.0) as i64 & 1023) as usize;
    let s = f64::from(super::super::WAVE_SINE[index]);
    let c = f64::from(super::super::WAVE_SINE[(index + 256) & 1023]);
    let du = (0.5 - c * 0.5 + s * 0.5) as f32;
    let dv = (0.5 - s * 0.5 - c * 0.5) as f32;
    let (u, v) = (f64::from(u), f64::from(v));
    [
        (u * c - v * s + f64::from(du)) as f32 + offset,
        (v * c + u * s + f64::from(dv)) as f32 + offset,
    ]
}

pub(in crate::frontend::map_view) fn tesla_brightness(layer: usize, time: f32) -> f32 {
    if !time.is_finite() { return 0.0; }
    let freq = if layer == 0 { 5.0 } else { 1.0 };
    let index = ((f64::from(time) * freq * 1024.0).round_ties_even() as i64 & 1023) as usize;
    let value = if layer == 0 { index as f32 / 1024.0 }
        else { (super::super::WAVE_SINE[index] * 0.5).max(0.0) };
    // ApplyRgbGenWaveformToBatchColors writes unsigned bytes.
    (value * 255.0).trunc() / 255.0
}

#[test]
fn tesla_material_phase_wraps_and_quantizes_color() {
    assert_eq!(tesla_brightness(0, 0.5), 127.0 / 255.0);
    assert_eq!(tesla_brightness(1, 0.75), 0.0);
    let sample = |t| tesla_uv([0.25, 0.75], [0.0, 256.0, 0.0], 0, t);
    assert_eq!(sample(0.0), [0.25, super::super::WAVE_SINE[256].mul_add(0.1, 0.375)]);
    assert_eq!(sample(0.0), sample(2048.0));
}

#[derive(Clone, Copy)]
pub(in crate::frontend::map_view) struct SurfaceOverlay {
    pub(in crate::frontend::map_view) texture_id: u32,
    pub(in crate::frontend::map_view) alpha: f32,
    pub(in crate::frontend::map_view) scale: [f32; 2],
    pub(in crate::frontend::map_view) additive: bool,
    pub(in crate::frontend::map_view) turbulence: bool,
    pub(in crate::frontend::map_view) rotate_deg_per_sec: f32,
    pub(in crate::frontend::map_view) scroll: [f32; 2],
}

pub(in crate::frontend::map_view) struct WallAnimation {
    pub(in crate::frontend::map_view) frames: Vec<u32>,
    pub(in crate::frontend::map_view) frame_seconds: f32,
}

impl WallExtraLayer {
    pub(in crate::frontend::map_view) fn texture_at(&self, time: f32) -> u32 {
        let Some((frames, seconds)) = &self.animation else { return self.texture_id };
        wall_sequence_frame(time, *seconds, frames.len())
            .map_or(self.texture_id, |i| frames[i])
    }
}

impl LoadedSurface {
    pub(in crate::frontend::map_view) fn texture_at(&self, time: f32) -> u32 {
        animated_wall_texture(self.texture_id, self.animation.as_deref(), time)
    }

    pub(in crate::frontend::map_view) fn is_portal_surface(&self) -> bool {
        self.is_mirror || self.portal_camera.is_some()
    }
}

pub(in crate::frontend::map_view) fn animated_wall_texture(base: u32, animation: Option<&WallAnimation>, time: f32) -> u32 {
    let Some(animation) = animation else { return base };
    let frame = wall_sequence_frame(time, animation.frame_seconds, animation.frames.len())
        .and_then(|i| animation.frames.get(i)).copied().unwrap_or(0);
    if frame != 0 { return frame; }
    if base != 0 { return base; }
    animation.frames.iter().copied().find(|&id| id != 0).unwrap_or(0)
}

// Eye-space Z becomes more negative with distance. This is only a
// surface-level approximation: intersecting polygons cannot be ordered here.
pub(in crate::frontend::map_view) fn sort_back_to_front<T>(items: &mut [(f32, T)]) {
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
}

pub(in crate::frontend::map_view) fn surface_eye_depth(center: [f32; 3], rotator: Option<&RotatingBrush>,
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

