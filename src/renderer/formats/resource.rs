//! Bounded reader for the engine's SPCK version-1 resource archives.
//! Disk records are distinct from the engine's 0x60-byte runtime records.
//! This is not yet connected to the engine filesystem or renderer registry.

#[path = "../../../shared/spck.rs"]
mod spck;
use spck::word;
pub use spck::{ResourceArchive, ResourceEntry, ResourceError, decode_lzss};

/// Resolve the simple `archive/entry` form used by the shipped startup
/// textures. RendOGL 0x2007d230 normalizes slashes, derives an archive name
/// and adds `.stx` before calling the engine path method. Complex paths and
/// extensions are deliberately rejected until their behavior is verified.
/// The returned archive is a name, not a filesystem path.
pub fn split_startup_texture_name(name: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let separator = name.iter().position(|&b| b == b'/' || b == b'\\')?;
    let (archive, rest) = name.split_at(separator);
    let entry = &rest[1..];
    if archive.is_empty() || entry.is_empty()
        || archive.iter().chain(entry).any(|&b| b == 0 || b == b'/' || b == b'\\' || b == b'.')
        || archive.len() > 59 || entry.len() > 63 {
        return None;
    }
    let mut filename = archive.to_vec();
    filename.extend_from_slice(b".stx");
    Some((filename, entry))
}

/// Normalize the supported two-component archive name. The original removes
/// an image extension before registry lookup. Reject complex paths and unusual
/// suffixes instead of reproducing its unchecked path parser.
pub fn normalize_archive_texture_name(name: &[u8]) -> Option<Vec<u8>> {
    let separator = name.iter().position(|&b| b == b'/' || b == b'\\')?;
    let entry = name.get(separator + 1..)?;
    let end = if let Some(dot) = entry.iter().position(|&b| b == b'.') {
        let extension = &entry[dot + 1..];
        if extension.is_empty() || extension.len() > 8 || !extension.iter().all(u8::is_ascii_alphanumeric) {
            return None;
        }
        separator + 1 + dot
    } else { name.len() };
    let stem = &name[..end];
    if !stem.iter().all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'/' | b'\\')) {
        return None;
    }
    split_startup_texture_name(stem)?;
    let mut result = stem.to_vec();
    result[separator] = b'/';
    Some(result)
}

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

/// Default on; only the explicit value "0" disables static lightmaps.
pub fn lightmap_preview_enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value != Some(std::ffi::OsStr::new("0"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DxtFormat {
    Dxt1,
    Dxt3,
    Dxt5,
}

impl DxtFormat {
    /// Map `OGLTextureInfo::flags` (`0x400000`/`0x800000`/`0x1000000`) from `CreateOrUpdateTextureFromPixels` (`0x2007d6a0`).
    pub fn from_stx_flags(flags: u32) -> Option<Self> {
        if (flags & 0x400000) != 0 {
            Some(Self::Dxt1)
        } else if (flags & 0x800000) != 0 {
            Some(Self::Dxt3)
        } else if (flags & 0x1000000) != 0 {
            Some(Self::Dxt5)
        } else {
            None
        }
    }

    pub fn gl_internal_format(self) -> u32 {
        match self {
            Self::Dxt1 => 0x83f1, // GL_COMPRESSED_RGBA_S3TC_DXT1_EXT
            Self::Dxt3 => 0x83f2, // GL_COMPRESSED_RGBA_S3TC_DXT3_EXT
            Self::Dxt5 => 0x83f3, // GL_COMPRESSED_RGBA_S3TC_DXT5_EXT
        }
    }

    pub fn block_bytes(self) -> usize {
        match self {
            Self::Dxt1 => 8,
            Self::Dxt3 | Self::Dxt5 => 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedTextureData {
    pub format: DxtFormat,
    pub mip_data: Vec<u8>,
    pub no_mipmaps: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ArchivedTexture {
    pub width: u32,
    pub height: u32,
    pub payload_format: u32,
    /// Source expansion only: formats 2 and 3 are later quantized by the DLL, so
    /// these bytes are not asserted to equal its final uploaded pixels.
    pub pixels: Vec<[u8; 4]>,
    /// Original palette and indices for format 0, before the renderer's
    /// conditional palette channel swap and other upload processing.
    pub indexed: Option<IndexedTextureSource>,
    /// Pre-compressed DXT1/DXT3/DXT5 mipmap chain when `flags & 0x1c00000 != 0`.
    pub compressed: Option<CompressedTextureData>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct IndexedTextureSource {
    pub palette: [[u8; 4]; 256],
    pub indices: Vec<u8>,
    /// The DLL scans all 256 palette alpha bytes, including unused entries.
    pub has_nonopaque_palette_entry: bool,
}

/// Decoded sources only; these are not renderer registry entries or the
/// quantized images uploaded by the original DLL.
#[derive(Debug, PartialEq, Eq)]
pub struct StartupTextureSources {
    pub notex: ArchivedTexture,
    pub white: ArchivedTexture,
    pub dot_r: ArchivedTexture,
}

/// Read the known startup archives from an explicitly provided texture
/// directory. This does not invoke the engine's path-joining method or model
/// fallback/image-file lookup. All archive reads and decoded images are
/// bounded, and no partially loaded set is returned on error.
pub fn load_startup_texture_sources(directory: &std::path::Path)
    -> Result<StartupTextureSources, String>
{
    const ARCHIVE_LIMIT: u64 = 32 * 1024 * 1024;
    const TEXTURE_LIMIT: usize = 4 * 1024 * 1024;
    let notex = load_named_texture_source(directory, b"T00/notex", ARCHIVE_LIMIT, TEXTURE_LIMIT)?;
    let white = load_named_texture_source(directory, b"T00/white", ARCHIVE_LIMIT, TEXTURE_LIMIT)?;
    let dot_r = load_named_texture_source(directory, b"Lens/dot_r", ARCHIVE_LIMIT, TEXTURE_LIMIT)?;
    Ok(StartupTextureSources { notex, white, dot_r })
}

fn find_file_case_insensitive(directory: &std::path::Path, filename: &str) -> Option<std::path::PathBuf> {
    let direct_path = directory.join(filename);
    if direct_path.is_file() {
        return Some(direct_path);
    }
    std::fs::read_dir(directory)
        .ok()
        .and_then(|entries| {
            entries.flatten().find_map(|entry| {
                let name = entry.file_name();
                if name.to_string_lossy().eq_ignore_ascii_case(filename) && entry.path().is_file() {
                    Some(entry.path())
                } else {
                    None
                }
            })
        })
}

fn load_7z_archive_entries(path: &std::path::Path)
    -> Result<std::sync::Arc<std::collections::HashMap<String, Vec<u8>>>, String>
{
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<HashMap<String, Vec<u8>>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if let Ok(guard) = cache.lock() {
        if let Some(entries) = guard.get(&key) {
            return Ok(Arc::clone(entries));
        }
    }

    let file = std::fs::File::open(path)
        .map_err(|error| format!("{}: open 7z failed: {error}", path.display()))?;
    let mut archive = sevenz_turbo::ArchiveReader::new(file, sevenz_turbo::Password::empty())
        .map_err(|error| format!("{}: open 7z failed: {error}", path.display()))?;
    let mut map = HashMap::new();
    archive
        .for_each_entries(|entry, reader| {
            if !entry.is_directory() {
                let entry_name = entry.name().replace('\\', "/");
                if let Some(filename) = entry_name.rsplit('/').next() {
                    let stem = filename
                        .strip_suffix(".png")
                        .or_else(|| filename.strip_suffix(".PNG"))
                        .unwrap_or_else(|| {
                            if let Some(dot) = filename.rfind('.') {
                                &filename[..dot]
                            } else {
                                filename
                            }
                        });
                    if filename.to_ascii_lowercase().ends_with(".png") {
                        let mut data = Vec::new();
                        reader.read_to_end(&mut data)?;
                        map.insert(stem.to_ascii_lowercase(), data);
                    }
                }
            }
            Ok(true)
        })
        .map_err(|error| format!("{}: read 7z failed: {error}", path.display()))?;

    let arc = Arc::new(map);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, Arc::clone(&arc));
    }
    Ok(arc)
}

pub fn decode_png_archived_texture(bytes: &[u8], limit: usize) -> Result<ArchivedTexture, String> {
    let probe = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(|error| format!("png header error: {error}"))?;
    let probe_info = probe.info();
    let width = probe_info.width;
    let height = probe_info.height;
    let count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "png dimensions overflow".to_string())?;
    let rgba_size = count
        .checked_mul(4)
        .ok_or_else(|| "png dimensions overflow".to_string())?;
    if rgba_size > limit {
        return Err("png decoded size exceeds limit".to_string());
    }

    // Preserve 8-bit indexed PNG palettes (PLTE + optional tRNS) for procedural fire/spark
    // textures (Sparks::HellFire*, MonitorNoise, DeskFire, ctf_base, etc.).
    if probe_info.color_type == png::ColorType::Indexed
        && probe_info.bit_depth == png::BitDepth::Eight
        && let Some(plte) = probe_info.palette.as_deref()
    {
        let mut retained_palette = [[0u8; 4]; 256];
        for (dst, rgb) in retained_palette.iter_mut().zip(plte.chunks_exact(3)) {
            *dst = [rgb[0], rgb[1], rgb[2], 255];
        }
        if let Some(trns) = probe_info.trns.as_deref() {
            for (dst, &a) in retained_palette.iter_mut().zip(trns.iter()) {
                dst[3] = a;
            }
        }
        let mut reader = probe;
        let output_size = reader
            .output_buffer_size()
            .ok_or_else(|| "png output buffer size overflow".to_string())?;
        let mut buf = vec![0u8; output_size];
        let frame = reader
            .next_frame(&mut buf)
            .map_err(|error| format!("png decode error: {error}"))?;
        let indices = buf[..frame.buffer_size()].to_vec();
        if indices.len() != count {
            return Err("png indexed buffer size mismatch".to_string());
        }
        let mut pixels = Vec::with_capacity(count);
        for &idx in &indices {
            pixels.push(retained_palette[idx as usize]);
        }
        let has_nonopaque_palette_entry = retained_palette.iter().any(|entry| entry[3] != 255);
        return Ok(ArchivedTexture {
            width,
            height,
            payload_format: 0,
            pixels,
            indexed: Some(IndexedTextureSource {
                palette: retained_palette,
                indices,
                has_nonopaque_palette_entry,
            }),
            compressed: None,
        });
    }

    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("png header error: {error}"))?;
    let output_size = reader
        .output_buffer_size()
        .ok_or_else(|| "png output buffer size overflow".to_string())?;
    let mut buf = vec![0u8; output_size];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|error| format!("png decode error: {error}"))?;
    let slice = &buf[..frame.buffer_size()];
    let mut pixels = Vec::with_capacity(count);
    let payload_format = match frame.color_type {
        png::ColorType::Rgba => {
            for p in slice.chunks_exact(4) {
                pixels.push([p[0], p[1], p[2], p[3]]);
            }
            3
        }
        png::ColorType::Rgb => {
            for p in slice.chunks_exact(3) {
                pixels.push([p[0], p[1], p[2], 255]);
            }
            2
        }
        png::ColorType::GrayscaleAlpha => {
            for p in slice.chunks_exact(2) {
                pixels.push([p[0], p[0], p[0], p[1]]);
            }
            3
        }
        png::ColorType::Grayscale => {
            for &g in slice {
                pixels.push([g, g, g, 255]);
            }
            2
        }
        other => return Err(format!("unsupported png color type: {other:?}")),
    };
    Ok(ArchivedTexture {
        width,
        height,
        payload_format,
        pixels,
        indexed: None,
        compressed: None,
    })
}

/// Load a simple `archive/entry` texture source from a supplied directory.
/// Prefers `<archive>.7z` containing PNGs when present, falling back to `<archive>.stx`.
/// This implements neither the engine filesystem callback nor image-file
/// fallback. In particular it must not be used as evidence that a GL texture
/// or renderer registry record exists. Paths are deliberately restricted to
/// portable ASCII filename components to prevent directory traversal.
pub fn load_named_texture_source(
    directory: &std::path::Path, name: &[u8], archive_limit: u64, texture_limit: usize,
) -> Result<ArchivedTexture, String> {
    use std::io::Read;
    let normalized = normalize_archive_texture_name(name).ok_or("unsupported texture name")?;
    let (archive_name, entry) = split_startup_texture_name(&normalized)
        .ok_or("unsupported texture name")?;
    let archive_name = std::str::from_utf8(&archive_name).map_err(|_| "invalid archive name")?;
    let archive_stem = archive_name.strip_suffix(".stx").unwrap_or(archive_name);
    let sevenz_name = format!("{archive_stem}.7z");

    if let Some(sevenz_path) = find_file_case_insensitive(directory, &sevenz_name) {
        let meta = std::fs::metadata(&sevenz_path)
            .map_err(|error| format!("{sevenz_name}: stat failed: {error}"))?;
        if meta.len() > archive_limit {
            return Err(format!("{sevenz_name}: archive exceeds size limit"));
        }
        let entries = load_7z_archive_entries(&sevenz_path)?;
        let entry_key = std::str::from_utf8(entry)
            .map_err(|_| "invalid entry name")?
            .to_ascii_lowercase();
        let png_bytes = entries
            .get(&entry_key)
            .ok_or_else(|| format!("{sevenz_name}: texture entry missing: {}", String::from_utf8_lossy(entry)))?;
        return decode_png_archived_texture(png_bytes, texture_limit);
    }

    let path = find_file_case_insensitive(directory, archive_name)
        .unwrap_or_else(|| directory.join(archive_name));
    if path.is_file() {
        let file = std::fs::File::open(&path)
            .map_err(|error| format!("{archive_name}: open failed: {error}"))?;
        let mut bytes = Vec::new();
        file.take(archive_limit.checked_add(1).ok_or("invalid archive limit")?)
            .read_to_end(&mut bytes).map_err(|error| format!("{archive_name}: read failed: {error}"))?;
        if bytes.len() as u64 > archive_limit {
            return Err(format!("{archive_name}: archive exceeds size limit"));
        }
        let archive = ResourceArchive::parse(&bytes).map_err(|error| format!("{archive_name}: {error:?}"))?;
        return archive.load_texture_source(entry, texture_limit)
            .map_err(|error| format!("texture source: {error:?}"))?
            .ok_or_else(|| format!("texture entry missing: {}", String::from_utf8_lossy(entry)));
    }

    // Fallback for custom packs supplying loose `<archive_stem>/<entry>.png` files.
    let entry_str = std::str::from_utf8(entry).map_err(|_| "invalid entry name")?;
    let loose_png = format!("{entry_str}.png");
    if let Some(png_path) = crate::engine::custom_maps::find_relative_file_ci(
        directory,
        &[archive_stem, &loose_png],
    ) {
        let file = std::fs::File::open(&png_path)
            .map_err(|error| format!("{}: open failed: {error}", png_path.display()))?;
        let mut bytes = Vec::new();
        file.take(archive_limit.checked_add(1).ok_or("invalid archive limit")?)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("{}: read failed: {error}", png_path.display()))?;
        return decode_png_archived_texture(&bytes, texture_limit);
    }

    Err(format!("{archive_name}: open failed: not found"))
}

/// Load a simple `archive/entry` texture source from an ordered list of
/// `Textures/` directories (highest priority first).
pub fn load_named_texture_source_from_dirs(
    directories: &[std::path::PathBuf],
    name: &[u8],
    archive_limit: u64,
    texture_limit: usize,
) -> Result<ArchivedTexture, String> {
    let mut last_err = None;
    for dir in directories {
        match load_named_texture_source(dir, name, archive_limit, texture_limit) {
            Ok(tex) => return Ok(tex),
            Err(err) => last_err = Some(err),
        }
    }
    Err(last_err.unwrap_or_else(|| "no texture directories".to_string()))
}

/// Decode known indexed (0), RGB (2), and RGBA (3) archive payloads.
/// For indexed data, the optional shared palette is the archive's 1024-byte
/// `Palette` entry; flag bit 0 instead selects a palette embedded at the
/// payload offset. Other payload formats and renderer-side quantization,
/// color transforms, and upload are intentionally not implemented.
pub fn decode_archived_texture(bytes: &[u8], shared_palette: Option<&[u8]>)
    -> Result<ArchivedTexture, ResourceError>
{
    if bytes.len() < 108 { return Err(ResourceError::InvalidPayload); }
    let width = word(bytes, 0x20);
    let height = word(bytes, 0x24);
    if width == 0 || height == 0 { return Err(ResourceError::InvalidPayload); }
    let count = (width as usize).checked_mul(height as usize).ok_or(ResourceError::InvalidPayload)?;
    let start = word(bytes, 0x28) as usize;
    if start < 108 { return Err(ResourceError::InvalidPayload); }
    let format = word(bytes, 0x4c);
    let flags = word(bytes, 0x54);
    let mut pixels = Vec::new();
    let mut indexed = None;
    let mut compressed = None;
    if let Some(dxt) = DxtFormat::from_stx_flags(flags) {
        let mip_data = bytes.get(start..).ok_or(ResourceError::InvalidPayload)?.to_vec();
        pixels = decode_dxt_to_rgba(dxt, width, height, &mip_data)?;
        compressed = Some(CompressedTextureData {
            format: dxt,
            mip_data,
            no_mipmaps: (flags & 0xa) != 0,
        });
    } else {
        match format {
            0 => {
                let (palette, pixel_start) = if flags & 1 != 0 {
                    let end = start.checked_add(1024).ok_or(ResourceError::InvalidPayload)?;
                    (bytes.get(start..end).ok_or(ResourceError::InvalidPayload)?, end)
                } else {
                    (shared_palette.filter(|p| p.len() >= 1024).ok_or(ResourceError::MissingPalette)?, start)
                };
                let end = pixel_start.checked_add(count).ok_or(ResourceError::InvalidPayload)?;
                let indices = bytes.get(pixel_start..end).ok_or(ResourceError::InvalidPayload)?;
                pixels.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                for &index in indices {
                    let offset = index as usize * 4;
                    pixels.push(palette[offset..offset + 4].try_into().unwrap());
                }
                let mut retained_palette = [[0u8; 4]; 256];
                for (dst, src) in retained_palette.iter_mut().zip(palette.chunks_exact(4)) {
                    dst.copy_from_slice(src);
                }
                let mut retained_indices = Vec::new();
                retained_indices.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                retained_indices.extend_from_slice(indices);
                indexed = Some(IndexedTextureSource {
                    has_nonopaque_palette_entry: retained_palette.iter().any(|entry| entry[3] != 255),
                    palette: retained_palette,
                    indices: retained_indices,
                });
            }
            2 => {
                let len = count.checked_mul(3).ok_or(ResourceError::InvalidPayload)?;
                let end = start.checked_add(len).ok_or(ResourceError::InvalidPayload)?;
                let rgb = bytes.get(start..end).ok_or(ResourceError::InvalidPayload)?;
                pixels.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                for pixel in rgb.chunks_exact(3) { pixels.push([pixel[0], pixel[1], pixel[2], 255]); }
            }
            3 => {
                let len = count.checked_mul(4).ok_or(ResourceError::InvalidPayload)?;
                let end = start.checked_add(len).ok_or(ResourceError::InvalidPayload)?;
                let rgba = bytes.get(start..end).ok_or(ResourceError::InvalidPayload)?;
                pixels.try_reserve_exact(count).map_err(|_| ResourceError::InvalidPayload)?;
                for pixel in rgba.chunks_exact(4) { pixels.push(pixel.try_into().unwrap()); }
            }
            _ => return Err(ResourceError::UnsupportedTextureFormat(format)),
        }
    }
    Ok(ArchivedTexture { width, height, payload_format: format, pixels, indexed, compressed })
}

/// Software fallback decoder for pre-compressed DXT1/DXT3/DXT5 level-0 payloads
/// (matching `DecodeCompressedTextureViaDdsMemory` at `0x20059a10`).
pub fn decode_dxt_to_rgba(
    format: DxtFormat,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<Vec<[u8; 4]>, ResourceError> {
    if width == 0 || height == 0 {
        return Err(ResourceError::InvalidPayload);
    }
    let bw = (width as usize).div_ceil(4);
    let bh = (height as usize).div_ceil(4);
    let needed = bw
        .checked_mul(bh)
        .and_then(|n| n.checked_mul(format.block_bytes()))
        .ok_or(ResourceError::InvalidPayload)?;
    if data.len() < needed {
        return Err(ResourceError::InvalidPayload);
    }
    let w = width as usize;
    let h = height as usize;
    let mut out = vec![[0u8; 4]; w * h];
    let rgb565 = |c: u16| -> [u8; 3] {
        let r = (((c >> 11) & 0x1f) * 255 / 31) as u8;
        let g = (((c >> 5) & 0x3f) * 255 / 63) as u8;
        let b = ((c & 0x1f) * 255 / 31) as u8;
        [r, g, b]
    };
    for by in 0..bh {
        for bx in 0..bw {
            let block = &data[(by * bw + bx) * format.block_bytes()..];
            let color_block = match format {
                DxtFormat::Dxt1 => &block[0..8],
                DxtFormat::Dxt3 | DxtFormat::Dxt5 => &block[8..16],
            };
            let c0 = u16::from_le_bytes([color_block[0], color_block[1]]);
            let c1 = u16::from_le_bytes([color_block[2], color_block[3]]);
            let bits = u32::from_le_bytes([color_block[4], color_block[5], color_block[6], color_block[7]]);
            let p0 = rgb565(c0);
            let p1 = rgb565(c1);
            let colors: [[u8; 4]; 4] = if format != DxtFormat::Dxt1 || c0 > c1 {
                [
                    [p0[0], p0[1], p0[2], 255],
                    [p1[0], p1[1], p1[2], 255],
                    [
                        ((2 * p0[0] as u16 + p1[0] as u16) / 3) as u8,
                        ((2 * p0[1] as u16 + p1[1] as u16) / 3) as u8,
                        ((2 * p0[2] as u16 + p1[2] as u16) / 3) as u8,
                        255,
                    ],
                    [
                        ((p0[0] as u16 + 2 * p1[0] as u16) / 3) as u8,
                        ((p0[1] as u16 + 2 * p1[1] as u16) / 3) as u8,
                        ((p0[2] as u16 + 2 * p1[2] as u16) / 3) as u8,
                        255,
                    ],
                ]
            } else {
                [
                    [p0[0], p0[1], p0[2], 255],
                    [p1[0], p1[1], p1[2], 255],
                    [
                        ((p0[0] as u16 + p1[0] as u16) / 2) as u8,
                        ((p0[1] as u16 + p1[1] as u16) / 2) as u8,
                        ((p0[2] as u16 + p1[2] as u16) / 2) as u8,
                        255,
                    ],
                    [0, 0, 0, 0],
                ]
            };

            let dxt5_alphas = if format == DxtFormat::Dxt5 {
                let a0 = block[0] as u16;
                let a1 = block[1] as u16;
                let mut lut = [0u8; 8];
                lut[0] = a0 as u8;
                lut[1] = a1 as u8;
                if a0 > a1 {
                    for i in 1..=6 {
                        lut[i + 1] = (((7 - i as u16) * a0 + (i as u16) * a1) / 7) as u8;
                    }
                } else {
                    for i in 1..=4 {
                        lut[i + 1] = (((5 - i as u16) * a0 + (i as u16) * a1) / 5) as u8;
                    }
                    lut[6] = 0;
                    lut[7] = 255;
                }
                let mut alpha_bits = 0u64;
                for i in 0..6 {
                    alpha_bits |= u64::from(block[2 + i]) << (i * 8);
                }
                Some((lut, alpha_bits))
            } else {
                None
            };

            for py in 0..4 {
                let y = by * 4 + py;
                if y >= h {
                    continue;
                }
                for px in 0..4 {
                    let x = bx * 4 + px;
                    if x >= w {
                        continue;
                    }
                    let idx = py * 4 + px;
                    let mut rgba = colors[((bits >> (idx * 2)) & 3) as usize];
                    match format {
                        DxtFormat::Dxt1 => {}
                        DxtFormat::Dxt3 => {
                            let byte = block[idx >> 1];
                            let nibble = if (idx & 1) == 0 { byte & 0x0f } else { byte >> 4 };
                            rgba[3] = nibble * 17;
                        }
                        DxtFormat::Dxt5 => {
                            if let Some((lut, alpha_bits)) = dxt5_alphas {
                                let a_idx = ((alpha_bits >> (idx * 3)) & 7) as usize;
                                rgba[3] = lut[a_idx];
                            }
                        }
                    }
                    out[y * w + x] = rgba;
                }
            }
        }
    }
    Ok(out)
}

impl<'a> ResourceArchive<'a> {
    /// Decode one named texture source from this archive. This only handles
    /// payload formats supported by `decode_archived_texture`: it does not
    /// perform the original renderer's quantization, filtering or GL upload.
    /// The caller resolves the archive path; engine filesystem semantics are
    /// not modeled. `limit` bounds entry bytes and expanded RGBA bytes;
    /// indexed sources additionally retain one byte per pixel and a palette.
    pub fn load_texture_source(&self, name: &[u8], limit: usize)
        -> Result<Option<ArchivedTexture>, ResourceError>
    {
        let Some(payload) = self.read(name, limit)? else { return Ok(None); };
        if payload.len() < 108 { return Err(ResourceError::InvalidPayload); }
        let rgba_size = (word(&payload, 0x20) as usize)
            .checked_mul(word(&payload, 0x24) as usize)
            .and_then(|n| n.checked_mul(4)).ok_or(ResourceError::OutputLimit)?;
        if rgba_size > limit { return Err(ResourceError::OutputLimit); }
        let needs_shared_palette = word(&payload, 0x4c) == 0 && word(&payload, 0x54) & 1 == 0;
        let palette = if needs_shared_palette { self.read(b"Palette", limit)? } else { None };
        decode_archived_texture(&payload, palette.as_deref()).map(Some)
    }
}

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
                let rad = (-deg_per_sec * time).to_radians();
                let (s, c) = rad.sin_cos();
                let u = uv[0] - 0.5;
                let v = uv[1] - 0.5;
                uv[0] = u * c - v * s + 0.5;
                uv[1] = u * s + v * c + 0.5;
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

fn find_matching_paren(tokens: &[String], open_idx: usize) -> Option<usize> {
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

fn parse_deform_vertexes(tokens: &[String], start: usize) -> Option<(WaveDeformSpec, usize)> {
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

/// Orientation basis from `Orients.ses`, matching `RendOGL.dll` `OGLSpriteOrientBasis` (`0x34` bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientBasis {
    pub offset: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub billboard: bool,
}

impl Default for OrientBasis {
    fn default() -> Self {
        Self { offset: [0.0; 3], right: [0.0; 3], up: [0.0; 3], billboard: true }
    }
}

/// Parse the `Orients` system effector (`ORIENTS.ses`) into an indexable table.
pub fn parse_orient_table(tokens: &[String]) -> Vec<OrientBasis> {
    let mut table = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "orient" {
            let open = if tokens.get(i + 1).map(String::as_str) == Some("(") { i + 1 } else { i + 2 };
            let Some(end) = find_matching_paren(tokens, open) else { break; };
            let idx = if open == i + 2 {
                tokens[i + 1].parse::<usize>().unwrap_or(table.len())
            } else {
                table.len()
            };
            let body = &tokens[open + 1..end];
            let mut basis = OrientBasis::default();
            let mut j = 0;
            while j < body.len() {
                if matches!(body[j].as_str(), "x" | "y" | "origin")
                    && body.get(j + 1).map(String::as_str) == Some("(")
                    && let Some(v_end) = find_matching_paren(body, j + 1)
                {
                    let vals: Vec<f32> = body[j + 2..v_end].iter().filter_map(|s| s.parse().ok()).collect();
                    if vals.len() >= 3 {
                        match body[j].as_str() {
                            "x" => {
                                let len = (vals[0] * vals[0] + vals[1] * vals[1] + vals[2] * vals[2]).sqrt();
                                if len > 1e-6 {
                                    basis.right = [vals[0] / len, vals[1] / len, vals[2] / len];
                                    basis.billboard = false;
                                }
                            }
                            "y" => {
                                let len = (vals[0] * vals[0] + vals[1] * vals[1] + vals[2] * vals[2]).sqrt();
                                if len > 1e-6 {
                                    basis.up = [vals[0] / len, vals[1] / len, vals[2] / len];
                                }
                            }
                            "origin" => basis.offset = [vals[0], vals[1], vals[2]],
                            _ => {}
                        }
                    }
                    j = v_end + 1;
                } else {
                    j += 1;
                }
            }
            if table.len() <= idx {
                table.resize(idx + 1, OrientBasis::default());
            }
            table[idx] = basis;
            i = end + 1;
        } else {
            i += 1;
        }
    }
    if table.is_empty() {
        table.push(OrientBasis::default());
    }
    table
}

/// Parsed `ClientEffect 'PolyBlend'` or `ClientEffect 'AnimPolyBlend'` specification.
#[derive(Clone, Debug, PartialEq)]
pub struct PolyBlendSpec {
    pub is_anim: bool,
    pub width: f32,
    pub height: f32,
    pub is_beam: bool,
    pub orients: Vec<OrientBasis>,
    pub frames: Vec<Vec<u8>>,
    pub frame_seconds: f32,
    pub loop_anim: bool,
    pub blend_src: u32,
    pub blend_dst: u32,
    pub tint: [f32; 4],
    pub no_depth_test: bool,
    pub rgb_decay: Option<(f32, f32, f32)>,
    pub alpha_decay: Option<(f32, f32, f32)>,
    pub cur_flare: Option<String>,
}

/// Parse `ClientEffect 'PolyBlend'` / `'AnimPolyBlend'` effectors (`BurnSpriteN01`,
/// `Planet.ses`, `BlendPolys.ses`, `BlendAnims.ses`, etc.).
pub fn parse_poly_blend_spec(tokens: &[String], orient_table: &[OrientBasis]) -> Option<PolyBlendSpec> {
    parse_poly_blend_spec_inner(tokens, orient_table, true)
}

/// Like `parse_poly_blend_spec`, but accepts effectors without a `ClientEffect` block
/// (e.g. `Blood.ses`: `polyBloodExplode1..5`, `polyOilExplode1..5`, `BloodMark0..3`,
/// `OilMark0..3`, `markBloodFlow0`, `ScreenBlood0`, `BloodTrail0..1`).
pub fn parse_effector_sprite_spec(tokens: &[String], orient_table: &[OrientBasis]) -> Option<PolyBlendSpec> {
    parse_poly_blend_spec_inner(tokens, orient_table, false)
}

fn parse_poly_blend_spec_inner(
    tokens: &[String],
    orient_table: &[OrientBasis],
    require_client_effect: bool,
) -> Option<PolyBlendSpec> {
    let mut i = 0;
    let mut is_anim = false;
    let mut saw_ce = false;
    let mut width = 10.0f32;
    let mut height = 10.0f32;
    let mut is_beam = false;
    let mut orients = Vec::new();
    let mut rgb_decay = None;
    let mut alpha_decay = None;
    let mut cur_flare = None;

    let mut frames = Vec::new();
    let mut frame_seconds = 0.1f32;
    let mut loop_anim = true;
    let mut blend_src = 0x0302u32; // GL_SRC_ALPHA
    let mut blend_dst = 0x0303u32; // GL_ONE_MINUS_SRC_ALPHA
    let mut tint = [1.0f32; 4];
    let mut no_depth_test = false;
    let mut saw_layer = false;

    while i < tokens.len() {
        match tokens[i].as_str() {
            "shinemap" | "params" => {
                let end = find_matching_paren(tokens, i + 1)?;
                i = end + 1;
            }
            "curflare" => {
                if tokens.get(i + 1).map(String::as_str) == Some("=") {
                    cur_flare = tokens.get(i + 2).cloned();
                    i += 3;
                } else {
                    i += 1;
                }
            }
            "clienteffect" => {
                let kind = tokens.get(i + 1)?.as_str();
                if kind == "polyblend" {
                    is_anim = false;
                } else if kind == "animpolyblend" {
                    is_anim = true;
                } else {
                    return None;
                }
                saw_ce = true;
                let end = find_matching_paren(tokens, i + 2)?;
                let body = &tokens[i + 3..end];
                let mut j = 0;
                while j < body.len() {
                    match body[j].as_str() {
                        "scale" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            let v: f32 = body.get(j + 2)?.parse().ok()?;
                            width = v;
                            height = v;
                            j += 3;
                        }
                        "scalx" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            width = body.get(j + 2)?.parse().ok()?;
                            j += 3;
                        }
                        "scaly" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            height = body.get(j + 2)?.parse().ok()?;
                            j += 3;
                        }
                        "type" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            if body.get(j + 2)?.as_str() == "beam" {
                                is_beam = true;
                            }
                            j += 3;
                        }
                        "orients" => {
                            let o_end = find_matching_paren(body, j + 1)?;
                            for tok in &body[j + 2..o_end] {
                                if let Ok(idx) = tok.parse::<usize>() {
                                    orients.push(orient_table.get(idx).copied().unwrap_or_default());
                                }
                            }
                            j = o_end + 1;
                        }
                        "rgbstyle" | "alphastyle" if body.get(j + 1).map(String::as_str) == Some("decay") => {
                            let d_end = find_matching_paren(body, j + 2)?;
                            let vals: Vec<f32> = body[j + 3..d_end].iter().filter_map(|s| s.parse().ok()).collect();
                            if vals.len() >= 3 {
                                if body[j] == "rgbstyle" {
                                    rgb_decay = Some((vals[0], vals[1], vals[2]));
                                } else {
                                    alpha_decay = Some((vals[0], vals[1], vals[2]));
                                }
                            }
                            j = d_end + 1;
                        }
                        "trace" => j += 1,
                        _ => j += 1,
                    }
                }
                i = end + 1;
            }
            "layer" if !saw_layer => {
                saw_layer = true;
                let open = if tokens.get(i + 1).map(String::as_str) == Some("(") { i + 1 } else { i + 2 };
                let end = find_matching_paren(tokens, open)?;
                let body = &tokens[open + 1..end];
                let mut j = 0;
                while j < body.len() {
                    match body[j].as_str() {
                        "map" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            if let Some(name) = normalize_archive_texture_name(body.get(j + 2)?.as_bytes()) {
                                frames = vec![name];
                            }
                            j += 3;
                        }
                        "sequence" => {
                            let seq_end = find_matching_paren(body, j + 1)?;
                            let seq_body = &body[j + 2..seq_end];
                            let mut has_loop = false;
                            let mut k = 0;
                            while k < seq_body.len() {
                                if seq_body[k] == "maps" && seq_body.get(k + 1).map(String::as_str) == Some("=") {
                                    frames = expand_sequence_pattern(seq_body.get(k + 2)?)?;
                                    k += 3;
                                } else if seq_body[k] == "time" && seq_body.get(k + 1).map(String::as_str) == Some("=") {
                                    frame_seconds = seq_body.get(k + 2)?.parse().ok()?;
                                    k += 3;
                                } else if seq_body[k] == "loop" {
                                    has_loop = true;
                                    k += 1;
                                } else {
                                    k += 1;
                                }
                            }
                            loop_anim = has_loop;
                            j = seq_end + 1;
                        }
                        "blend" => {
                            let b = body.get(j + 1)?;
                            let parts: Vec<&str> = b.split_whitespace().collect();
                            match parts.as_slice() {
                                ["one", "one"] => { blend_src = 1; blend_dst = 1; }
                                ["src_alpha", "one"] => { blend_src = 0x0302; blend_dst = 1; }
                                ["src_alpha", "one_minus_src_alpha"] => { blend_src = 0x0302; blend_dst = 0x0303; }
                                ["one", "zero"] => { blend_src = 1; blend_dst = 0; }
                                _ => {}
                            }
                            j += 2;
                        }
                        "rgbgen" if body.get(j + 1).map(String::as_str) == Some("fixed") => {
                            let c_end = find_matching_paren(body, j + 2)?;
                            let vals: Vec<f32> = body[j + 3..c_end].iter().filter_map(|s| s.parse().ok()).collect();
                            if vals.len() >= 3 {
                                tint = [vals[0], vals[1], vals[2], vals.get(3).copied().unwrap_or(1.0)];
                            }
                            j = c_end + 1;
                        }
                        "alphagen" if body.get(j + 1).map(String::as_str) == Some("fixed") => {
                            if body.get(j + 2).map(String::as_str) == Some("(") {
                                let a_end = find_matching_paren(body, j + 2)?;
                                if let Some(a) = body[j + 3..a_end].first().and_then(|s| s.parse::<f32>().ok()) {
                                    tint[3] = a;
                                }
                                j = a_end + 1;
                            } else {
                                j += 1;
                            }
                        }
                        "nodepthtest" => {
                            no_depth_test = true;
                            j += 1;
                        }
                        _ => {
                            if body.get(j + 1).map(String::as_str) == Some("(")
                                && let Some(sub_end) = find_matching_paren(body, j + 1)
                            {
                                j = sub_end + 1;
                            } else if body.get(j + 1).map(String::as_str) == Some("=") {
                                j += 3;
                            } else {
                                j += 1;
                            }
                        }
                    }
                }
                i = end + 1;
            }
            _ => {
                if tokens.get(i + 1).map(String::as_str) == Some("(")
                    && let Some(end) = find_matching_paren(tokens, i + 1)
                {
                    i = end + 1;
                } else {
                    i += 1;
                }
            }
        }
    }

    if (require_client_effect && !saw_ce) || frames.is_empty() {
        return None;
    }
    if orients.is_empty() {
        orients.push(OrientBasis::default());
    }
    Some(PolyBlendSpec {
        is_anim,
        width,
        height,
        is_beam,
        orients,
        frames,
        frame_seconds,
        loop_anim,
        blend_src,
        blend_dst,
        tint,
        no_depth_test,
        rgb_decay,
        alpha_decay,
        cur_flare,
    })
}

/// One element of a `SunFlares` lens-flare chain (`RendOGL.dll` `OGLSystemFlareEntry`).
#[derive(Clone, Debug, PartialEq)]
pub struct SunFlareEntry {
    pub texture: Vec<u8>,
    pub location: f32,
    pub scale: f32,
    pub color: [f32; 4],
}

/// Named `SunFlares` configuration (`RendOGL.dll` `OGLSystemFlare`, e.g. `SunFlare01`).
#[derive(Clone, Debug, PartialEq)]
pub struct SunFlareSpec {
    pub name: String,
    pub entries: Vec<SunFlareEntry>,
}

/// Parse named color expressions like `Yellow*0.1`, `Red*0.25`, or space-separated floats.
pub fn parse_named_or_numeric_color(expr: &str) -> Option<[f32; 4]> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (base_part, scale) = if let Some((lhs, rhs)) = trimmed.split_once('*') {
        let s = rhs.trim().parse::<f32>().ok()?;
        (lhs.trim(), s)
    } else {
        (trimmed, 1.0)
    };
    let named = match base_part.to_ascii_lowercase().as_str() {
        "white" => Some([1.0, 1.0, 1.0, 1.0]),
        "black" => Some([0.0, 0.0, 0.0, 1.0]),
        "red" => Some([1.0, 0.0, 0.0, 1.0]),
        "green" => Some([0.0, 1.0, 0.0, 1.0]),
        "blue" => Some([0.0, 0.0, 1.0, 1.0]),
        "yellow" => Some([1.0, 1.0, 0.0, 1.0]),
        "cyan" => Some([0.0, 1.0, 1.0, 1.0]),
        "magenta" | "purple" => Some([1.0, 0.0, 1.0, 1.0]),
        "orange" => Some([1.0, 0.5, 0.0, 1.0]),
        _ => None,
    };
    if let Some([r, g, b, a]) = named {
        return Some([r * scale, g * scale, b * scale, a]);
    }
    let nums: Vec<f32> = trimmed
        .split_whitespace()
        .filter_map(|t| t.parse::<f32>().ok())
        .collect();
    if nums.len() >= 3 {
        Some([nums[0], nums[1], nums[2], nums.get(3).copied().unwrap_or(1.0)])
    } else {
        None
    }
}

/// Parse `SunFlares '<name>' ( Flare ( ... ) ... )` definitions from `Vicont/Planet.ses`.
pub fn parse_sun_flares(tokens: &[String]) -> Vec<SunFlareSpec> {
    let mut specs = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "sunflares" {
            let Some(name) = tokens.get(i + 1).cloned() else { break; };
            let Some(open) = (if tokens.get(i + 2).map(String::as_str) == Some("(") { Some(i + 2) } else { None }) else {
                i += 1;
                continue;
            };
            let Some(end) = find_matching_paren(tokens, open) else { break; };
            let body = &tokens[open + 1..end];
            let mut entries = Vec::new();
            let mut j = 0;
            while j < body.len() {
                if body[j] == "flare" && body.get(j + 1).map(String::as_str) == Some("(")
                    && let Some(f_end) = find_matching_paren(body, j + 1)
                {
                    let f_body = &body[j + 2..f_end];
                    let mut texture: Option<Vec<u8>> = None;
                    let mut location = 0.0f32;
                    let mut scale = 0.1f32;
                    let mut color = [1.0f32; 4];
                    let mut k = 0;
                    while k < f_body.len() {
                        match f_body[k].as_str() {
                            "name" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                texture = f_body.get(k + 2).and_then(|s| normalize_archive_texture_name(s.as_bytes()));
                                k += 3;
                            }
                            "location" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                if let Some(v) = f_body.get(k + 2).and_then(|s| s.parse::<f32>().ok()) {
                                    location = v;
                                }
                                k += 3;
                            }
                            "scale" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                if let Some(v) = f_body.get(k + 2).and_then(|s| s.parse::<f32>().ok()) {
                                    scale = v;
                                }
                                k += 3;
                            }
                            "color" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                if let Some(expr) = f_body.get(k + 2)
                                    && let Some(c) = parse_named_or_numeric_color(expr)
                                {
                                    color = c;
                                }
                                k += 3;
                            }
                            _ => k += 1,
                        }
                    }
                    if let Some(tex) = texture {
                        entries.push(SunFlareEntry { texture: tex, location, scale, color });
                    }
                    j = f_end + 1;
                } else {
                    j += 1;
                }
            }
            if !entries.is_empty() {
                specs.push(SunFlareSpec { name, entries });
            }
            i = end + 1;
        } else {
            i += 1;
        }
    }
    specs
}

/// Parsed `ClientEffect 'Tree'` specification (`Landa/Tree.ses`, `Vicont/Nature.ses`).
#[derive(Clone, Debug, PartialEq)]
pub struct TreeSpec {
    pub bark_texture: Option<Vec<u8>>,
    pub leaf_texture: Option<Vec<u8>>,
    pub leaf_size: [f32; 2],
    pub spread: [f32; 2],
    pub twist: [f32; 2],
    pub balance: [f32; 2],
    pub depth: [f32; 2],
    pub tree_depth: [f32; 2],
    pub scale: [f32; 2],
    pub branch_size: [f32; 2],
    pub fullness: [f32; 2],
    pub character: [f32; 2],
}

fn read_range_pair(body: &[String], j: &mut usize) -> Option<[f32; 2]> {
    let end = find_matching_paren(body, *j + 1)?;
    let vals: Vec<f32> = body[*j + 2..end].iter().filter_map(|s| s.parse().ok()).collect();
    *j = end + 1;
    let a = *vals.first()?;
    let b = vals.get(1).copied().unwrap_or(a);
    Some([a, b])
}

/// Parse `ClientEffect 'Tree'` effectors and resolve `EfBark` / `EfLeaves` textures.
pub fn parse_tree_spec(
    tokens: &[String],
    scripts: &crate::renderer::formats::effector::EffectorScriptIndex,
) -> Option<TreeSpec> {
    let ce_idx = tokens.iter().position(|t| t == "clienteffect")?;
    if tokens.get(ce_idx + 1).map(String::as_str) != Some("tree") {
        return None;
    }
    let end = find_matching_paren(tokens, ce_idx + 2)?;
    let body = &tokens[ce_idx + 3..end];
    let mut bark_ef: Option<String> = None;
    let mut leaf_ef: Option<String> = None;
    let mut spec = TreeSpec {
        bark_texture: None,
        leaf_texture: None,
        leaf_size: [2.0, 2.0],
        spread: [0.5, 0.5],
        twist: [45.0, 90.0],
        balance: [0.5, 0.5],
        depth: [0.2, 0.2],
        tree_depth: [10.0, 20.0],
        scale: [40.0, 40.0],
        branch_size: [0.1, 0.1],
        fullness: [0.5, 0.5],
        character: [4.0, 10.0],
    };
    let mut j = 0;
    while j < body.len() {
        match body[j].as_str() {
            "efbark" if body.get(j + 1).map(String::as_str) == Some("=") => {
                bark_ef = body.get(j + 2).cloned();
                j += 3;
            }
            "efleaves" if body.get(j + 1).map(String::as_str) == Some("=") => {
                leaf_ef = body.get(j + 2).cloned();
                j += 3;
            }
            "leafsize" => { if let Some(v) = read_range_pair(body, &mut j) { spec.leaf_size = v; } else { j += 1; } }
            "spread" => { if let Some(v) = read_range_pair(body, &mut j) { spec.spread = v; } else { j += 1; } }
            "twist" => { if let Some(v) = read_range_pair(body, &mut j) { spec.twist = v; } else { j += 1; } }
            "balance" => { if let Some(v) = read_range_pair(body, &mut j) { spec.balance = v; } else { j += 1; } }
            "depth" => { if let Some(v) = read_range_pair(body, &mut j) { spec.depth = v; } else { j += 1; } }
            "treedepth" => { if let Some(v) = read_range_pair(body, &mut j) { spec.tree_depth = v; } else { j += 1; } }
            "scale" => { if let Some(v) = read_range_pair(body, &mut j) { spec.scale = v; } else { j += 1; } }
            "branchsize" => { if let Some(v) = read_range_pair(body, &mut j) { spec.branch_size = v; } else { j += 1; } }
            "fullness" => { if let Some(v) = read_range_pair(body, &mut j) { spec.fullness = v; } else { j += 1; } }
            "character" => { if let Some(v) = read_range_pair(body, &mut j) { spec.character = v; } else { j += 1; } }
            _ => j += 1,
        }
    }
    let resolve_layer_map = |ef_name: Option<String>| -> Option<Vec<u8>> {
        let name = ef_name?;
        let ef_tokens = scripts.get(&name)?;
        ef_tokens
            .windows(3)
            .find(|w| w[0] == "map" && w[1] == "=")
            .and_then(|w| normalize_archive_texture_name(w[2].as_bytes()))
    };
    spec.bark_texture = resolve_layer_map(bark_ef);
    spec.leaf_texture = resolve_layer_map(leaf_ef);
    Some(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_wall_material_rejects_scripts_and_special_flags() {
        assert_eq!(direct_wall_texture_name(b"T00\\wall.tga", 0, false), Some(b"T00/wall".to_vec()));
        assert_eq!(direct_wall_texture_name(b"T00/wall", 4, false), None);
        assert_eq!(direct_wall_texture_name(b"T00/wall", 0, true), None);
        assert_eq!(direct_wall_texture_name(b"../wall", 0, false), None);
    }

    #[test]
    fn fallback_wall_skips_special_maps_and_preserves_coarse_blends() {
        let tokens = |blend: &str| ["map", "=", "$reflection", "map", "=", "T07\\glass.tga", "blend", blend]
            .into_iter().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(fallback_wall_script_texture(&tokens("SRC_ALPHA ONE_MINUS_SRC_ALPHA")),
            Some((b"T07/glass".to_vec(), FallbackWallBlend::Alpha(0.75))));
        assert_eq!(fallback_wall_script_texture(&tokens("ONE ONE")).unwrap().1, FallbackWallBlend::Additive);
        assert_eq!(fallback_wall_script_texture(&tokens("SRC_ALPHA ONE")).unwrap().1, FallbackWallBlend::AdditiveAlpha);
        assert_eq!(fallback_wall_script_texture(&["map".into(), "=".into(), "$reflection".into()]), None);
        assert_eq!(fallback_wall_script_texture(&["map".into(), "=".into(), "../bad".into()]), None);
    }

    #[test]
    fn sequence_frame_fallback_keeps_missing_slots_and_original_base() {
        let frames = [None, Some(11), None, Some(33)];
        assert_eq!(available_wall_sequence_frame(None, &frames, 0.0, 1.0), Some(11));
        assert_eq!(available_wall_sequence_frame(Some(7), &frames, 0.0, 1.0), Some(7));
        assert_eq!(available_wall_sequence_frame(Some(7), &frames, 1.0, 1.0), Some(11));
        assert_eq!(available_wall_sequence_frame(Some(7), &frames, 2.0, 1.0), Some(7));
        assert_eq!(available_wall_sequence_frame(None, &frames, 3.0, 1.0), Some(33));
        assert_eq!(available_wall_sequence_frame(None, &frames, 4.0, 1.0), Some(11));
        assert_eq!(available_wall_sequence_frame(None, &frames, f32::NAN, 1.0), Some(11));
        assert_eq!(available_wall_sequence_frame::<u32>(None, &[None], 0.0, 1.0), None);
    }

    #[test]
    fn invisible_clip_requires_exact_zero_alpha_script() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "ShineMap ( NoLightmap ) Params ( NoSpots ) Layer '0' ( Map = t00/clip Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' NoPortalBlend 'DST_COLOR ZERO' AlphaGen 'Fixed' ( 0 ) )";
        assert!(invisible_clip_wall_script(&tokens(script)));
        assert!(!invisible_clip_wall_script(&tokens(&script.replace("( 0 )", "( 0.1 )"))));
        assert!(!invisible_clip_wall_script(&tokens(&script.replace("t00/clip", "t00/wall"))));
        assert!(!invisible_clip_wall_script(&tokens(&script.replace("NoSpots", "NoSpots Portal"))));
    }

    #[test]
    fn translucent_glass_requires_unlit_fixed_alpha() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "ShineMap ( NoLightmap LFType = alpha LFPerPixel LFScale = 1 ) Layer '0' ( Map = t07/glas01c0 Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' ( 0.3 ) )";
        assert_eq!(translucent_glass_wall_script(&tokens(script)), Some((b"t07/glas01c0".to_vec(), 0.3)));
        assert!(translucent_glass_wall_script(&tokens(&script.replace("0.3", "nan"))).is_none());
        assert!(translucent_glass_wall_script(&tokens(&script.replace("0.3", "1.1"))).is_none());
        assert!(translucent_glass_wall_script(&tokens(&script.replace("SRC_ALPHA ONE_MINUS_SRC_ALPHA", "ONE ONE"))).is_none());
        assert!(translucent_glass_wall_script(&tokens(&script.replace("LFPerPixel", "LFPerPixel extra"))).is_none());
    }

    #[test]
    fn sequence_wall_preview_is_bounded_and_requires_lightmap() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "Params ( Material = glass ) Layer '0' ( Map = $lightmap ) Layer '1' ( Blend 'DST_COLOR ZERO' Sequence ( Maps = t14/tlpr01b#0_5 Time = 0.05 Loop ) )";
        assert_eq!(first_frame_wall_sequence(&tokens(script)), Some(WallScriptTexture {
            name: b"t14/tlpr01b0".to_vec(), use_lightmap: true,
        }));
        let (frames, duration) = wall_texture_sequence(&tokens(script)).unwrap();
        assert_eq!(frames.len(), 6);
        assert_eq!(frames[5], b"t14/tlpr01b5");
        assert_eq!(duration, 0.05);
        for bad in [
            script.replace("0_5", "5_0"),
            script.replace("0_5", "0_999"),
            script.replace("0.05", "nan"),
            script.replace(" Loop", ""),
            script.replace("$lightmap", "t00/wall"),
            script.replace("DST_COLOR ZERO", "ONE ONE"),
        ] {
            assert!(first_frame_wall_sequence(&tokens(&bad)).is_none());
        }
    }

    #[test]
    fn wall_sequence_clock_loops_and_rejects_bad_inputs() {
        assert_eq!(wall_sequence_frame(0.0, 0.25, 3), Some(0));
        assert_eq!(wall_sequence_frame(0.25, 0.25, 3), Some(1));
        assert_eq!(wall_sequence_frame(0.75, 0.25, 3), Some(0));
        // Animation02: f32 division would round the first quotient up to 39143.
        assert_eq!(wall_sequence_frame(1957.15, 0.05, 3), Some(1));
        assert_eq!(wall_sequence_frame(1957.30, 0.05, 3), Some(2));
        for (time, duration, count) in [(-1.0, 1.0, 3), (f32::NAN, 1.0, 3),
            (0.0, 0.0, 3), (0.0, f32::INFINITY, 3), (0.0, 1.0, 0)] {
            assert_eq!(wall_sequence_frame(time, duration, count), None);
        }
    }

    #[test]
    fn numbered_wall_sequence_supports_padding_and_suffix() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "Layer '0' ( Map = $lightmap ) Layer '1' ( Blend 'DST_COLOR ZERO' Sequence ( Maps = t14/frame##9_11_glow Time = 0.1 Loop ) )";
        let (frames, _) = wall_texture_sequence(&tokens(script)).unwrap();
        assert_eq!(frames, vec![b"t14/frame09_glow".to_vec(),
            b"t14/frame10_glow".to_vec(), b"t14/frame11_glow".to_vec()]);
        assert!(wall_texture_sequence(&tokens(&script.replace("##9_11", "##########9_11"))).is_none());
        assert!(wall_texture_sequence(&tokens(&script.replace("##9_11", "##9_11#"))).is_none());
    }

    #[test]
    fn additive_wall_sequence_requires_exact_observed_effect() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "ShineMap ( NoLightmap ) Params ( NoSpots ) Layer '0' ( Blend 'ONE ONE' Sequence ( Maps = t14/arow01a#0_3 Time = 0.1 Loop ) )";
        let (frames, seconds) = additive_wall_sequence(&tokens(script)).unwrap();
        assert_eq!(frames, (0..4).map(|i| format!("t14/arow01a{i}").into_bytes()).collect::<Vec<_>>());
        assert_eq!(seconds, 0.1);
        let fire_script = "ShineMap ( NoLightmap ) Params ( NoSpots Material = HotLava Cull = TwoSided ) Layer '0' ( Sequence ( Maps = FIRE/FIRE1_#1_5 Time = 0.1 Loop ) Blend 'ONE ONE' )";
        let (fire_frames, fire_secs) = additive_wall_sequence(&tokens(fire_script)).unwrap();
        assert_eq!(fire_frames.len(), 5);
        assert_eq!(fire_frames[0], b"fire/fire1_1");
        assert!((fire_secs - 0.1).abs() < 1e-6);
        for bad in [script.replace("ONE ONE", "SRC_ALPHA ONE"), script.replace("NoSpots", "NoSpots Cull = none"),
            script.replace(" Loop", ""), script.replace("NoLightmap", "")] {
            assert!(additive_wall_sequence(&tokens(&bad)).is_none());
        }
    }

    #[test]
    fn shipped_jump_arrow_sequence_when_available() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.is_dir() { return; }
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
        let (frames, _) = additive_wall_sequence(scripts.get("JumpArowN01").unwrap()).unwrap();
        assert_eq!(frames.len(), 4);
        for frame in frames {
            let mut disk_name = b"T14/".to_vec();
            disk_name.extend_from_slice(&frame[4..]);
            let source = load_named_texture_source(&data.join("Textures"), &disk_name,
                32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
            assert!(source.width > 0 && source.height > 0);
        }
    }

    #[test]
    fn additive_portal_sequence_is_bounded() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "ShineMap ( NoLightmap LFType = color LFScale = 2 ) Params ( Sort = 9 NoSpots ) Layer '0' ( Sequence ( Maps = t98/lasr03g#0_6 Time = 0.05 Loop ) Blend 'ONE ONE' NoPortalBlend 'DST_COLOR ZERO' )";
        let (frames, seconds) = additive_wall_sequence(&tokens(script)).unwrap();
        assert_eq!(frames.len(), 7);
        assert_eq!(seconds, 0.05);
        for bad in [script.replace("DST_COLOR ZERO", "ONE ZERO"),
            script.replace("Sort = 9", "Sort = water"),
            script.replace("LFScale = 2", "LFScale = 3"),
            script.replace("NoSpots", "NoSpots Portal")] {
            assert!(additive_wall_sequence(&tokens(&bad)).is_none());
        }
    }

    #[test]
    fn shipped_lighting_sequence_when_available() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.is_dir() { return; }
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
        let (frames, _) = additive_wall_sequence(scripts.get("LightingN17").unwrap()).unwrap();
        assert_eq!(frames.len(), 7);
        for frame in frames {
            let mut disk_name = b"T98/".to_vec();
            disk_name.extend_from_slice(&frame[4..]);
            let source = load_named_texture_source(&data.join("Textures"), &disk_name,
                32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
            assert!(source.width > 0 && source.height > 0);
        }
    }

    #[test]
    fn additive_environment_preview_is_limited_to_observed_effect() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "ShineMap ( NoLightmap ) Params ( NoSpots ) Layer '0' ( Map = t00/black ) Layer '1' ( Map = t98/lasr01gh Blend 'ONE ONE' TexGen = Environment TexCoordMod ( Turbulence ( Const = 0 Scale = 0.45 Start = 0 Freq = 0.1 ) ) )";
        let (base, overlay) = environment_wall_script(&tokens(script)).unwrap();
        assert_eq!(base.name, b"t00/black");
        assert!(!base.use_lightmap);
        assert_eq!(overlay.name, b"t98/lasr01gh");
        assert!(overlay.additive);
        assert!(overlay.lighting_n04_turbulence);
        for bad in [script.replace("ONE ONE", "SRC_ALPHA ONE"),
            script.replace("0.45", "0.5"), script.replace("NoSpots", "NoSpots Portal"),
            script.replace("lasr01gh", "other")] {
            assert!(environment_wall_script(&tokens(&bad)).is_none());
        }
    }

    #[test]
    fn shipped_additive_environment_textures_when_available() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.is_dir() { return; }
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
        let (base, overlay) = environment_wall_script(scripts.get("LightingN04").unwrap()).unwrap();
        assert!(overlay.additive);
        assert!(overlay.lighting_n04_turbulence);
        for name in [&base.name, &overlay.name] {
            let mut disk_name = name.clone();
            disk_name[..3].make_ascii_uppercase();
            let source = load_named_texture_source(&data.join("Textures"), &disk_name,
                32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
            assert!(source.width > 0 && source.height > 0);
        }
    }

    #[test]
    fn sequence_wall_environment_preserves_overlay_and_rejects_extra_effects() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "Params ( Material = metal ) Layer '0' ( Map = $lightmap ) Layer '1' ( Sequence ( Maps = scifi/stab#1_6 Time = 0.3 Loop ) Blend 'DST_COLOR ZERO' ) Layer '2' ( Map = env/chrome TexGen = Environment Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' ( 0.1 ) TcMod ( Scale ( UScale = .7 VScale = 1.2 ) ) )";
        let (base, overlay) = first_frame_environment_wall_sequence(&tokens(script)).unwrap();
        assert_eq!(base.name, b"scifi/stab1");
        assert_eq!(overlay, EnvironmentWallOverlay { name: b"env/chrome".to_vec(), alpha: 0.1, scale: [0.7, 1.2], additive: false, lighting_n04_turbulence: false });
        assert!(first_frame_environment_wall_sequence(&tokens(&script.replace("0.3", "0"))).is_none());
        assert!(first_frame_environment_wall_sequence(&tokens(&script.replace("Environment", "SphereMap"))).is_none());
        assert!(first_frame_environment_wall_sequence(&tokens(&script.replace("Loop", "Loop Random = 1"))).is_none());
    }

    #[test]
    fn shipped_monitor_sequence_overlay_when_available() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.join("Effectors").is_dir() || !data.join("Textures/scifi.stx").is_file() { return; }
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
        let (base, overlay) = first_frame_environment_wall_sequence(scripts.get("tablo1").unwrap()).unwrap();
        assert_eq!(base.name, b"scifi/stab1");
        assert_eq!(overlay.name, b"env/chrome");
        let source = load_named_texture_source(&data.join("Textures"), b"scifi/stab1",
            32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
        assert!(source.width > 0 && source.height > 0);
    }

    #[test]
    fn simple_script_accepts_only_one_static_map() {
        let tokens = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall )")), Some(b"T00/wall".to_vec()));
        assert_eq!(simple_wall_script_texture(&tokens("layer x ( map = T00/wall )")), Some(b"T00/wall".to_vec()));
        assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall blend add )")), None);
        assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall ) layer ( map = T00/x )")), None);
        assert_eq!(simple_wall_script_texture(&tokens("layer ( map = $whiteimage )")), None);
        assert_eq!(simple_wall_script_texture(&tokens("params ( cull = back sort = opaque nospots ) layer 0 ( map = T00/wall texgen = texture rgbgen = identity )")), Some(b"T00/wall".to_vec()));
        assert_eq!(simple_wall_script_texture(&tokens("params ( sort = water ) layer ( map = T00/wall )")), None);
        assert_eq!(simple_wall_script_texture(&tokens("params ( polygonoffset ) layer ( map = T00/wall )")), None);
        assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall map = T00/x )")), None);
        assert_eq!(simple_wall_script_texture(&tokens("layer ( map = T00/wall texgen = environment )")), None);
    }

    #[test]
    fn wall_script_lookup_parses_case_and_quoted_names() {
        let mut scripts = crate::renderer::formats::effector::EffectorScriptIndex::default();
        scripts.add_script_bytes(b".Effector 'WallName' ( Params ( Cull = Back Sort = Opaque ) Layer '0' ( Map = T00/Wall.TGA TexGen = Texture ) )").unwrap();
        let body = scripts.get("WALLNAME").unwrap();
        assert_eq!(simple_wall_script_texture(body), Some(b"t00/wall".to_vec()));
        assert!(scripts.get("missing").is_none());
    }

    #[test]
    fn wall_script_handles_lightmap_multiply_and_unlit() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let lit = tokens("Params ( Material = metal ) Layer '0' ( Map = $lightmap ) Layer '1' ( Map = tech_2/t2_2f4z Blend 'DST_COLOR ZERO' )");
        assert_eq!(wall_script_texture(&lit), Some(WallScriptTexture { name: b"tech_2/t2_2f4z".to_vec(), use_lightmap: true }));
        let unlit = tokens("ShineMap ( NoLightmap ) Params ( Material = mud ) Layer '0' ( Map = t00/clgauge )");
        assert_eq!(wall_script_texture(&unlit), Some(WallScriptTexture { name: b"t00/clgauge".to_vec(), use_lightmap: false }));
        let wrong_blend = tokens("Layer ( Map = $lightmap ) Layer ( Map = t00/x Blend 'ONE ONE' )");
        assert_eq!(wall_script_texture(&wrong_blend), None);
        let conflict = tokens("Layer ( Map = $lightmap ) ShineMap ( NoLightmap ) Layer ( Map = t00/x Blend 'DST_COLOR ZERO' )");
        assert_eq!(wall_script_texture(&conflict), None);
        let combined = tokens("Params ( Material = metal NoSpots NoDetail Cull = Back Sort = Opaque ) Layer ( Map = $lightmap ) Layer ( Map = t09/lite09v3 Blend 'DST_COLOR ZERO' )");
        assert_eq!(wall_script_texture(&combined), Some(WallScriptTexture { name: b"t09/lite09v3".to_vec(), use_lightmap: true }));
        let unsupported = tokens("Params ( Material = metal Sort = water ) Layer ( Map = $lightmap ) Layer ( Map = t00/x Blend 'DST_COLOR ZERO' )");
        assert_eq!(wall_script_texture(&unsupported), None);
        let extra_layer = tokens("Params ( Material = metal NoDetail ) Layer ( Map = $lightmap ) Layer ( Map = t00/x Blend 'DST_COLOR ZERO' ) Layer ( Map = env/chrome TexGen = Environment )");
        assert_eq!(wall_script_texture(&extra_layer), None);
    }

    #[test]
    fn environment_wall_script_accepts_bounded_overlay() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "Params ( Material = metal NoDetail ) Layer '0' ( Map = $lightmap ) Layer '1' ( Map = t01/crat03c3 Blend 'DST_COLOR ZERO' ) Layer '2' ( Map = env/chrome TexGen = Environment Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' ( 0.1 ) TcMod ( Scale ( UScale = .5 VScale = .7 ) ) )";
        let (base, overlay) = environment_wall_script(&tokens(script)).unwrap();
        assert_eq!(base.name, b"t01/crat03c3");
        assert_eq!(overlay, EnvironmentWallOverlay { name: b"env/chrome".to_vec(), alpha: 0.1, scale: [0.5, 0.7], additive: false, lighting_n04_turbulence: false });
        assert!(environment_wall_script(&tokens(&script.replace("0.1", "nan"))).is_none());
        assert!(environment_wall_script(&tokens(&script.replace("SRC_ALPHA ONE_MINUS_SRC_ALPHA", "ONE ONE"))).is_none());
        assert!(environment_wall_script(&tokens(&script.replace("Environment", "SphereMap"))).is_none());
    }

    #[test]
    fn cutout_wall_script_requires_mask_and_equal_depth_lightmap() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "ShineMap ( TransHole LMRes = 16 LFType = alpha LFPerPixel ) Params ( Material = metal Cull = none NoSpots NoMipmaps ) Layer '0' ( Map = t12/hole02n5 Blend 'ONE ZERO' AlphaFunc = GE128 DepthMask RGBGen = Identity ) Layer '1' ( Map = $lightmap RGBGen = Identity Blend 'DST_COLOR ZERO' DepthFunc = Equal )";
        assert_eq!(cutout_wall_script(&tokens(script)), Some(WallScriptTexture { name: b"t12/hole02n5".to_vec(), use_lightmap: true }));
        assert!(cutout_wall_script(&tokens(&script.replace("GE128", "LT128"))).is_none());
        assert!(cutout_wall_script(&tokens(&script.replace("DepthFunc = Equal", "DepthFunc = LEqual"))).is_none());
        assert!(cutout_wall_script(&tokens(&script.replace("NoSpots", "Sort = Water"))).is_none());
        let portal = script.replace("LMRes = 16", "LMRes = 64").replace("t12/hole02n5", "t12/empty");
        assert_eq!(cutout_wall_script(&tokens(&portal)), Some(WallScriptTexture { name: b"t12/empty".to_vec(), use_lightmap: true }));
        assert!(cutout_wall_script(&tokens(&script.replace("LMRes = 16", "LMRes = 32"))).is_none());
        let waving = script.replace("NoSpots", "NoSpots TessSize = 32 DeformVertexes 'Wave' ( Div = 150 DeformGen ( Type = Sin Amp = 1 ) )");
        assert_eq!(cutout_wall_script(&tokens(&waving)), cutout_wall_script(&tokens(script)));
        assert!(wall_effect_spec(&tokens(&waving)).unwrap().wave_deform.is_some());
        assert!(cutout_wall_script(&tokens(&waving.replace("GE128", "LT128"))).is_none());
    }

    #[test]
    fn shipped_portal_cutout_when_available() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.join("Effectors").is_dir() || !data.join("Textures/T12.stx").is_file() { return; }
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
        let material = cutout_wall_script(scripts.get("T00/PORTAL").unwrap()).unwrap();
        assert_eq!(material.name, b"t12/empty");
        let source = load_named_texture_source(&data.join("Textures"), b"T12/empty",
            32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
        assert!(source.width > 0 && source.height > 0);
        assert!(source.pixels.iter().all(|pixel| pixel[3] < 128));
    }

    #[test]
    fn shipped_teleporter_sequence_first_frame_when_available() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        if !data.join("Effectors").is_dir() || !data.join("Textures/T14.stx").is_file() { return; }
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
        let material = first_frame_wall_sequence(scripts.get("TeleDownN02").unwrap()).unwrap();
        assert_eq!(material.name, b"t14/tlpr01b0");
        let (frames, _) = wall_texture_sequence(scripts.get("TeleDownN02").unwrap()).unwrap();
        for frame in frames {
            // Windows resolves archive names case-insensitively; use the actual
            // spelling of the extracted archive for this portable check.
            let mut disk_name = b"T14/".to_vec();
            disk_name.extend_from_slice(&frame[4..]);
            let source = load_named_texture_source(&data.join("Textures"), &disk_name,
                32 * 1024 * 1024, 32 * 1024 * 1024).unwrap();
            assert!(source.width > 0 && source.height > 0);
        }
    }

    #[test]
    fn flare_wall_fallback_keeps_only_supported_wall_layers() {
        let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
        let script = "ShineMap ( SurfLight = 100 ) Params ( ) Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 ) Layer '0' ( Map = $lightmap ) Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )";
        assert_eq!(flare_wall_script_base(&tokens(script)), Some(WallScriptTexture {
            name: b"probe/light_001".to_vec(), use_lightmap: true,
        }));
        assert!(flare_wall_script_base(&tokens(&script.replace("ColorScale = 1", "ColorScale = 1 Offset = 4"))).is_none());
        assert!(flare_wall_script_base(&tokens(&script.replace("SurfLight = 100", "TransHole"))).is_none());
        assert!(flare_wall_script_base(&tokens(&script.replace("DST_COLOR ZERO", "ONE ONE"))).is_none());
        assert!(flare_wall_script_base(&tokens(&script.replace(".2 .2 1 1", "nan .2 1 1"))).is_none());
    }

    #[test]
    fn lightmap_preview_is_default_on() {
        assert!(lightmap_preview_enabled(None));
        assert!(lightmap_preview_enabled(Some(std::ffi::OsStr::new("1"))));
        assert!(lightmap_preview_enabled(Some(std::ffi::OsStr::new("unexpected"))));
        assert!(!lightmap_preview_enabled(Some(std::ffi::OsStr::new("0"))));
    }

    #[test]
    fn named_texture_loader_rejects_bad_names_and_missing_files() {
        let directory = std::env::temp_dir();
        for name in [&b"../iface"[..], b"Interface/iface..png", b"Interface/other/path",
            b"Interface/:bad", b"Interface/\xff"] {
            assert!(load_named_texture_source(&directory, name, 1024, 1024).is_err());
        }
        assert!(load_named_texture_source(&directory, b"unlikely_shine_archive/iface", 1024, 1024).is_err());
        assert!(load_named_texture_source(&directory, b"Interface/iface", u64::MAX, 1024).is_err());
    }

    #[test]
    fn interface_texture_when_supplied() {
        let Some(directory) = std::env::var_os("SHINE_TEST_TEXTURE_DIRECTORY") else { return; };
        // Use the on-disk spelling so this optional test also runs on Unix,
        // whose filesystem is case-sensitive unlike the game's Windows path.
        let texture = load_named_texture_source(std::path::Path::new(&directory),
            b"interface/iface", 32 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
        assert_eq!((texture.width, texture.height), (256, 256));
        assert_eq!(texture.pixels.len(), 256 * 256);
        assert!(texture.indexed.is_none());
        assert!(load_named_texture_source(std::path::Path::new(&directory),
            b"interface/iface", 32 * 1024 * 1024, 100).is_err());
        let crosshair = load_named_texture_source(std::path::Path::new(&directory),
            b"crosshairs/outer_ring32_1.tga", 32 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
        assert_eq!((crosshair.width, crosshair.height, crosshair.payload_format), (32, 32, 2));
    }

    #[test]
    fn normalizes_archive_texture_suffix_and_separators() {
        assert_eq!(normalize_archive_texture_name(b"crosshairs\\outer_ring32_1.tga"),
            Some(b"crosshairs/outer_ring32_1".to_vec()));
        assert_eq!(normalize_archive_texture_name(b"crosshairs/outer_ring32_1"),
            normalize_archive_texture_name(b"crosshairs/outer_ring32_1.TGA"));
        for bad in [&b"../x"[..], b"a/b.", b"a/b..tga", b"a.stx/b", b"a/b.tga/x", b"a/b/\0"] {
            assert_eq!(normalize_archive_texture_name(bad), None);
        }
    }

    #[test]
    fn startup_names_split_without_guessing_complex_paths() {
        assert_eq!(split_startup_texture_name(b"T00/white"), Some((b"T00.stx".to_vec(), &b"white"[..])));
        assert_eq!(split_startup_texture_name(b"Lens\\dot_r"), Some((b"Lens.stx".to_vec(), &b"dot_r"[..])));
        for invalid in [&b""[..], b"T00", b"/white", b"T00/", b"a/b/c",
            b"a\\b/c", b"a.stx/b", b"a/b.png", b"a/\0b"] {
            assert_eq!(split_startup_texture_name(invalid), None);
        }
        assert!(split_startup_texture_name(&[vec![b'a'; 59], b"/".to_vec(), vec![b'b'; 63]].concat()).is_some());
        assert!(split_startup_texture_name(&[vec![b'a'; 60], b"/b".to_vec()].concat()).is_none());
        assert!(split_startup_texture_name(&[b"a/".to_vec(), vec![b'b'; 64]].concat()).is_none());
    }

    fn archive() -> Vec<u8> {
        let mut bytes = vec![0u8; 20 + 88 + 3];
        bytes[..4].copy_from_slice(b"SPCK");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&1u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&20i32.to_le_bytes());
        bytes[20..25].copy_from_slice(b"WHITE");
        bytes[84..88].copy_from_slice(&3u32.to_le_bytes());
        bytes[88..92].copy_from_slice(&108u32.to_le_bytes());
        bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
        bytes[108..].copy_from_slice(b"abc");
        bytes
    }

    #[test]
    fn reads_entries_and_rejects_malformed_archives() {
        let mut bytes = archive();
        let parsed = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(parsed.read_uncompressed(b"white"), Ok(Some(&b"abc"[..])));
        assert_eq!(parsed.read_uncompressed(b"missing"), Ok(None));
        bytes[104..108].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(ResourceArchive::parse(&bytes).unwrap().read_uncompressed(b"WHITE"),
            Err(ResourceError::UnsupportedCompression(2)));
        bytes[92..96].copy_from_slice(&20i32.to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
        bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
        bytes[88..92].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidPayload)));
        assert!(matches!(ResourceArchive::parse(&bytes[..30]), Err(ResourceError::InvalidDirectory)));
    }

    #[test]
    fn validates_linked_directory_and_returns_first_matching_name() {
        let mut bytes = vec![0u8; 20 + 88 * 2 + 2];
        bytes[..4].copy_from_slice(b"SPCK");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&2i32.to_le_bytes());
        bytes[16..20].copy_from_slice(&20i32.to_le_bytes());
        for (start, name, payload, next) in [
            (20usize, &b"Name"[..], 196u32, 108i32),
            (108usize, &b"NAME"[..], 197u32, -1i32),
        ] {
            bytes[start..start + name.len()].copy_from_slice(name);
            bytes[start + 64..start + 68].copy_from_slice(&1u32.to_le_bytes());
            bytes[start + 68..start + 72].copy_from_slice(&payload.to_le_bytes());
            bytes[start + 72..start + 76].copy_from_slice(&next.to_le_bytes());
        }
        bytes[196..].copy_from_slice(b"ab");
        let parsed = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(parsed.read_uncompressed(b"name"), Ok(Some(&b"a"[..])));
        bytes[180..184].copy_from_slice(&20i32.to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
        bytes[92..96].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(matches!(ResourceArchive::parse(&bytes), Err(ResourceError::InvalidDirectory)));
    }

    #[test]
    fn real_common_archive_when_supplied() {
        let Some(path) = std::env::var_os("SHINE_TEST_COMMON_STX") else { return; };
        let bytes = std::fs::read(path).unwrap();
        let archive = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(archive.entries().len(), 3);
        assert_eq!(archive.read_uncompressed(b"palette").unwrap().unwrap().len(), 1024);
        assert_eq!(archive.read_uncompressed(b"white").unwrap().unwrap().len(), 4204);
        assert_eq!(archive.read_uncompressed(b"notext").unwrap().unwrap().len(), 12396);
        let palette = archive.read_uncompressed(b"Palette").unwrap().unwrap();
        let white = decode_archived_texture(archive.read_uncompressed(b"WHITE").unwrap().unwrap(), Some(palette)).unwrap();
        assert_eq!((white.width, white.height), (64, 64));
        assert!(white.pixels.iter().all(|pixel| *pixel == [255, 255, 255, 255]));
        let notext = decode_archived_texture(archive.read_uncompressed(b"NOTEXT").unwrap().unwrap(), None).unwrap();
        assert_eq!((notext.width, notext.height), (64, 64));
        assert_eq!(notext.pixels[0], [255, 0, 0, 255]);
    }

    #[test]
    fn decodes_indexed_rgb_and_rgba_payloads_with_checked_bounds() {
        let mut data = vec![0u8; 108 + 1024 + 2];
        data[0x20..0x24].copy_from_slice(&2u32.to_le_bytes());
        data[0x24..0x28].copy_from_slice(&1u32.to_le_bytes());
        data[0x28..0x2c].copy_from_slice(&108u32.to_le_bytes());
        data[0x54..0x58].copy_from_slice(&1u32.to_le_bytes());
        data[108 + 4..108 + 8].copy_from_slice(&[1, 2, 3, 4]);
        data[108 + 1024..].copy_from_slice(&[1, 0]);
        let decoded = decode_archived_texture(&data, None).unwrap();
        assert_eq!(decoded.pixels, [[1, 2, 3, 4], [0, 0, 0, 0]]);
        let indexed = decoded.indexed.unwrap();
        assert_eq!(indexed.indices, [1, 0]);
        assert_eq!(indexed.palette[1], [1, 2, 3, 4]);
        assert!(indexed.has_nonopaque_palette_entry);
        for alpha in data[108..108 + 1024].iter_mut().skip(3).step_by(4) { *alpha = 255; }
        assert!(!decode_archived_texture(&data, None).unwrap().indexed.unwrap().has_nonopaque_palette_entry);
        data[108 + 200 * 4 + 3] = 0;
        assert!(decode_archived_texture(&data, None).unwrap().indexed.unwrap().has_nonopaque_palette_entry);
        assert_eq!(decode_archived_texture(&data[..data.len() - 1], None), Err(ResourceError::InvalidPayload));
        data[0x54..0x58].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(decode_archived_texture(&data, None), Err(ResourceError::MissingPalette));
        data[0x4c..0x50].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(decode_archived_texture(&data, None).unwrap().pixels,
            [[0, 0, 0, 255], [255, 1, 2, 255]]);
        data[0x4c..0x50].copy_from_slice(&3u32.to_le_bytes());
        assert_eq!(decode_archived_texture(&data, None).unwrap().pixels,
            [[0, 0, 0, 255], [1, 2, 3, 255]]);
        assert_eq!(decode_archived_texture(&data[..115], None), Err(ResourceError::InvalidPayload));
        data[0x4c..0x50].copy_from_slice(&4u32.to_le_bytes());
        assert_eq!(decode_archived_texture(&data, None), Err(ResourceError::UnsupportedTextureFormat(4)));
    }

    #[test]
    fn lzss_literals_overlap_and_invalid_streams() {
        assert_eq!(decode_lzss(&[0x01, b'A', 0xee, 0xf0], 4, 4), Ok(b"AAAA".to_vec()));
        assert_eq!(decode_lzss(&[0x00, 0, 0], 3, 3), Ok(b"   ".to_vec()));
        assert_eq!(decode_lzss(&[0xff, 0xff], 1, 1), Ok(vec![0xff]));
        assert_eq!(decode_lzss(&[0, 0xee, 0xf0], 3, 3), Err(ResourceError::UninitializedDictionary));
        assert_eq!(decode_lzss(&[0, 0], 3, 3), Err(ResourceError::InvalidCompressedData));
        assert_eq!(decode_lzss(&[1, 42], 0, 2), Err(ResourceError::InvalidCompressedData));
        assert_eq!(decode_lzss(&[1, 42], 1, 0), Err(ResourceError::OutputLimit));
    }

    #[test]
    fn archive_reads_compressed_entries_with_size_limit() {
        let mut bytes = archive();
        bytes.truncate(108);
        bytes.extend_from_slice(&4u32.to_le_bytes());
        bytes.extend_from_slice(&[0x01, b'A', 0xee, 0xf0]);
        bytes[84..88].copy_from_slice(&8u32.to_le_bytes());
        bytes[104..108].copy_from_slice(&2u32.to_le_bytes());
        let archive = ResourceArchive::parse(&bytes).unwrap();
        assert_eq!(archive.read(b"white", 4), Ok(Some(b"AAAA".to_vec())));
        assert_eq!(archive.read(b"white", 3), Err(ResourceError::OutputLimit));
        assert_eq!(archive.read(b"missing", 4), Ok(None));
    }

    #[test]
    fn shipped_default_texture_sources_when_supplied() {
        let Some(dir) = std::env::var_os("SHINE_TEST_TEXTURE_DIRECTORY") else { return; };
        let dir = std::path::Path::new(&dir);
        let startup = load_startup_texture_sources(dir).unwrap();
        assert_eq!((startup.notex.width, startup.white.width, startup.dot_r.width), (64, 64, 64));
        assert!(load_startup_texture_sources(&dir.join("__shine_missing_directory__")).is_err());
        let t00_bytes = std::fs::read(dir.join("T00.stx")).unwrap();
        let t00 = ResourceArchive::parse(&t00_bytes).unwrap();
        let (archive, entry) = split_startup_texture_name(b"T00/white").unwrap();
        assert_eq!(archive, b"T00.stx");
        let white = t00.load_texture_source(entry, 1024 * 1024).unwrap().unwrap();
        assert_eq!((white.width, white.height), (64, 64));
        assert!(white.pixels.iter().all(|pixel| *pixel == [255, 255, 255, 255]));
        assert!(white.indexed.as_ref().unwrap().indices.iter().all(|&index| index == 2));
        // A later duplicate WHITE exists in this archive; engine lookup and
        // this reader both select the first matching entry.
        assert_eq!(t00.entries().iter().filter(|e| e.name.eq_ignore_ascii_case(b"WHITE")).count(), 2);
        let (archive, entry) = split_startup_texture_name(b"T00/notex").unwrap();
        assert_eq!(archive, b"T00.stx");
        let notex = t00.load_texture_source(entry, 1024 * 1024).unwrap().unwrap();
        assert_eq!((notex.width, notex.height, notex.pixels[0]), (64, 64, [255, 0, 0, 255]));
        let lens_bytes = std::fs::read(dir.join("Lens.stx")).unwrap();
        let lens = ResourceArchive::parse(&lens_bytes).unwrap();
        let (archive, entry) = split_startup_texture_name(b"Lens/dot_r").unwrap();
        assert_eq!(archive, b"Lens.stx");
        let dot = lens.load_texture_source(entry, 1024 * 1024).unwrap().unwrap();
        assert_eq!((dot.width, dot.height), (64, 64));
        assert_eq!(dot.pixels.len(), 4096);
        assert_eq!(lens.load_texture_source(b"dot_r", 4096), Err(ResourceError::OutputLimit));
        assert_eq!(lens.load_texture_source(b"missing", 1024 * 1024), Ok(None));
        let t01_bytes = std::fs::read(dir.join("t01.stx")).unwrap();
        let t01 = ResourceArchive::parse(&t01_bytes).unwrap();
        let rgba = t01.load_texture_source(b"METL01N2", 1024 * 1024).unwrap().unwrap();
        assert_eq!((rgba.width, rgba.height, rgba.pixels.len()), (64, 64, 4096));
        assert!(rgba.indexed.is_none());
    }

    #[test]
    fn acid_reflection_uses_destination_color() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(std::path::Path::new(&dir)).unwrap();
        let acid = wall_effect_spec(scripts.get("Acid1").unwrap()).unwrap();
        assert_eq!(acid.blend, WallEffectBlend::Alpha(0.8));
        assert_eq!(acid.extra_layers.len(), 1);
        let layer = &acid.extra_layers[0];
        assert_eq!(layer.blend, WallEffectBlend::DstColorSrcAlpha);
        assert_eq!(layer.tint, [0.0, 1.0, 0.0, 0.5]);
        assert_eq!(layer.tex_gen, TexGenMode::Environment);
    }

    #[test]
    fn wall_effect_spec_parses_fire_ses_and_texcoord_mods() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let path = std::path::Path::new(&dir);
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
        for name in ["FireN01", "FireN02", "FireN03", "FireN08", "FireN09", "FireBlue", "HotMetalN01"] {
            let spec = wall_effect_spec(scripts.get(name).unwrap())
                .unwrap_or_else(|| panic!("expected {name} to parse"));
            assert!(!spec.base_name.is_empty(), "{name}");
        }
        let n03 = wall_effect_spec(scripts.get("FireN03").unwrap()).unwrap();
        assert!(matches!(n03.blend, WallEffectBlend::VertDecay(VertDecay { top: 255, bottom: 198, height: 10 })));
        assert_eq!(n03.tc_mods, vec![TexCoordMod::Scroll([0.0, 4.0])]);

        let hm = wall_effect_spec(scripts.get("HotMetalN01").unwrap()).unwrap();
        assert!(!hm.lightmap_first);
        let overlay = wall_effect_spec(scripts.get("FA01N01").unwrap()).unwrap();
        assert!(overlay.lightmap_first && overlay.use_lightmap);
        assert_eq!(hm.tc_mods.len(), 2);
        assert!(!hm.use_lightmap, "opaque HotMetal has no lightmap layer");

        let uv = apply_texcoord_mods([0.5, 0.25], [0.0; 3], 0.5, &[TexCoordMod::ConstScroll([0.1, -0.2])]);
        assert!((uv[0] - 0.6).abs() < 1e-5 && (uv[1] - 0.05).abs() < 1e-5);
    }

    #[test]
    fn wall_effect_spec_parses_jump_arrow_n04_with_noportalblend() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let path = std::path::Path::new(&dir);
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
        let spec = wall_effect_spec(scripts.get("JumpArowN04").unwrap())
            .expect("JumpArowN04 should parse with NoPortalBlend");
        assert_eq!(spec.base_name, b"t01/crat03cb");
        assert!(matches!(spec.blend, WallEffectBlend::Opaque));
        assert!(!spec.use_lightmap);
        assert_eq!(spec.extra_layers.len(), 1);
        let arrow = &spec.extra_layers[0];
        assert!(matches!(arrow.blend, WallEffectBlend::Additive));
        let (frames, sec) = arrow.sequence.as_ref().expect("arrow layer sequence");
        assert_eq!(frames.len(), 4);
        assert_eq!(frames[0], b"t14/arow01a0");
        assert!((sec - 0.1).abs() < 1e-5);
    }

    #[test]
    fn wall_effect_spec_parses_over_flare_n01_with_depthmask() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let path = std::path::Path::new(&dir);
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
        let spec = wall_effect_spec(scripts.get("OverFlareN01").unwrap())
            .expect("OverFlareN01 should parse with DepthMask and NoPortalBlend");
        assert_eq!(spec.base_name, b"lens/shine4");
        assert!(matches!(spec.blend, WallEffectBlend::Additive));
        assert!(!spec.use_lightmap);
        assert_eq!(spec.rgb_mode, ShaderColorMode::Fixed);
        assert!((spec.tint[0] - 0.1).abs() < 1e-5);
        assert!((spec.tint[1] - 0.2).abs() < 1e-5);
        assert!((spec.tint[2] - 1.0).abs() < 1e-5);
        let (frames, sec) = spec.sequence.as_ref().expect("OverFlareN01 sequence");
        assert_eq!(frames.len(), 6);
        assert_eq!(frames[0], b"lens/shine4");
        assert_eq!(frames[5], b"lens/shine9");
        assert!((sec - 0.05).abs() < 1e-5);
    }

    #[test]
    fn parse_poly_blend_and_anim_poly_blend_from_shipped_ses() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let path = std::path::Path::new(&dir);
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
        let orients = parse_orient_table(scripts.get("Orients").unwrap());
        assert!(orients.len() >= 10);
        assert!(orients[0].billboard);
        assert!(!orients[2].billboard);

        let burn = parse_poly_blend_spec(scripts.get("BurnSpriteN01").unwrap(), &orients).unwrap();
        assert!(burn.is_anim);
        assert_eq!((burn.width, burn.height), (8.0, 16.0));
        assert_eq!(burn.orients.len(), 2);
        assert_eq!(burn.frames.len(), 8);
        assert!(burn.loop_anim);

        let smoke = parse_poly_blend_spec(scripts.get("smokeRed0").unwrap(), &orients).unwrap();
        assert!(smoke.is_anim);
        assert!(!smoke.loop_anim);
        assert_eq!(smoke.frames.len(), 10);

        let flare = parse_poly_blend_spec(scripts.get("SkyDay/Flare10").unwrap(), &orients).unwrap();
        assert!(!flare.is_anim);
        assert_eq!(flare.width, -4.0);
        assert_eq!(flare.cur_flare.as_deref(), Some("sunflare01"));

        let sun_flares = parse_sun_flares(scripts.get("SunFlares").unwrap());
        let sf1 = sun_flares.iter().find(|s| s.name == "sunflare01").unwrap();
        assert_eq!(sf1.entries.len(), 11);
        assert_eq!(sf1.entries[0].texture, b"lens/sflare5");
        assert!((sf1.entries[0].location - 1.3).abs() < 1e-5);
        assert!((sf1.entries[0].color[0] - 0.1).abs() < 1e-5);

        let tree = parse_tree_spec(scripts.get("Tree").unwrap(), &scripts).unwrap();
        assert_eq!(tree.bark_texture.as_deref(), Some(b"tree/bark".as_slice()));
        assert_eq!(tree.leaf_texture.as_deref(), Some(b"tree/leaf_back".as_slice()));
    }

    #[test]
    fn parse_shader_wave_and_texgen_modes() {
        let wave_toks: Vec<String> = ["sin", "0.5", "0.25", "0.0", "2.0"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let w = parse_shader_wave(&wave_toks).unwrap();
        assert_eq!(w.kind, ShaderWaveKind::Sin);
        assert!((w.eval(0.0) - 0.5).abs() < 1e-5);
        assert!((w.eval(0.125) - 0.75).abs() < 1e-5);
        let c = parse_named_or_numeric_color("Yellow*0.1").unwrap();
        assert!((c[0] - 0.1).abs() < 1e-5 && (c[1] - 0.1).abs() < 1e-5 && c[2] == 0.0);
    }

    #[test]
    fn decode_dxt1_dxt3_dxt5_blocks_match_og_formats() {
        let dxt1 = [0x00, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]; // pure red, c0 > c1, all idx 0
        let px1 = decode_dxt_to_rgba(DxtFormat::Dxt1, 4, 4, &dxt1).unwrap();
        assert_eq!(px1.len(), 16);
        assert_eq!(px1[0], [255, 0, 0, 255]);

        let mut dxt3 = [0u8; 16];
        dxt3[0] = 0xf0; // pixel 0 alpha=0, pixel 1 alpha=15*17=255
        dxt3[8] = 0xe0;
        dxt3[9] = 0x07; // pure green
        let px3 = decode_dxt_to_rgba(DxtFormat::Dxt3, 4, 4, &dxt3).unwrap();
        assert_eq!(px3[0], [0, 255, 0, 0]);
        assert_eq!(px3[1], [0, 255, 0, 255]);

        let mut dxt5 = [0u8; 16];
        dxt5[0] = 200;
        dxt5[1] = 100;
        dxt5[2] = 0b001_000; // pixel 0 -> a0 (200), pixel 1 -> a1 (100)
        dxt5[8] = 0x1f;
        dxt5[9] = 0x00; // pure blue
        let px5 = decode_dxt_to_rgba(DxtFormat::Dxt5, 4, 4, &dxt5).unwrap();
        assert_eq!(px5[0], [0, 0, 255, 200]);
        assert_eq!(px5[1], [0, 0, 255, 100]);
    }

    #[test]
    fn wall_effect_spec_parses_params_deform_vertexes_morph_n04() {
        let script = br#"
.StartScript
.Effector 'MorphN04'
(
  Params
  (
    Material             = Soft
    NoSpots
    TessSize             = 64
    NoDeformEdges
    DeformVertexes       'Wave'
    (
      Div                = 150
      DeformGen
      (
        Type             = Sin
        Level            = 0
        Amp              = 1.2
        Phase            = 0
        Freq             = 0.6
      )
    )
  )
  Layer '0'
  (
    Map                  = $lightmap
  )
  Layer '1'
  (
    Map                  = T10/WATR02C8
    Blend                'DST_COLOR ZERO'
  )
)
.EndScript
"#;
        let mut index = crate::renderer::formats::effector::EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let spec = wall_effect_spec(index.get("MorphN04").unwrap()).expect("MorphN04 spec");
        assert_eq!(spec.base_name, b"t10/watr02c8");
        assert!(spec.use_lightmap);
        let wave = spec.wave_deform.expect("MorphN04 wave_deform");
        assert_eq!(wave.kind, DeformKind::Wave);
        assert_eq!(wave.div, 150.0);
        assert_eq!(wave.level, 0.0);
        assert_eq!(wave.amp, 1.2);
        assert_eq!(wave.phase, 0.0);
        assert_eq!(wave.freq, 0.6);
    }

    #[test]
    fn wall_effect_spec_parses_all_shipped_map_deform_vertexes_effectors() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let path = std::path::Path::new(&dir);
        let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(path).unwrap();
        let expected = [
            "FlagBlueDirtHole",
            "FlagPinkDirtHole",
            "FlagPurpleDirtHole",
            "FlagYellowDirtHole",
            "LightingN06",
            "LightingN11",
            "LightingN25",
            "MorphN03",
            "MorphN04",
            "MorphN03_bump",
            "MorphN04_bump",
            "MorphN05_bump",
            "FlagBlue_bump",
            "FlagPinkDirtHole_bump",
        ];
        for name in expected {
            let tokens = scripts.get(name).unwrap_or_else(|| panic!("missing effector {name}"));
            let spec = wall_effect_spec(tokens)
                .unwrap_or_else(|| panic!("wall_effect_spec returned None for {name}"));
            assert!(
                spec.wave_deform.is_some(),
                "expected wave_deform for shipped effector {name}"
            );
        }

        let flag_bump = wall_effect_spec(scripts.get("FlagPinkDirtHole_bump").unwrap()).unwrap();
        assert_eq!(flag_bump.alpha_func, Some(WallAlphaFunc::Ge128));
        assert_eq!(flag_bump.depth_mask, Some(true));
        assert!(flag_bump.extra_layers.is_empty(), "TexType=Environment layer must be skipped");

        let overflare = wall_effect_spec(scripts.get("OverFlareN01").unwrap()).unwrap();
        assert_eq!(overflare.blend, WallEffectBlend::Additive);
        assert_eq!(overflare.depth_mask, Some(true));

        let wake = wall_effect_spec(scripts.get("WakeMark").unwrap()).unwrap();
        assert!(wake.clamp_tex_coords);
        assert!(!wake.tc_mods.is_empty());
        assert!(wake.rgb_wave.is_some());
        assert_eq!(wake.extra_layers.len(), 1);
        assert!(wake.extra_layers[0].clamp_tex_coords);
        assert!(!wake.extra_layers[0].tc_mods.is_empty());
        assert!(wake.extra_layers[0].rgb_wave.is_some());
    }

    #[test]
    fn decode_png_archived_texture_preserves_indexed_palette_and_trns() {
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, 2, 2);
            encoder.set_color(png::ColorType::Indexed);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_palette(vec![
                10, 20, 30,
                250, 120, 5,
                0, 255, 128,
            ]);
            encoder.set_trns(vec![255, 128, 0]);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[0, 1, 2, 1]).unwrap();
        }
        let tex = decode_png_archived_texture(&png_bytes, 1024).unwrap();
        assert_eq!(tex.width, 2);
        assert_eq!(tex.height, 2);
        assert_eq!(tex.payload_format, 0);
        let indexed = tex.indexed.expect("indexed PNG must retain palette");
        assert!(indexed.has_nonopaque_palette_entry);
        assert_eq!(indexed.indices, vec![0, 1, 2, 1]);
        assert_eq!(indexed.palette[0], [10, 20, 30, 255]);
        assert_eq!(indexed.palette[1], [250, 120, 5, 128]);
        assert_eq!(indexed.palette[2], [0, 255, 128, 0]);
        assert_eq!(
            tex.pixels,
            vec![
                [10, 20, 30, 255],
                [250, 120, 5, 128],
                [0, 255, 128, 0],
                [250, 120, 5, 128],
            ]
        );
    }

    #[test]
    fn shipped_enter_lobby_screen_gradients_keep_indexed_palettes() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let textures = std::path::Path::new(&dir).join("Textures");
        for name in [
            b"test/firegradient05".as_slice(),
            b"test/firegradient11".as_slice(),
            b"test/firegradient13".as_slice(),
            b"test/graygradient".as_slice(),
        ] {
            let tex = load_named_texture_source(&textures, name, 64 * 1024 * 1024, 4 * 1024 * 1024)
                .unwrap_or_else(|err| panic!("failed to load {}: {err}", String::from_utf8_lossy(name)));
            let indexed = tex
                .indexed
                .as_ref()
                .unwrap_or_else(|| panic!("{} lost indexed palette (check .7z PNG encoding)", String::from_utf8_lossy(name)));
            assert!(
                indexed.palette.iter().any(|c| c[0] > 128 || c[1] > 128 || c[2] > 128),
                "{} palette unexpectedly all dark",
                String::from_utf8_lossy(name)
            );
        }
    }
}
