//! Texcoord modifiers, shader wave evaluation, and multi-layer wall effect specs.

use super::{DeformKind, VertDecay, WaveDeformSpec, expand_sequence_pattern, normalize_archive_texture_name};


/// Texture-coordinate modifier matching `RendOGL.dll` `ParseEffectorTextureCoordinateModifiers` (`0x2003c4b0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TexCoordMod {
    Scale([f32; 2]),
    Scroll([f32; 2]),
    ConstScroll([f32; 2]),
    Rotate(f32),
    Turbulence { amp: f32, phase: f32, freq: f32 },
    Stretch { form: u8, base: f32, amp: f32, phase: f32, freq: f32 },
    Transform { row0: [f32; 3], row1: [f32; 3] },
}

// RendOGL shares this endpoint-inclusive table between waves and grid lighting.
pub(crate) static WAVE_SINE: std::sync::LazyLock<[f32; 1024]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| (i as f64 * (std::f64::consts::TAU / 1023.0)).sin() as f32)
});

// RotateVertexTexcoords (200440f0) truncates the signed phase before
// masking it. Cosine is a quarter turn along the same inclusive table.
pub(crate) fn rotation_components(rate: f32, time: f32) -> (f32, f32) {
    let phase = -f64::from(rate) * f64::from(time) * (1024. / 360.);
    let index = (phase as i64 & 1023) as usize;
    (WAVE_SINE[index], WAVE_SINE[(index + 256) & 1023])
}

// The two translations are stored as floats before the vertex loop.
pub(crate) fn rotate_layer_uv([u, v]: [f32; 2], sin: f32, cos: f32) -> [f32; 2] {
    let (u, v, s, c) = (f64::from(u), f64::from(v), f64::from(sin), f64::from(cos));
    let tx = ((1. - c + s) * 0.5) as f32;
    let ty = ((1. - s - c) * 0.5) as f32;
    [(u * c - v * s + f64::from(tx)) as f32, (u * s + v * c + f64::from(ty)) as f32]
}

#[test]
fn rotation_wraps_truncated_negative_phase() {
    assert_eq!(rotation_components(10., 1.), (WAVE_SINE[996], WAVE_SINE[228]));
    assert_eq!(rotation_components(360., 1.), (WAVE_SINE[0], WAVE_SINE[256]));
}

// ApplyPositionWaveToTexcoords (20043ec0) stores phase as float before
// adding the spatial offset and rounding to the nearest table slot.
pub(crate) fn turbulent_uv(uv: [f32; 2], pos: [f32; 3], amp: f32, phase: f32) -> [f32; 2] {
    let phase = f64::from(phase) * 1024.0;
    let wave = |p: f64| WAVE_SINE[((phase + p).round_ties_even() as i64 & 1023) as usize];
    let [x, y, z] = pos.map(f64::from);
    [wave(x + z).mul_add(amp, uv[0]), wave(y).mul_add(amp, uv[1])]
}

// ScrollVertexTexcoords (20043fe0) stores V as a float, but keeps U
// in double precision until after subtracting the whole turns.
pub(crate) fn scroll_offset([su, sv]: [f32; 2], time: f32) -> [f32; 2] {
    let u = f64::from(su) * f64::from(time);
    let v = sv * time;
    [(u - u.ceil()) as f32, v - v.ceil()]
}

// 20041e30 indexes the endpoint-inclusive tables from 2006f5f0.
// 200441da takes the reciprocal before storing the stretch as a float.
pub(crate) fn stretch_factor(form: u8, base: f32, amp: f32, phase: f32, freq: f32, time: f32) -> Option<f32> {
    let turns = f64::from(time) * f64::from(freq) + f64::from(phase);
    let index = ((turns * 1024.0).round_ties_even() as i64 & 1023) as usize;
    let sample = match form {
        1 => f64::from(WAVE_SINE[index]),
        6 | 7 => {
            let hill = f64::from((index as f64 * (std::f64::consts::PI / 1023.0)).sin() as f32);
            if form == 7 { 1.0 - hill } else { hill }
        }
        _ => {
            let v = eval_effector_wave(form, base, amp, phase, freq, time);
            return (v.abs() > 1e-6).then(|| v.recip());
        }
    };
    let v = f64::from(base) + f64::from(amp) * sample;
    (v.abs() > 1e-6).then(|| v.recip() as f32)
}

pub(crate) fn eval_effector_wave(form: u8, base: f32, amp: f32, phase: f32, freq: f32, time: f32) -> f32 {
    let t = (time * freq + phase).rem_euclid(1.0);
    let sample = match form {
        1 => (t * std::f32::consts::TAU).sin(),
        2 => if t < 0.5 { 1.0 } else { -1.0 },
        3 => {
            if t < 0.25 { t * 4.0 }
            else if t < 0.75 { 2.0 - t * 4.0 }
            else { t * 4.0 - 4.0 }
        }
        4 => t,
        5 => 1.0 - t,
        6 => (t * std::f32::consts::PI).sin(),
        7 => 1.0 - (t * std::f32::consts::PI).sin(),
        _ => 1.0,
    };
    base + amp * sample
}

/// Evaluate a slice of `TexCoordMod` entries in order, matching `GenerateAndModifyLayerTexcoords` (`0x2004a040`).
pub fn apply_texcoord_mods(
    mut uv: [f32; 2],
    pos: [f32; 3],
    time: f32,
    mods: &[TexCoordMod],
) -> [f32; 2] {
    if !time.is_finite() || !uv[0].is_finite() || !uv[1].is_finite() {
        return uv;
    }
    for m in mods {
        match *m {
            TexCoordMod::Scale([su, sv]) => {
                uv[0] *= su;
                uv[1] *= sv;
            }
            TexCoordMod::Scroll(speed) => {
                let [du, dv] = scroll_offset(speed, time);
                uv[0] += du;
                uv[1] += dv;
            }
            TexCoordMod::ConstScroll([du, dv]) => {
                uv[0] += du;
                uv[1] += dv;
            }
            TexCoordMod::Rotate(deg_per_sec) => {
                let (s, c) = rotation_components(deg_per_sec, time);
                uv = rotate_layer_uv(uv, s, c);
            }
            TexCoordMod::Turbulence { amp, phase, freq } => {
                uv = turbulent_uv(uv, pos, amp, time.mul_add(freq, phase));
            }
            TexCoordMod::Stretch { form, base, amp, phase, freq } => {
                if let Some(inv) = stretch_factor(form, base, amp, phase, freq, time) {
                    uv = uv.map(|v| ((f64::from(v) - 0.5) * f64::from(inv) + 0.5) as f32);
                }
            }
            TexCoordMod::Transform { row0, row1 } => {
                let u = uv[0];
                let v = uv[1];
                uv[0] = u * row0[0] + v * row0[1] + row0[2];
                uv[1] = u * row1[0] + v * row1[1] + row1[2];
            }
        }
    }
    uv
}

pub(super) fn find_matching_paren(tokens: &[String], open_idx: usize) -> Option<usize> {
    if tokens.get(open_idx)?.as_str() != "(" {
        return None;
    }
    let mut depth = 1usize;
    let mut i = open_idx + 1;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Parse a `TexCoordMod ( ... )` / `TcMod ( ... )` body into a list of `TexCoordMod`.
pub fn parse_texcoord_mods(body: &[String]) -> Option<Vec<TexCoordMod>> {
    let mut mods = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let kind = body[i].as_str();
        let end = find_matching_paren(body, i + 1)?;
        let inner = &body[i + 2..end];
        match kind {
            "scale" => {
                let mut u = 1.0f32;
                let mut v = 1.0f32;
                let mut j = 0;
                while j < inner.len() {
                    if inner[j] == "uscale" && inner.get(j + 1).map(String::as_str) == Some("=") {
                        u = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if inner[j] == "vscale" && inner.get(j + 1).map(String::as_str) == Some("=") {
                        v = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else {
                        return None;
                    }
                }
                mods.push(TexCoordMod::Scale([u, v]));
            }
            "scroll" | "constscroll" => {
                let mut u = 0.0f32;
                let mut v = 0.0f32;
                let mut j = 0;
                while j < inner.len() {
                    if inner[j] == "uscroll" && inner.get(j + 1).map(String::as_str) == Some("=") {
                        u = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if inner[j] == "vscroll" && inner.get(j + 1).map(String::as_str) == Some("=") {
                        v = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else {
                        return None;
                    }
                }
                if kind == "scroll" {
                    mods.push(TexCoordMod::Scroll([u, v]));
                } else {
                    mods.push(TexCoordMod::ConstScroll([u, v]));
                }
            }
            "rotate" => {
                let mut deg = 0.0f32;
                let mut j = 0;
                while j < inner.len() {
                    if (inner[j] == "angle" || inner[j] == "speed" || inner[j] == "rot")
                        && inner.get(j + 1).map(String::as_str) == Some("=")
                    {
                        deg = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else {
                        return None;
                    }
                }
                mods.push(TexCoordMod::Rotate(deg));
            }
            "turbulence" => {
                let mut amp = 0.0f32;
                let mut phase = 0.0f32;
                let mut freq = 0.0f32;
                let mut j = 0;
                while j < inner.len() {
                    if matches!(inner[j].as_str(), "const" | "level")
                        && inner.get(j + 1).map(String::as_str) == Some("=")
                    {
                        let _: f32 = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if matches!(inner[j].as_str(), "scale" | "amp")
                        && inner.get(j + 1).map(String::as_str) == Some("=")
                    {
                        amp = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if matches!(inner[j].as_str(), "start" | "phase")
                        && inner.get(j + 1).map(String::as_str) == Some("=")
                    {
                        phase = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if inner[j] == "freq" && inner.get(j + 1).map(String::as_str) == Some("=") {
                        freq = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else {
                        return None;
                    }
                }
                mods.push(TexCoordMod::Turbulence { amp, phase, freq });
            }
            "stretch" => {
                let mut form = 1u8;
                let mut base = 1.0f32;
                let mut amp = 0.0f32;
                let mut phase = 0.0f32;
                let mut freq = 0.0f32;
                let mut j = 0;
                while j < inner.len() {
                    if inner[j] == "form" && inner.get(j + 1).map(String::as_str) == Some("=") {
                        form = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if matches!(inner[j].as_str(), "const" | "level")
                        && inner.get(j + 1).map(String::as_str) == Some("=")
                    {
                        base = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if matches!(inner[j].as_str(), "scale" | "amp")
                        && inner.get(j + 1).map(String::as_str) == Some("=")
                    {
                        amp = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if matches!(inner[j].as_str(), "start" | "phase")
                        && inner.get(j + 1).map(String::as_str) == Some("=")
                    {
                        phase = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else if inner[j] == "freq" && inner.get(j + 1).map(String::as_str) == Some("=") {
                        freq = inner.get(j + 2)?.parse().ok()?;
                        j += 3;
                    } else {
                        return None;
                    }
                }
                mods.push(TexCoordMod::Stretch { form, base, amp, phase, freq });
            }
            "transform" => {
                let mut row0 = [1.0f32, 0.0, 0.0];
                let mut row1 = [0.0f32, 1.0, 0.0];
                let mut j = 0;
                while j < inner.len() {
                    if inner.get(j + 1).map(String::as_str) == Some("(") {
                        let sub_end = find_matching_paren(inner, j + 1)?;
                        let vals: Vec<f32> = inner[j + 2..sub_end]
                            .iter()
                            .filter_map(|s| s.parse().ok())
                            .collect();
                        if vals.len() >= 3 {
                            if j == 0 {
                                row0 = [vals[0], vals[1], vals[2]];
                            } else {
                                row1 = [vals[0], vals[1], vals[2]];
                            }
                        }
                        j = sub_end + 1;
                    } else {
                        j += 1;
                    }
                }
                mods.push(TexCoordMod::Transform { row0, row1 });
            }
            _ => return None,
        }
        i = end + 1;
    }
    Some(mods)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallEffectBlend {
    Opaque,
    /// Acid1 reflection: source * destination + destination * source alpha.
    DstColorSrcAlpha,
    Alpha(f32),
    Additive,
    AdditiveAlpha,
    VertDecay(VertDecay),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TexGenMode {
    #[default]
    Base,
    Environment,
    SphereMap,
    SphereMapEnvironment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderWaveKind {
    Sin,
    Square,
    Triangle,
    SawTooth,
    InverseSawTooth,
    Hill,
    InverseHill,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaderWave {
    pub kind: ShaderWaveKind,
    pub base: f32,
    pub amp: f32,
    pub phase: f32,
    pub freq: f32,
}

impl ShaderWave {
    /// Evaluate waveform at `time_sec`, matching `RendOGL.dll` `EvaluateEffectorWaveformAtGlobalTime` (`0x20041e30`).
    pub fn eval(self, time_sec: f32) -> f32 {
        let t = (time_sec * self.freq + self.phase).rem_euclid(1.0);
        let w = match self.kind {
            ShaderWaveKind::Sin => (t * std::f32::consts::TAU).sin(),
            ShaderWaveKind::Square => if t < 0.5 { 1.0 } else { -1.0 },
            ShaderWaveKind::Triangle => {
                if t < 0.25 {
                    t * 4.0
                } else if t < 0.75 {
                    2.0 - t * 4.0
                } else {
                    t * 4.0 - 4.0
                }
            }
            ShaderWaveKind::SawTooth => t,
            ShaderWaveKind::InverseSawTooth => 1.0 - t,
            ShaderWaveKind::Hill => (t * std::f32::consts::PI).sin(),
            ShaderWaveKind::InverseHill => 1.0 - (t * std::f32::consts::PI).sin(),
        };
        w * self.amp + self.base
    }
}

pub fn parse_shader_wave(tokens: &[String]) -> Option<ShaderWave> {
    let mut kind = ShaderWaveKind::Sin;
    let mut base = 0.0f32;
    let mut amp = 1.0f32;
    let mut phase = 0.0f32;
    let mut freq = 1.0f32;
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "type" if tokens.get(i + 1).map(String::as_str) == Some("=") => {
                if let Some(t) = tokens.get(i + 2) {
                    kind = match t.as_str() {
                        "sin" => ShaderWaveKind::Sin,
                        "square" => ShaderWaveKind::Square,
                        "triangle" => ShaderWaveKind::Triangle,
                        "sawtooth" => ShaderWaveKind::SawTooth,
                        "inversesawtooth" => ShaderWaveKind::InverseSawTooth,
                        "hill" => ShaderWaveKind::Hill,
                        "inversehill" => ShaderWaveKind::InverseHill,
                        _ => ShaderWaveKind::Sin,
                    };
                }
                i += 3;
            }
            "level" | "base" if tokens.get(i + 1).map(String::as_str) == Some("=") => {
                if let Some(v) = tokens.get(i + 2).and_then(|s| s.parse().ok()) { base = v; }
                i += 3;
            }
            "amp" if tokens.get(i + 1).map(String::as_str) == Some("=") => {
                if let Some(v) = tokens.get(i + 2).and_then(|s| s.parse().ok()) { amp = v; }
                i += 3;
            }
            "phase" if tokens.get(i + 1).map(String::as_str) == Some("=") => {
                if let Some(v) = tokens.get(i + 2).and_then(|s| s.parse().ok()) { phase = v; }
                i += 3;
            }
            "freq" if tokens.get(i + 1).map(String::as_str) == Some("=") => {
                if let Some(v) = tokens.get(i + 2).and_then(|s| s.parse().ok()) { freq = v; }
                i += 3;
            }
            other => {
                if let Ok(v) = other.parse::<f32>() {
                    match pos {
                        0 => base = v,
                        1 => amp = v,
                        2 => phase = v,
                        3 => freq = v,
                        _ => {}
                    }
                    pos += 1;
                } else {
                    match other {
                        "sin" => kind = ShaderWaveKind::Sin,
                        "square" => kind = ShaderWaveKind::Square,
                        "triangle" => kind = ShaderWaveKind::Triangle,
                        "sawtooth" => kind = ShaderWaveKind::SawTooth,
                        "inversesawtooth" => kind = ShaderWaveKind::InverseSawTooth,
                        "hill" => kind = ShaderWaveKind::Hill,
                        "inversehill" => kind = ShaderWaveKind::InverseHill,
                        _ => {}
                    }
                }
                i += 1;
            }
        }
    }
    Some(ShaderWave { kind, base, amp, phase, freq })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShaderColorMode {
    Identity,
    Fixed,
    Vertex,
    OneMinusVertex,
    Entity,
    OneMinusEntity,
    LightingDiffuse,
    Wave(ShaderWave),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallAlphaFunc {
    Gt0,
    Lt128,
    Ge128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WallDepthFunc {
    #[default]
    Lequal,
    Equal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WallEffectLayer {
    pub base_name: Vec<u8>,
    pub sequence: Option<(Vec<Vec<u8>>, f32)>,
    pub blend: WallEffectBlend,
    pub tint: [f32; 4],
    pub tc_mods: Vec<TexCoordMod>,
    pub tex_gen: TexGenMode,
    pub rgb_wave: Option<ShaderWave>,
    pub alpha_wave: Option<ShaderWave>,
    pub rgb_mode: ShaderColorMode,
    pub alpha_mode: ShaderColorMode,
    pub alpha_func: Option<WallAlphaFunc>,
    pub depth_mask: Option<bool>,
    pub depth_func: WallDepthFunc,
    pub clamp_tex_coords: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WallEffectSpec {
    pub base_name: Vec<u8>,
    pub sequence: Option<(Vec<Vec<u8>>, f32)>,
    pub use_lightmap: bool,
    pub lightmap_first: bool,
    pub blend: WallEffectBlend,
    pub tint: [f32; 4],
    pub tc_mods: Vec<TexCoordMod>,
    pub tex_gen: TexGenMode,
    pub rgb_wave: Option<ShaderWave>,
    pub alpha_wave: Option<ShaderWave>,
    pub rgb_mode: ShaderColorMode,
    pub alpha_mode: ShaderColorMode,
    pub alpha_func: Option<WallAlphaFunc>,
    pub depth_mask: Option<bool>,
    pub depth_func: WallDepthFunc,
    pub clamp_tex_coords: bool,
    pub extra_layers: Vec<WallEffectLayer>,
    pub wave_deform: Option<WaveDeformSpec>,
}

pub(super) fn parse_deform_vertexes(tokens: &[String], start: usize) -> Option<(WaveDeformSpec, usize)> {
    let kind = match tokens.get(start + 1).map(String::as_str) {
        Some("bulge") => DeformKind::Bulge,
        Some("squeeze") => DeformKind::Squeeze,
        Some("fromcenter") => DeformKind::FromCenter,
        _ => DeformKind::Wave,
    };
    let open = if tokens.get(start + 1).map(String::as_str) == Some("(") {
        start + 1
    } else {
        start + 2
    };
    let end = find_matching_paren(tokens, open)?;
    let body = &tokens[open + 1..end];
    let mut div = 150.0f32;
    let mut wave = ShaderWave { kind: ShaderWaveKind::Sin, base: 0.0, amp: 0.0, phase: 0.0, freq: 0.5 };
    let mut j = 0usize;
    while j < body.len() {
        if body[j] == "div" && body.get(j + 1).map(String::as_str) == Some("=") {
            if let Some(v) = body.get(j + 2).and_then(|s| s.parse::<f32>().ok()) {
                // OG ParseEffectorVertexDeform (0x20039bf0): illegal div=0 falls back to spatial_scale=100.0 (1/0.01).
                div = if v == 0.0 { 0.01 } else { v };
            }
            j += 3;
        } else if (body[j] == "deformgen" || body[j] == "wave")
            && body.get(j + 1).map(String::as_str) == Some("(")
        {
            let w_end = find_matching_paren(body, j + 1)?;
            if let Some(w) = parse_shader_wave(&body[j + 2..w_end]) {
                wave = w;
            }
            j = w_end + 1;
        } else {
            j += 1;
        }
    }
    Some((
        WaveDeformSpec {
            kind,
            div,
            level: wave.base,
            amp: wave.amp,
            phase: wave.phase,
            freq: wave.freq,
        },
        end + 1,
    ))
}

/// General wall effector parser (with optional `$lightmap` pass, multi-layer
/// `Layer` blocks, and `DeformVertexes`). Handles `Vicont/Fire.ses`
/// (`FireN01..N09`, `FireBlue`, `HotMetalN01`), `Vicont/Morphanim.ses`
/// (`MorphN01..N10`), and multi-layer wall shaders.
pub fn wall_effect_spec(tokens: &[String]) -> Option<WallEffectSpec> {
    let mut i = 0;
    let mut no_lightmap = false;
    let mut has_lightmap_layer = false;
    let mut lightmap_first = false;
    let mut layers: Vec<WallEffectLayer> = Vec::new();
    let mut wave_deform: Option<WaveDeformSpec> = None;

    while i < tokens.len() {
        let kw = tokens[i].as_str();
        match kw {
            "shinemap" => {
                let end = find_matching_paren(tokens, i + 1)?;
                if tokens[i + 2..end].iter().any(|t| t == "nolightmap") {
                    no_lightmap = true;
                }
                i = end + 1;
            }
            "params" => {
                let end = find_matching_paren(tokens, i + 1)?;
                let mut p = i + 2;
                while p < end {
                    if tokens[p] == "deformvertexes" {
                        let (spec, next_p) = parse_deform_vertexes(&tokens[..end], p)?;
                        wave_deform = Some(spec);
                        p = next_p;
                    } else {
                        p += 1;
                    }
                }
                i = end + 1;
            }
            "deformvertexes" => {
                let (spec, next_i) = parse_deform_vertexes(tokens, i)?;
                wave_deform = Some(spec);
                i = next_i;
            }
            "clienteffect" => return None,
            "layer" => {
                let open = if tokens.get(i + 1).map(String::as_str) == Some("(") { i + 1 } else { i + 2 };
                let end = find_matching_paren(tokens, open)?;
                let body = &tokens[open + 1..end];
                if body
                    .windows(3)
                    .any(|w| w[0] == "map" && w[1] == "=" && w[2] == "$lightmap")
                {
                    has_lightmap_layer = true;
                    lightmap_first = layers.is_empty();
                    i = end + 1;
                    continue;
                }
                // RendOGL.dll EffectorCompileLayer (0x2003ced0.c:834-846) rejects both
                // TexType=Bump (arg4==1) and TexType=Environment (arg4==2) without
                // NV_register_combiners bump support; all shipped TexType=Environment
                // layers belong to these bump-environment pairs.
                if body
                    .windows(3)
                    .any(|w| w[0] == "textype" && w[1] == "=" && (w[2] == "bump" || w[2] == "environment"))
                {
                    i = end + 1;
                    continue;
                }
                let mut base_name: Option<Vec<u8>> = None;
                let mut sequence: Option<(Vec<Vec<u8>>, f32)> = None;
                let mut blend = WallEffectBlend::Opaque;
                let mut tint = [1.0f32; 4];
                let mut tc_mods = Vec::new();
                let mut tex_gen = TexGenMode::Base;
                let mut rgb_wave = None;
                let mut alpha_wave = None;
                let mut rgb_mode = ShaderColorMode::Identity;
                let mut alpha_mode = ShaderColorMode::Identity;
                let mut alpha_func = None;
                let mut depth_mask = None;
                let mut depth_func = WallDepthFunc::Lequal;
                let mut clamp_tex_coords = false;
                let mut j = 0;
                while j < body.len() {
                    match body[j].as_str() {
                        "map" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            let name = normalize_archive_texture_name(body.get(j + 2)?.as_bytes())?;
                            base_name = Some(name);
                            j += 3;
                        }
                        "procedure" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            let _ = body.get(j + 2)?;
                            j += 3;
                        }
                        "sequence" => {
                            let seq_end = find_matching_paren(body, j + 1)?;
                            let seq_body = &body[j + 2..seq_end];
                            let mut maps = None;
                            let mut frame_sec = None;
                            let mut k = 0;
                            while k < seq_body.len() {
                                if seq_body[k] == "maps" && seq_body.get(k + 1).map(String::as_str) == Some("=") {
                                    maps = expand_sequence_pattern(seq_body.get(k + 2)?);
                                    k += 3;
                                } else if seq_body[k] == "time" && seq_body.get(k + 1).map(String::as_str) == Some("=") {
                                    frame_sec = seq_body.get(k + 2)?.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0);
                                    k += 3;
                                } else if seq_body[k] == "loop" {
                                    k += 1;
                                } else if seq_body[k] == "random" {
                                    k += if seq_body.get(k + 1).map(String::as_str) == Some("=") {
                                        3
                                    } else {
                                        1
                                    };
                                } else {
                                    return None;
                                }
                            }
                            let frames = maps?;
                            let secs = frame_sec?;
                            base_name = Some(frames.first()?.clone());
                            sequence = Some((frames, secs));
                            j = seq_end + 1;
                        }
                        "blend" => {
                            let b = body.get(j + 1)?;
                            let parts: Vec<&str> = b.split_whitespace().collect();
                            match parts.as_slice() {
                                ["one", "one"] => blend = WallEffectBlend::Additive,
                                ["src_alpha", "one"] => blend = WallEffectBlend::AdditiveAlpha,
                                ["dst_color", "src_alpha"] if !layers.is_empty() => {
                                    blend = WallEffectBlend::DstColorSrcAlpha;
                                }
                                ["src_alpha", "one_minus_src_alpha"] => {
                                    if !matches!(blend, WallEffectBlend::VertDecay(_)) {
                                        blend = WallEffectBlend::Alpha(tint[3]);
                                    }
                                }
                                ["dst_color", "zero"] | ["one", "zero"] => {}
                                _ => return None,
                            }
                            j += 2;
                        }
                        "noportalblend" => {
                            let b = body.get(j + 1)?;
                            let parts: Vec<&str> = b.split_whitespace().collect();
                            if !matches!(parts.as_slice(), ["dst_color", "zero"] | ["one", "zero"]) {
                                return None;
                            }
                            j += 2;
                        }
                        "rgbgen" => {
                            if body.get(j + 1).map(String::as_str) == Some("=") {
                                match body.get(j + 2).map(String::as_str) {
                                    Some("identity") => rgb_mode = ShaderColorMode::Identity,
                                    Some("vertex") | Some("exactvertex") | Some("fromclient") => rgb_mode = ShaderColorMode::Vertex,
                                    Some("oneminusvertex") | Some("oneminusfromclient") => rgb_mode = ShaderColorMode::OneMinusVertex,
                                    Some("entity") => rgb_mode = ShaderColorMode::Entity,
                                    Some("oneminusentity") => rgb_mode = ShaderColorMode::OneMinusEntity,
                                    Some("lightingdiffuse") => rgb_mode = ShaderColorMode::LightingDiffuse,
                                    _ => return None,
                                }
                                j += 3;
                            } else if body.get(j + 1).map(String::as_str) == Some("fixed") {
                                let c_end = find_matching_paren(body, j + 2)?;
                                let vals: Vec<f32> = body[j + 3..c_end]
                                    .iter()
                                    .filter_map(|s| s.parse().ok())
                                    .collect();
                                if vals.len() < 3 {
                                    return None;
                                }
                                let a = vals.get(3).copied().unwrap_or(1.0).clamp(0.0, 1.0);
                                tint = [vals[0], vals[1], vals[2], a];
                                rgb_mode = ShaderColorMode::Fixed;
                                if let WallEffectBlend::Alpha(_) = blend {
                                    blend = WallEffectBlend::Alpha(a);
                                }
                                j = c_end + 1;
                            } else if body.get(j + 1).map(String::as_str) == Some("wave") {
                                let w_end = find_matching_paren(body, j + 2)?;
                                rgb_wave = parse_shader_wave(&body[j + 3..w_end]);
                                if let Some(w) = rgb_wave {
                                    rgb_mode = ShaderColorMode::Wave(w);
                                }
                                j = w_end + 1;
                            } else {
                                return None;
                            }
                        }
                        "alphagen" => {
                            if body.get(j + 1).map(String::as_str) == Some("=") {
                                match body.get(j + 2).map(String::as_str) {
                                    Some("identity") => alpha_mode = ShaderColorMode::Identity,
                                    Some("vertex") | Some("fromclient") => alpha_mode = ShaderColorMode::Vertex,
                                    Some("oneminusvertex") | Some("oneminusfromclient") => alpha_mode = ShaderColorMode::OneMinusVertex,
                                    Some("entity") => alpha_mode = ShaderColorMode::Entity,
                                    Some("oneminusentity") => alpha_mode = ShaderColorMode::OneMinusEntity,
                                    _ => return None,
                                }
                                j += 3;
                            } else if body.get(j + 1).map(String::as_str) == Some("fixed") {
                                if body.get(j + 2).map(String::as_str) == Some("(") {
                                    let a_end = find_matching_paren(body, j + 2)?;
                                    let a = body[j + 3..a_end].first()?.parse::<f32>().ok()?.clamp(0.0, 1.0);
                                    tint[3] = a;
                                    alpha_mode = ShaderColorMode::Fixed;
                                    if let WallEffectBlend::Alpha(_) = blend {
                                        blend = WallEffectBlend::Alpha(a);
                                    }
                                    j = a_end + 1;
                                } else if body.get(j + 2).map(String::as_str) == Some("=") {
                                    let a = body.get(j + 3)?.parse::<f32>().ok()?.clamp(0.0, 1.0);
                                    tint[3] = a;
                                    alpha_mode = ShaderColorMode::Fixed;
                                    if let WallEffectBlend::Alpha(_) = blend {
                                        blend = WallEffectBlend::Alpha(a);
                                    }
                                    j += 4;
                                } else {
                                    return None;
                                }
                            } else if body.get(j + 1).map(String::as_str) == Some("vertdecay") {
                                let v_end = find_matching_paren(body, j + 2)?;
                                let vals = &body[j + 3..v_end];
                                if vals.len() != 3 {
                                    return None;
                                }
                                let top = (vals[0].parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0) as u8;
                                let bottom = (vals[1].parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0) as u8;
                                let height = vals[2].parse::<i16>().ok()?;
                                if height <= 0 {
                                    return None;
                                }
                                blend = WallEffectBlend::VertDecay(VertDecay { top, bottom, height });
                                j = v_end + 1;
                            } else if body.get(j + 1).map(String::as_str) == Some("timedecay") {
                                // RendOGL.dll dispatches AlphaGen TimeDecay (0xf) to a no-op RET at 0x20004950.
                                let t_end = find_matching_paren(body, j + 2)?;
                                j = t_end + 1;
                            } else if body.get(j + 1).map(String::as_str) == Some("wave") {
                                let w_end = find_matching_paren(body, j + 2)?;
                                alpha_wave = parse_shader_wave(&body[j + 3..w_end]);
                                if let Some(w) = alpha_wave {
                                    alpha_mode = ShaderColorMode::Wave(w);
                                }
                                j = w_end + 1;
                            } else {
                                return None;
                            }
                        }
                        "texgen" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            tex_gen = match body.get(j + 2).map(String::as_str) {
                                Some("environment") => TexGenMode::Environment,
                                Some("spheremap") => TexGenMode::SphereMap,
                                Some("spheremapenvironment") => TexGenMode::SphereMapEnvironment,
                                _ => TexGenMode::Base,
                            };
                            j += 3;
                        }
                        "textype" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            let _ = body.get(j + 2)?;
                            j += 3;
                        }
                        "bumpdetect" | "texcolorop" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            let _ = body.get(j + 2)?;
                            j += 3;
                        }
                        "texcoordmod" | "tcmod" => {
                            let tc_end = find_matching_paren(body, j + 1)?;
                            tc_mods.extend(parse_texcoord_mods(&body[j + 2..tc_end])?);
                            j = tc_end + 1;
                        }
                        "depthmask" => {
                            // RendOGL.dll EffectorCompileLayer (0x2003ced0) case 0xd at 0x2003dce0:
                            // bare `DepthMask` or truthy arg sets state flag 0x100 (glDepthMask(TRUE));
                            // falsy arg clears 0x100 (glDepthMask(FALSE)).
                            if body.get(j + 1).map(String::as_str) == Some("=") {
                                depth_mask = match body.get(j + 2).map(String::as_str) {
                                    Some("true" | "1") => Some(true),
                                    Some("false" | "0") => Some(false),
                                    _ => return None,
                                };
                                j += 3;
                            } else {
                                depth_mask = Some(true);
                                j += 1;
                            }
                        }
                        "alphafunc" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            alpha_func = Some(match body.get(j + 2).map(String::as_str) {
                                Some("gt0") => WallAlphaFunc::Gt0,
                                Some("lt128") => WallAlphaFunc::Lt128,
                                Some("ge128") => WallAlphaFunc::Ge128,
                                _ => return None,
                            });
                            j += 3;
                        }
                        "depthfunc" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            depth_func = match body.get(j + 2).map(String::as_str) {
                                Some("lequal") => WallDepthFunc::Lequal,
                                Some("equal") => WallDepthFunc::Equal,
                                _ => return None,
                            };
                            j += 3;
                        }
                        "clamptexcoords" => {
                            clamp_tex_coords = true;
                            j += 1;
                        }
                        _ => return None,
                    }
                }
                let base_name = base_name?;
                layers.push(WallEffectLayer {
                    base_name,
                    sequence,
                    blend,
                    tint,
                    tc_mods,
                    tex_gen,
                    rgb_wave,
                    alpha_wave,
                    rgb_mode,
                    alpha_mode,
                    alpha_func,
                    depth_mask,
                    depth_func,
                    clamp_tex_coords,
                });
                i = end + 1;
            }
            _ => return None,
        }
    }
    let mut it = layers.into_iter();
    let first = it.next()?;
    let extra_layers: Vec<WallEffectLayer> = it.collect();
    // Lightmapped walls with `Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'` and no alpha reduction
    // (e.g. Requiem's `ScrollN01` conveyor using opaque RGB `T08/ROLL04E7`) must render in the
    // opaque pass with depth writes enabled so `Sort = Water` lava beneath them cannot draw over them.
    let replaces_lightmap = has_lightmap_layer && matches!(first.blend, WallEffectBlend::Alpha(a) if a >= 1.0);
    let blend = if replaces_lightmap {
        WallEffectBlend::Opaque
    } else {
        first.blend
    };
    // The lightmap is an explicit layer. A fully opaque source-alpha
    // pass replaces its color, even though we retain its depth write.
    let use_lightmap = !no_lightmap && has_lightmap_layer && !replaces_lightmap;
    Some(WallEffectSpec {
        base_name: first.base_name,
        sequence: first.sequence,
        use_lightmap,
        lightmap_first,
        blend,
        tint: first.tint,
        tc_mods: first.tc_mods,
        tex_gen: first.tex_gen,
        rgb_wave: first.rgb_wave,
        alpha_wave: first.alpha_wave,
        rgb_mode: first.rgb_mode,
        alpha_mode: first.alpha_mode,
        alpha_func: first.alpha_func,
        depth_mask: first.depth_mask,
        depth_func: first.depth_func,
        clamp_tex_coords: first.clamp_tex_coords,
        extra_layers,
        wave_deform,
    })
}
