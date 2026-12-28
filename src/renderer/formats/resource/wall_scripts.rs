//! Wall script texture parsers, animated sequences, and blend/deform helpers.

use super::normalize_archive_texture_name;
use super::shader_effects::parse_deform_vertexes;

/// Direct image fallback only. Script-defined effectors and sky/special
/// surfaces are not equivalent to their name interpreted as a texture.
pub fn direct_wall_texture_name(name: &[u8], flags: u32, has_script: bool) -> Option<Vec<u8>> {
    if has_script || flags & 4 != 0 { return None; }
    normalize_archive_texture_name(name)
}

/// Approximate unknown scripts using their first ordinary map and a coarse blend.
/// This does not evaluate layers, modifiers, reflections, or procedural effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FallbackWallBlend {
    Opaque,
    Alpha(f32),
    Additive,
    AdditiveAlpha,
}

pub fn fallback_wall_script_texture(tokens: &[String]) -> Option<(Vec<u8>, FallbackWallBlend)> {
    let mut name = None;
    let mut blend = FallbackWallBlend::Opaque;
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("map") && tokens.get(i + 1).is_some_and(|t| t == "=") {
            if let Some(value) = tokens.get(i + 2) {
                if name.is_none() && !value.starts_with('$') { name = Some(value.as_str()); }
                i += 3;
                continue;
            }
        }
        if tokens[i].eq_ignore_ascii_case("blend") {
            if let Some(spec) = tokens.get(i + 1) {
                let lower = spec.to_ascii_lowercase();
                if lower.split_whitespace().eq(["one", "one"]) {
                    blend = FallbackWallBlend::Additive;
                } else if lower.split_whitespace().eq(["src_alpha", "one"]) {
                    blend = FallbackWallBlend::AdditiveAlpha;
                } else if lower.contains("one_minus_src_alpha") {
                    blend = FallbackWallBlend::Alpha(0.75);
                }
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    Some((normalize_archive_texture_name(name?.as_bytes())?, blend))
}

/// Exact invisible clip effect observed in the extracted enter map. The
/// preview omits its geometry rather than drawing a solid fallback. This does
/// not implement portal-specific blending or claim original depth behavior.
pub fn invisible_clip_wall_script(tokens: &[String]) -> bool {
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let ["shinemap", "(", "nolightmap", ")", "params", "(", "nospots", ")",
        "layer", "0", "(", "map", "=", name, "blend", blend,
        "noportalblend", portal_blend, "alphagen", "fixed", "(", alpha, ")", ")"] = t.as_slice()
        else { return false; };
    name.eq_ignore_ascii_case("t00/clip")
        && blend.split_whitespace().eq(["src_alpha", "one_minus_src_alpha"])
        && portal_blend.split_whitespace().eq(["dst_color", "zero"])
        && alpha.parse::<f32>().is_ok_and(|value| value == 0.0)
}

/// One unlit, fixed-alpha glass effect observed in the extracted enter map.
/// Other sort modes, lighting settings and layer operations are not implied.
pub fn translucent_glass_wall_script(tokens: &[String]) -> Option<(Vec<u8>, f32)> {
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let ["shinemap", "(", "nolightmap", "lftype", "=", "alpha", "lfperpixel",
        "lfscale", "=", "1", ")", "layer", "0", "(", "map", "=", name,
        "blend", blend, "alphagen", "fixed", "(", alpha, ")", ")"] = t.as_slice()
        else { return None; };
    if !blend.split_whitespace().eq(["src_alpha", "one_minus_src_alpha"]) { return None; }
    let alpha: f32 = alpha.parse().ok()?;
    if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) { return None; }
    Some((normalize_archive_texture_name(name.as_bytes())?, alpha))
}

pub fn expand_sequence_pattern(pattern: &str) -> Option<Vec<Vec<u8>>> {
    let (prefix, range) = pattern.split_once('#')?;
    let width = 1 + range.bytes().take_while(|&b| b == b'#').count();
    if width > 9 { return None; }
    let range = &range[width - 1..];
    let (first, rest) = range.split_once('_')?;
    let last_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (last, suffix) = rest.split_at(last_len);
    if first.is_empty() || first.len() > 3 || last.is_empty() || last.len() > 3
        || !first.bytes().all(|b| b.is_ascii_digit()) || suffix.contains('#') { return None; }
    let first: u32 = first.parse().ok()?;
    let last: u32 = last.parse().ok()?;
    if last < first || last - first >= 256 { return None; }
    (first..=last).map(|n|
        normalize_archive_texture_name(format!("{prefix}{n:0width$}{suffix}").as_bytes())).collect::<Option<_>>()
}

fn rewrite_first_wall_sequence_frame(tokens: &[String]) -> Option<(Vec<String>, Vec<Vec<u8>>, f32)> {
    let start = tokens.iter().position(|t| t == "sequence")?;
    let part = tokens.get(start..start.checked_add(9)?)?;
    let words: Vec<&str> = part.iter().map(String::as_str).collect();
    let ["sequence", "(", "maps", "=", pattern, "time", "=", duration, "loop"] =
        words.as_slice() else { return None; };
    if tokens.get(start + 9)?.as_str() != ")" { return None; }
    let seconds: f32 = duration.parse().ok()?;
    if !seconds.is_finite() || seconds <= 0.0 { return None; }
    let frames = expand_sequence_pattern(pattern)?;
    let name = frames.first()?.clone();
    let blend_before = start >= 2 && tokens[start - 2] == "blend";
    let mut rewritten = tokens[..start - if blend_before { 2 } else { 0 }].to_vec();
    rewritten.extend(["map".to_string(), "=".to_string(), String::from_utf8(name).ok()?]);
    if blend_before { rewritten.extend_from_slice(&tokens[start - 2..start]); }
    rewritten.extend_from_slice(&tokens[start + 10..]);
    Some((rewritten, frames, seconds))
}

/// Approximate a recognized lightmapped numbered sequence by its first frame.
/// The remaining sequence is deliberately not executed or claimed equivalent.
pub fn first_frame_wall_sequence(tokens: &[String]) -> Option<WallScriptTexture> {
    let (rewritten, _, _) = rewrite_first_wall_sequence_frame(tokens)?;
    let material = wall_script_texture(&rewritten)?;
    // Restrict the approximation to the observed lightmap-then-diffuse form.
    if !material.use_lightmap || !rewritten.iter().any(|t| t == "$lightmap") { return None; }
    Some(material)
}

/// Same first-frame approximation for the observed lightmapped sequence with
/// a separately rendered, static environment overlay.
pub fn first_frame_environment_wall_sequence(tokens: &[String])
    -> Option<(WallScriptTexture, EnvironmentWallOverlay)>
{
    environment_wall_script(&rewrite_first_wall_sequence_frame(tokens)?.0)
}

/// Frames and duration for the two narrowly recognized looping wall forms.
pub fn wall_texture_sequence(tokens: &[String]) -> Option<(Vec<Vec<u8>>, f32)> {
    let (rewritten, frames, seconds) = rewrite_first_wall_sequence_frame(tokens)?;
    if wall_script_texture(&rewritten).is_none() && environment_wall_script(&rewritten).is_none() {
        return None;
    }
    if !rewritten.iter().any(|t| t == "$lightmap") { return None; }
    Some((frames, seconds))
}

/// Observed additive looping sequences. The LightingN17 form ignores its
/// portal blend and map-compiler lighting metadata in the preview.
/// Reject other directives rather than silently dropping them.
pub fn additive_wall_sequence(tokens: &[String]) -> Option<(Vec<Vec<u8>>, f32)> {
    let (rewritten, frames, seconds) = rewrite_first_wall_sequence_frame(tokens)?;
    let t: Vec<&str> = rewritten.iter().map(String::as_str).collect();
    let blend = match t.as_slice() {
        ["shinemap", "(", "nolightmap", ")", "params", "(", "nospots", ")",
            "layer", "0", "(", "map", "=", _, "blend", blend, ")"] => *blend,
        ["shinemap", "(", "nolightmap", ")",
            "params", "(", "nospots", "material", "=", _, "cull", "=", "twosided", ")",
            "layer", "0", "(", "map", "=", _, "blend", blend, ")"] => *blend,
        ["shinemap", "(", "nolightmap", "lftype", "=", "color", "lfscale", "=", "2", ")",
            "params", "(", "sort", "=", "9", "nospots", ")", "layer", "0", "(",
            "map", "=", _, "blend", blend, "noportalblend", portal, ")"]
            if portal.split_whitespace().eq(["dst_color", "zero"]) => *blend,
        _ => return None,
    };
    if !blend.split_whitespace().eq(["one", "one"]) { return None; }
    Some((frames, seconds))
}

/// RendOGL 2004c490 divides the material clock by the frame duration
/// before truncating to an integer. Keep the quotient wide at frame boundaries.
pub fn wall_sequence_frame(time: f32, frame_seconds: f32, count: usize) -> Option<usize> {
    if !time.is_finite() || time < 0.0 || !frame_seconds.is_finite()
        || frame_seconds <= 0.0 || count == 0 { return None; }
    let frame = (time as f64 / frame_seconds as f64).floor();
    Some((frame % count as f64) as usize)
}

/// Match the native wall preview: use the current frame when loaded, then the
/// base texture, then the first available sequence frame. Missing frames keep
/// their time slots instead of shortening or speeding up the sequence.
pub fn available_wall_sequence_frame<T: Copy>(base: Option<T>, frames: &[Option<T>],
    time: f32, frame_seconds: f32) -> Option<T>
{
    wall_sequence_frame(time, frame_seconds, frames.len())
        .and_then(|i| frames[i])
        .or(base)
        .or_else(|| frames.iter().flatten().copied().next())
}

/// Conservative preview of one opaque static map. A small subset of Params
/// affects unsupported rendering features, so accepting it is an approximation.
pub fn simple_wall_script_texture(tokens: &[String]) -> Option<Vec<u8>> {
    let mut i = 0;
    let mut layer = None;
    let mut saw_params = false;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "params" if !saw_params => {
                saw_params = true;
                i += 1;
                if tokens.get(i)?.as_str() != "(" { return None; }
                i += 1;
                while tokens.get(i)?.as_str() != ")" {
                    match tokens[i].as_str() {
                        "nospots" | "nodetail" | "nomipmaps" => i += 1,
                        "sort" if tokens.get(i + 1)?.as_str() == "="
                            && tokens.get(i + 2)?.as_str() == "opaque" => i += 3,
                        "cull" if tokens.get(i + 1)?.as_str() == "="
                            && matches!(tokens.get(i + 2)?.as_str(), "front" | "back" | "twosided" | "disable" | "none") => i += 3,
                        _ => return None,
                    }
                }
                i += 1;
            }
            "layer" if layer.is_none() => {
                i += 1;
                if tokens.get(i)?.as_str() != "(" { i += 1; }
                if tokens.get(i)?.as_str() != "(" { return None; }
                i += 1;
                let mut map = None;
                while tokens.get(i)?.as_str() != ")" {
                    match tokens[i].as_str() {
                        "map" if map.is_none() && tokens.get(i + 1)?.as_str() == "=" => {
                            map = Some(normalize_archive_texture_name(tokens.get(i + 2)?.as_bytes())?);
                            i += 3;
                        }
                        "rgbgen" | "alphagen" if tokens.get(i + 1)?.as_str() == "="
                            && tokens.get(i + 2)?.as_str() == "identity" => i += 3,
                        "texgen" if tokens.get(i + 1)?.as_str() == "="
                            && tokens.get(i + 2)?.as_str() == "texture" => i += 3,
                        _ => return None,
                    }
                }
                layer = Some(map?);
                i += 1;
            }
            _ => return None,
        }
    }
    layer
}

#[derive(Debug, PartialEq, Eq)]
pub struct WallScriptTexture {
    pub name: Vec<u8>,
    pub use_lightmap: bool,
}

#[derive(Debug, PartialEq)]
pub struct EnvironmentWallOverlay {
    pub name: Vec<u8>,
    pub alpha: f32,
    pub scale: [f32; 2],
    pub additive: bool,
    pub lighting_n04_turbulence: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AdditiveEnvLayer {
    pub name: Vec<u8>,
    pub alpha: f32,
    pub scale: [f32; 2],
    pub rotate_deg_per_sec: f32,
    pub turbulence: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeformKind {
    #[default]
    Wave,
    Bulge,
    Squeeze,
    FromCenter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveDeformSpec {
    pub kind: DeformKind,
    pub div: f32,
    pub level: f32,
    pub amp: f32,
    pub phase: f32,
    pub freq: f32,
}

/// Resolve the detail microtexture (`Detail/dirty` by default) for opaque
/// surfaces unless `NoDetail` or `NoLightmap` is set.
pub fn surface_detail_texture(tokens: Option<&[String]>) -> Option<Vec<u8>> {
    let Some(tokens) = tokens else {
        return Some(b"detail/dirty".to_vec());
    };
    if tokens.iter().any(|t| t == "nodetail" || t == "nolightmap") {
        return None;
    }
    for w in tokens.windows(3) {
        if w[0] == "detail" && w[1] == "=" {
            return normalize_archive_texture_name(w[2].as_bytes());
        }
    }
    Some(b"detail/dirty".to_vec())
}

/// Recognize multi-layer additive rotating environment-mapped shaders such as
/// `LightingN10`.
pub fn lighting_n10_layers(tokens: &[String]) -> Option<Vec<AdditiveEnvLayer>> {
    let all: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let layer_start = all.iter().position(|&t| t == "layer")?;
    let header = &all[..layer_start];
    if !header.contains(&"nolightmap") || !header.windows(2).any(|w| w == ["sort", "="]) {
        return None;
    }
    let mut i = layer_start;
    let mut layers = Vec::new();
    while i < all.len() {
        if all.get(i) != Some(&"layer") || all.get(i + 2) != Some(&"(") {
            return None;
        }
        i += 3;
        let mut depth = 1usize;
        let body_start = i;
        while i < all.len() && depth > 0 {
            match all[i] {
                "(" => depth += 1,
                ")" => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        if depth != 0 {
            return None;
        }
        let body = &all[body_start..i - 1];
        let mut map_name = None;
        let mut additive = false;
        let mut env = false;
        let mut alpha = 1.0f32;
        let mut rotate = 0.0f32;
        let mut turbulence = false;
        let mut j = 0usize;
        while j < body.len() {
            match body[j] {
                "map" if body.get(j + 1) == Some(&"=") => {
                    map_name = body.get(j + 2).copied();
                    j += 3;
                }
                "blend" => {
                    if body.get(j + 1).is_some_and(|b| b.split_whitespace().eq(["one", "one"])) {
                        additive = true;
                    }
                    j += 2;
                }
                "texgen" if body.get(j + 1) == Some(&"=") && body.get(j + 2) == Some(&"environment") => {
                    env = true;
                    j += 3;
                }
                "alphagen" if body.get(j + 1) == Some(&"fixed") && body.get(j + 2) == Some(&"(") && body.get(j + 4) == Some(&")") => {
                    alpha = body[j + 3].parse().ok()?;
                    j += 5;
                }
                "angle" if body.get(j + 1) == Some(&"=") => {
                    rotate = body.get(j + 2)?.parse().ok()?;
                    j += 3;
                }
                "turbulence" => {
                    turbulence = true;
                    j += 1;
                }
                _ => j += 1,
            }
        }
        if !additive || !env {
            return None;
        }
        layers.push(AdditiveEnvLayer {
            name: normalize_archive_texture_name(map_name?.as_bytes())?,
            alpha: alpha.clamp(0.0, 1.0),
            scale: [1.0, 1.0],
            rotate_deg_per_sec: rotate,
            turbulence,
        });
    }
    (!layers.is_empty()).then_some(layers)
}

/// Recognize single-layer `Blend 'ONE ONE'` shaders with `TexCoordMod` `Rotate`
/// and/or `Scale`, such as `LightingN14` and `LightingN15`.
pub fn single_layer_additive_tcmod(tokens: &[String]) -> Option<(Vec<u8>, [f32; 2], f32)> {
    let all: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let layer0 = all.windows(3).position(|w| w == ["layer", "0", "("])?;
    if all[layer0 + 3..].windows(2).any(|w| w[0] == "layer") {
        return None;
    }
    let body = &all[layer0 + 3..];
    if !body.windows(2).any(|w| w[0] == "blend" && w[1].split_whitespace().eq(["one", "one"])) {
        return None;
    }
    if body.windows(3).any(|w| w == ["texgen", "=", "environment"])
        || body.iter().any(|&t| t == "sequence" || t == "procedure")
    {
        return None;
    }
    let map_name = body.windows(3).find(|w| w[0] == "map" && w[1] == "=")?.get(2).copied()?;
    let tex = normalize_archive_texture_name(map_name.as_bytes())?;
    let rotate = body
        .windows(3)
        .find(|w| w[0] == "angle" && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let uscale = body
        .windows(3)
        .find(|w| w[0] == "uscale" && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(1.0);
    let vscale = body
        .windows(3)
        .find(|w| w[0] == "vscale" && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(1.0);
    if rotate == 0.0 && uscale == 1.0 && vscale == 1.0 {
        return None;
    }
    Some((tex, [uscale, vscale], rotate))
}

/// Recognize `LightingN11`, `LightingN12`, `LightingN13`, `LightingN16`:
/// `Water::Pattern01` base (with optional `DeformVertexes` wave/squeeze and
/// `RgbGen 'Fixed'` tint) plus a `Layer '1'` overlay.
pub fn lighting_n11_script(tokens: &[String]) -> Option<(Vec<u8>, [f32; 4], WaveDeformSpec, AdditiveEnvLayer)> {
    let all: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let layer1 = all.windows(2).position(|w| w == ["layer", "1"])?;
    let base_tokens = &all[..layer1];
    let overlay_tokens = &all[layer1..];
    if !base_tokens.windows(3).any(|w| w == ["procedure", "=", "pattern01"]) {
        return None;
    }
    let base_map = base_tokens
        .windows(3)
        .find(|w| w[0] == "map" && w[1] == "=")?[2];
    let base_tex = normalize_archive_texture_name(base_map.as_bytes())?;
    let tint = base_tokens
        .windows(8)
        .find(|w| w[0] == "rgbgen" && w[1] == "fixed" && w[2] == "(" && w[7] == ")")
        .and_then(|w| {
            Some([
                w[3].parse::<f32>().ok()?,
                w[4].parse::<f32>().ok()?,
                w[5].parse::<f32>().ok()?,
                w[6].parse::<f32>().ok()?,
            ])
        })
        .unwrap_or([1.0; 4]);
    let deform_kind = base_tokens
        .windows(2)
        .find_map(|w| match w {
            ["deformvertexes", "wave"] => Some(DeformKind::Wave),
            ["deformvertexes", "squeeze"] => Some(DeformKind::Squeeze),
            ["deformvertexes", "bulge"] => Some(DeformKind::Bulge),
            ["deformvertexes", "fromcenter"] => Some(DeformKind::FromCenter),
            _ => None,
        });
    let wave = if let Some(kind) = deform_kind {
        let div = base_tokens.windows(3).find(|w| w[0] == "div" && w[1] == "=")
            .and_then(|w| w[2].parse::<f32>().ok()).unwrap_or(150.0);
        let level = base_tokens.windows(3).find(|w| w[0] == "level" && w[1] == "=")
            .and_then(|w| w[2].parse::<f32>().ok()).unwrap_or(0.0);
        let amp = base_tokens.windows(3).find(|w| w[0] == "amp" && w[1] == "=")
            .and_then(|w| w[2].parse::<f32>().ok()).unwrap_or(2.0);
        let phase = base_tokens.windows(3).find(|w| w[0] == "phase" && w[1] == "=")
            .and_then(|w| w[2].parse::<f32>().ok()).unwrap_or(0.0);
        let freq = base_tokens.windows(3).find(|w| w[0] == "freq" && w[1] == "=")
            .and_then(|w| w[2].parse::<f32>().ok()).unwrap_or(0.5);
        WaveDeformSpec { kind, div, level, amp, phase, freq }
    } else {
        WaveDeformSpec { kind: DeformKind::Wave, div: 150.0, level: 0.0, amp: 0.0, phase: 0.0, freq: 0.5 }
    };
    let overlay_map = overlay_tokens
        .windows(3)
        .find(|w| w[0] == "map" && w[1] == "=")?[2];
    let overlay_tex = normalize_archive_texture_name(overlay_map.as_bytes())?;
    let alpha = overlay_tokens
        .windows(5)
        .find(|w| w[0] == "alphagen" && w[1] == "fixed" && w[2] == "(" && w[4] == ")")
        .and_then(|w| w[3].parse::<f32>().ok())
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let uscale = overlay_tokens
        .windows(3)
        .find(|w| w[0] == "uscale" && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok())
        .unwrap_or(1.0);
    let vscale = overlay_tokens
        .windows(3)
        .find(|w| w[0] == "vscale" && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok())
        .unwrap_or(1.0);
    let turbulence = overlay_tokens.contains(&"turbulence");
    Some((
        base_tex,
        tint,
        wave,
        AdditiveEnvLayer {
            name: overlay_tex,
            alpha,
            scale: [uscale, vscale],
            rotate_deg_per_sec: 0.0,
            turbulence,
        },
    ))
}

/// Recognize the shipped static chrome overlay without accepting arbitrary
/// nested directives or silently discarding an unsupported layer.
pub fn environment_wall_script(tokens: &[String]) -> Option<(WallScriptTexture, EnvironmentWallOverlay)> {
    let all: Vec<&str> = tokens.iter().map(String::as_str).collect();
    if let ["shinemap", "(", "nolightmap", ")", "params", "(", "nospots", ")",
        "layer", "0", "(", "map", "=", "t00/black", ")", "layer", "1", "(",
        "map", "=", "t98/lasr01gh", "blend", blend, "texgen", "=", "environment",
        "texcoordmod", "(", "turbulence", "(", "const", "=", "0", "scale", "=",
        "0.45", "start", "=", "0", "freq", "=", "0.1", ")", ")", ")"] = all.as_slice()
    {
        if !blend.split_whitespace().eq(["one", "one"]) { return None; }
        return Some((WallScriptTexture { name: b"t00/black".to_vec(), use_lightmap: false },
            EnvironmentWallOverlay { name: b"t98/lasr01gh".to_vec(), alpha: 1.0,
                scale: [1.0, 1.0], additive: true, lighting_n04_turbulence: true }));
    }
    let start = tokens.iter().rposition(|t| t == "layer")?;
    let t: Vec<&str> = tokens[start..].iter().map(String::as_str).collect();
    let ["layer", "2", "(", "map", "=", name, "texgen", "=", "environment",
        "blend", blend, "alphagen", "fixed", "(", alpha, ")", "tcmod", "(",
        "scale", "(", "uscale", "=", u, "vscale", "=", v, ")", ")", ")"] = t.as_slice()
        else { return None; };
    if blend.split_whitespace().collect::<Vec<_>>() != ["src_alpha", "one_minus_src_alpha"] {
        return None;
    }
    let alpha: f32 = alpha.parse().ok()?;
    let scale = [u.parse::<f32>().ok()?, v.parse::<f32>().ok()?];
    if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha)
        || scale.iter().any(|v| !v.is_finite()) { return None; }
    let base = wall_script_texture(&tokens[..start])?;
    if !base.use_lightmap || !tokens[..start].iter().any(|t| t == "$lightmap") { return None; }
    Some((base, EnvironmentWallOverlay {
        name: normalize_archive_texture_name(name.as_bytes())?, alpha, scale, additive: false,
        lighting_n04_turbulence: false,
    }))
}

/// Static masked diffuse followed by an equal-depth lightmap. This is limited
/// to the TransHole forms observed in the shipped map. LMRes is map lighting
/// metadata, not a change to the recognized rendering layers.
pub fn cutout_wall_script(tokens: &[String]) -> Option<WallScriptTexture> {
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let prefix = t.get(..11)?;
    let ["shinemap", "(", "transhole", "lmres", "=", resolution, "lftype", "=", "alpha", "lfperpixel", ")"] = prefix else { return None; };
    if !matches!(*resolution, "16" | "64") { return None; }
    let start = t.iter().position(|&s| s == "layer")?;
    let ["layer", "0", "(", "map", "=", name, "blend", blend,
        "alphafunc", "=", "ge128", "depthmask", "rgbgen", "=", "identity", ")",
        "layer", "1", "(", "map", "=", "$lightmap", "rgbgen", "=", "identity",
        "blend", lm_blend, "depthfunc", "=", "equal", ")"] = &t[start..] else { return None; };
    if blend.split_whitespace().collect::<Vec<_>>() != ["one", "zero"]
        || lm_blend.split_whitespace().collect::<Vec<_>>() != ["dst_color", "zero"] {
        return None;
    }
    // Geometry directives do not change the color/depth passes above.
    // Keep wall_effect_spec's deformation, but validate the remaining
    // material parameters with the same rules as static grates.
    let mut params = Vec::new();
    let mut i = prefix.len();
    while i < start {
        match t[i] {
            "tesssize" if t.get(i + 1) == Some(&"=") => {
                tokens.get(i + 2)?.parse::<u32>().ok()?;
                i += 3;
            }
            "deformvertexes" if t.get(i + 1) == Some(&"wave") => {
                i = parse_deform_vertexes(&tokens[..start], i)?.1;
            }
            _ => {
                params.push(tokens[i].clone());
                i += 1;
            }
        }
    }
    params.extend(["layer", "(", "map", "=", "t00/x", ")"].into_iter().map(str::to_string));
    wall_script_texture(&params)?;
    Some(WallScriptTexture { name: normalize_archive_texture_name(name.as_bytes())?, use_lightmap: true })
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayeredWreckWallScript {
    pub base_name: Vec<u8>,
    pub env_name: Vec<u8>,
    pub env_v_scroll: f32,
    pub decal_name: Vec<u8>,
    pub use_lightmap: bool,
}

/// Matches `Landa/wreck.ses`-style 4-layer scripts: opaque base (`Layer '0'`),
/// additive environment scroll (`Layer '1'`), alpha decal (`Layer '2'`), and
/// `$lightmap` (`Layer '3'`).
pub fn layered_wreck_wall_script(tokens: &[String]) -> Option<LayeredWreckWallScript> {
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let l0 = t.windows(3).position(|w| w == ["layer", "0", "("])?;
    let l1 = t.windows(3).position(|w| w == ["layer", "1", "("])?;
    let l2 = t.windows(3).position(|w| w == ["layer", "2", "("])?;
    let l3 = t.windows(3).position(|w| w == ["layer", "3", "("])?;
    if !(l0 < l1 && l1 < l2 && l2 < l3) {
        return None;
    }
    let (base_name, env_name, env_v_scroll, decal_name, use_lightmap) = match (
        &t[l0..l1],
        &t[l1..l2],
        &t[l2..l3],
        &t[l3..],
    ) {
        (
            ["layer", "0", "(", "map", "=", base, "alphagen", "fixed", "=", "1", ")"],
            ["layer", "1", "(", "map", "=", env, "blend", b1, "texgen", "=", "environment",
             "alphagen", "fixed", "=", "1", "texcoordmod", "(", "scroll", "(", "vscroll", "=", vs, ")", ")", ")"],
            ["layer", "2", "(", "map", "=", decal, "blend", b2, ")"],
            ["layer", "3", "(", "map", "=", "$lightmap", "blend", b3, ")"],
        ) if b1.split_whitespace().eq(["one", "one"])
            && b2.split_whitespace().eq(["src_alpha", "one_minus_src_alpha"])
            && b3.split_whitespace().eq(["dst_color", "zero"]) =>
        {
            let v_scroll = vs.parse::<f32>().ok().filter(|v| v.is_finite())?;
            (
                normalize_archive_texture_name(base.as_bytes())?,
                normalize_archive_texture_name(env.as_bytes())?,
                v_scroll,
                normalize_archive_texture_name(decal.as_bytes())?,
                true,
            )
        }
        _ => return None,
    };
    Some(LayeredWreckWallScript { base_name, env_name, env_v_scroll, decal_name, use_lightmap })
}

/// The narrowly recognized shipped lightflow VertDecay material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VertDecay {
    pub top: u8,
    pub bottom: u8,
    pub height: i16,
}

pub fn lightflow_wall_preview(tokens: &[String]) -> Option<(Vec<u8>, VertDecay)> {
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let ["shinemap", "(", "nolightmap", ")", "params", "(", rest @ ..] = t.as_slice()
        else { return None };
    let rest = rest.strip_prefix(&["nospots"]).unwrap_or(rest);
    let ["cull", "=", "none", ")", "layer", "0", "(", "map", "=", name,
        "blend", blend, "alphagen", "vertdecay", "(", top, bottom, height, ")", ")"] = rest
        else { return None };
    if blend.split_whitespace().collect::<Vec<_>>() != ["src_alpha", "one_minus_src_alpha"] {
        return None;
    }
    let top = top.parse::<f32>().ok()?;
    let bottom = bottom.parse::<f32>().ok()?;
    let height = height.parse::<i16>().ok()?;
    if !top.is_finite() || !bottom.is_finite()
        || !(0.0..=1.0).contains(&top) || !(0.0..=1.0).contains(&bottom) || height <= 0 {
        return None;
    }
    Some((normalize_archive_texture_name(name.as_bytes())?, VertDecay {
        top: (top * 255.0) as u8,
        bottom: (bottom * 255.0) as u8,
        height,
    }))
}

/// Exact shipped lava script gate. The returned tint does not implement the
/// palette procedure or establish the original timing of texture modifiers.
pub fn lava_wall_preview(tokens: &[String]) -> Option<(Vec<u8>, [f32; 4])> {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let ["shinemap", "(", "nolightmap", ")", "params", "(", "sort", "=", "water",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=", "liquids/lava01",
        "procedure", "=", "lava01", "blend", blend, "rgbgen", "fixed", "(",
        r, g, b, a, ")", "texcoordmod", "(", "turbulence", "(",
        "const", "=", "0", "scale", "=", "0.2", "start", "=", "0", "freq", "=",
        "0.02", ")", "stretch", "(", "form", "=", form, "const", "=", "1",
        "scale", "=", "0.1", "start", "=", "64", "freq", "=", "0.05", ")", ")", ")"] =
        words.as_slice() else { return None };
    if !matches!(*form, "1" | "7") { return None; }
    if !blend.split_whitespace().eq(["src_alpha", "one_minus_src_alpha"]) { return None; }
    let tint = [
        r.parse::<f32>().ok()?,
        g.parse::<f32>().ok()?,
        b.parse::<f32>().ok()?,
        a.parse::<f32>().ok()?,
    ];
    Some((b"liquids/lava01".to_vec(), tint))
}

/// Visual approximation of turbulence and stretch on already-normalized UVs.
pub fn lava_preview_uv(uv: [f32; 2], position: [f32; 3], time: f32) -> [f32; 2] {
    if !time.is_finite() || !uv.iter().chain(position.iter()).all(|v| v.is_finite()) { return uv; }
    let phase = time.rem_euclid(1000.0) * std::f32::consts::TAU;
    let stretch = 1.0 + 0.1 * (phase * 0.05).sin();
    let wave = phase * 0.02;
    [
        (uv[0] - 0.5) * stretch + 0.5 + 0.2 * (position[1] / 128.0 + wave).sin(),
        (uv[1] - 0.5) * stretch + 0.5 + 0.2 * (position[0] / 128.0 + wave).sin(),
    ]
}

/// Static model of the callback at 0x200430e0 for finite Z and positive
/// height. Caller supplies the maximum Z of the original render batch.
pub fn vert_decay_alpha(decay: VertDecay, max_z: f32, z: f32) -> Option<u8> {
    if !max_z.is_finite() || !z.is_finite() || decay.height <= 0 { return None; }
    let factor = (1.0 - (max_z - z) / f32::from(decay.height)).clamp(0.0, 1.0);
    Some((factor * (f32::from(decay.top) - f32::from(decay.bottom))
        + f32::from(decay.bottom)) as u8)
}

/// Render the wall layers of the common fixed-color light-flare script.
/// The flare itself and map-compiler surface lighting are not rendered.
pub fn flare_wall_script_base(tokens: &[String]) -> Option<WallScriptTexture> {
    let mut plain = Vec::new();
    let mut i = 0;
    let mut saw_flare = false;
    let mut saw_surface = false;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "shinemap" if !saw_surface => {
                let part = tokens.get(i..i + 6)?;
                if part[1] != "(" || part[2] != "surflight" || part[3] != "=" || part[5] != ")"
                    || !part[4].parse::<f32>().ok()?.is_finite() { return None; }
                saw_surface = true;
                i += 6;
            }
            "flare" if !saw_flare => {
                let part = tokens.get(i..i + 16)?;
                let p: Vec<&str> = part.iter().map(String::as_str).collect();
                let ["flare", "(", "flare", "=", name, "rgbstyle", "fixed", "(",
                    r, g, b, a, ")", "colorscale", "=", scale] = p.as_slice() else { return None; };
                if name.is_empty() || name.chars().any(|c| !c.is_ascii_alphanumeric() && c != '_' && c != '-') {
                    return None;
                }
                if [r, g, b, a, scale].iter().any(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()).is_none())
                    || tokens.get(i + 16)?.as_str() != ")" { return None; }
                saw_flare = true;
                i += 17;
            }
            _ => {
                // Copy a complete top-level block; never strip directives
                // inside a layer or other unsupported nested block.
                let start = i;
                i += 1;
                if tokens.get(i)?.as_str() != "(" { i += 1; }
                if tokens.get(i)?.as_str() != "(" { return None; }
                let mut depth = 1usize;
                i += 1;
                while depth != 0 {
                    match tokens.get(i)?.as_str() {
                        "(" => depth = depth.checked_add(1)?,
                        ")" => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                plain.extend_from_slice(&tokens[start..i]);
            }
        }
    }
    if !saw_flare { return None; }
    wall_script_texture(&plain)
}

/// Two-layer lightmap * diffuse and one-layer NoLightmap forms found in the
/// extracted enter map. Material names affect physics, which this preview does
/// not implement. All other unrecognized blocks remain unsupported.
pub fn wall_script_texture(tokens: &[String]) -> Option<WallScriptTexture> {
    if let Some(name) = simple_wall_script_texture(tokens) {
        return Some(WallScriptTexture { name, use_lightmap: true });
    }
    let mut i = 0;
    let mut no_lightmap = false;
    let mut lightmap_layer = false;
    let mut saw_params = false;
    let mut diffuse: Option<Vec<u8>> = None;
    while i < tokens.len() {
        let name = tokens.get(i)?.as_str();
        i += 1;
        if name == "layer" && tokens.get(i)?.as_str() != "(" { i += 1; }
        if tokens.get(i)?.as_str() != "(" { return None; }
        i += 1;
        let start = i;
        while tokens.get(i)?.as_str() != ")" {
            if tokens[i] == "(" { return None; }
            i += 1;
        }
        let block = &tokens[start..i];
        i += 1;
        match name {
            "shinemap" if !no_lightmap && block.len() == 1 && block[0] == "nolightmap" => no_lightmap = true,
            "params" if !saw_params => {
                saw_params = true;
                let mut j = 0;
                while j < block.len() {
                    if block[j] == "material" && block.get(j + 1)?.as_str() == "="
                        && !matches!(block.get(j + 2)?.as_str(), "(" | ")" | "=") {
                        j += 3;
                    } else if matches!(block[j].as_str(), "nospots" | "nodetail" | "nomipmaps") {
                        j += 1;
                    } else if block[j] == "sort" && block.get(j + 1)?.as_str() == "="
                        && block.get(j + 2)?.as_str() == "opaque" {
                        j += 3;
                    } else if block[j] == "cull" && block.get(j + 1)?.as_str() == "="
                        && matches!(block.get(j + 2)?.as_str(), "front" | "back" | "twosided" | "disable" | "none") {
                        j += 3;
                    } else { return None; }
                }
            }
            "layer" if block.iter().map(String::as_str).eq(["map", "=", "$lightmap"]) => {
                if lightmap_layer || diffuse.is_some() || no_lightmap { return None; }
                lightmap_layer = true;
            }
            "layer" if diffuse.is_none() => {
                let mut plain = block.to_vec();
                if lightmap_layer {
                    if plain.len() < 2 || plain[plain.len() - 2] != "blend"
                        || plain.last()?.split_whitespace().collect::<Vec<_>>() != ["dst_color", "zero"] {
                        return None;
                    }
                    plain.truncate(plain.len() - 2);
                }
                let mut normalized = vec!["layer".to_string(), "(".to_string()];
                normalized.extend(plain);
                normalized.push(")".into());
                diffuse = Some(simple_wall_script_texture(&normalized)?);
            }
            _ => return None,
        }
    }
    if no_lightmap && lightmap_layer { return None; }
    Some(WallScriptTexture { name: diffuse?, use_lightmap: !no_lightmap })
}
