//! Map lookup, spawn/lightstyle/speaker/breakable/flare parsers, and lightmap/dlight uploaders.

use std::collections::HashMap;
use std::os::raw::c_int;
use std::path::{Path, PathBuf};
use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::lightmap::SIDE as LIGHTMAP_SIDE;
use crate::renderer::formats::resource::TexCoordMod;
use super::super::gl::*;
use super::super::types::*;
use super::super::*;

pub use super::super::loader_entities::{find_map_file_ci, parse_spawn_point};
pub(in crate::frontend::map_view) use super::super::loader_entities::{
    normalize_speaker_sound, parse_breakables, parse_target_speakers, step_target_speaker_list,
    RotatorSoundEvent, SpeakerSoundEvent,
};

pub(in crate::frontend::map_view) fn parse_light_styles(entities: &[ParsedEntity<'_>]) -> Vec<LightStyleState> {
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
        let spawnflags = ent_u32(ent, "spawnflags");
        let targetname = ent.get("targetname").map(|s| s.to_ascii_lowercase());
        styles.push(LightStyleState {
            style_index,
            targetname,
            on: (spawnflags & 1) == 0,
        });
    }
    styles
}

/// Parse a pipe-delimited lightstyle sequence (`|r g b|...` or `|intensity|...`),
/// matching `ParsePipeDelimitedFloatVectors` (`0x1000a5d0` in `ShineEng.dll`).
pub(in crate::frontend::map_view) fn parse_pipe_delimited_light_style(spec: &str) -> Vec<[f32; 3]> {
    let mut frames = Vec::new();
    let mut rest = spec;
    while let Some(start) = rest.find('|') {
        let after_start = &rest[start + 1..];
        let Some(end) = after_start.find('|') else { break };
        let token = &after_start[..end];
        let nums: Vec<f32> = token
            .split_whitespace()
            .take(4)
            .filter_map(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .collect();
        match nums.len() {
            1 => frames.push([nums[0], nums[0], nums[0]]),
            2 => frames.push([nums[0], nums[1], 1.0]),
            3 | 4 => frames.push([nums[0], nums[1], nums[2]]),
            _ => {}
        }
        rest = &after_start[end..];
    }
    frames
}

/// Parse `.Effector 'LightStyles'` (e.g. `Effectors/Vicont/Light.ses`) into animated
/// per-index RGB frame tables, matching `EffectorCompileLightStyle` (`0x20039dc0`).
pub(in crate::frontend::map_view) fn parse_effector_light_styles(
    scripts: Option<&EffectorScriptIndex>,
) -> HashMap<i32, Vec<[f32; 3]>> {
    let mut out = HashMap::new();
    let Some(tokens) = scripts.and_then(|s| s.get("LightStyles")) else {
        return out;
    };
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("lightstyle") {
            let idx = tokens
                .get(i + 1)
                .and_then(|s| s.trim_matches('\'').parse::<i32>().ok());
            if let Some(style_idx) = idx {
                let mut j = i + 2;
                let mut depth = 0i32;
                while j < tokens.len() {
                    if tokens[j] == "(" {
                        depth += 1;
                    } else if tokens[j] == ")" {
                        depth -= 1;
                        if depth <= 0 {
                            j += 1;
                            break;
                        }
                    } else if tokens[j].eq_ignore_ascii_case("valuestring") {
                        let mut k = j + 1;
                        if tokens.get(k).is_some_and(|t| t == "=") {
                            k += 1;
                        }
                        if let Some(raw) = tokens.get(k) {
                            let frames = parse_pipe_delimited_light_style(raw.trim_matches('\''));
                            if !frames.is_empty() {
                                out.insert(style_idx, frames);
                            }
                        }
                    }
                    j += 1;
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Breakable lamp lightstyle fade envelope matching `ClientUpdateAnimatedColorTable`
/// (`0x1000a890` in `ShineEng.dll`): 0.25s linear fade-out, dark middle, 1.0s linear fade-in.
pub(in crate::frontend::map_view) fn flare_fade_factor(fade_start: f32, fade_end: f32, time_sec: f32) -> f32 {
    if fade_start == 0.0 || time_sec + 0.01 < fade_start || fade_end <= time_sec {
        return 1.0;
    }
    let elapsed = time_sec - fade_start;
    if elapsed < 0.25 {
        (1.0 - elapsed * 4.0).clamp(0.0, 1.0)
    } else {
        let remaining = fade_end - time_sec;
        if remaining < 1.0 {
            (1.0 - remaining).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

pub(in crate::frontend::map_view) fn light_style_rgb(
    light_styles: &[LightStyleState],
    animated_styles: &HashMap<i32, Vec<[f32; 3]>>,
    break_scale: &HashMap<i32, f32>,
    style_index: i32,
    tick: i64,
    enabled: [bool; 2],
) -> [f32; 3] {
    // QueueLightmapIfStylesChanged (200460b0) and ResetLightmapStylesAndRefresh
    // (200461b0) use independent cvars for regular and flare style indices.
    if !enabled[usize::from(style_index >= 128)] {
        return [0.0, 0.0, 0.0];
    }
    let mut rgb = if let Some(frames) = animated_styles.get(&style_index) && !frames.is_empty() {
        let frame_idx = (tick.rem_euclid(frames.len() as i64)) as usize;
        frames[frame_idx]
    } else if !(32..128).contains(&style_index) {
        let s = light_styles
            .iter()
            .find(|s| s.style_index == style_index)
            .map_or(1.0, |s| if s.on { 1.0 } else { 0.0 });
        [s, s, s]
    } else if light_styles.iter().find(|s| s.style_index == style_index).is_some_and(|s| s.on) {
        [1.0, 1.0, 1.0]
    } else {
        [0.0, 0.0, 0.0]
    };
    if let Some(&f) = break_scale.get(&style_index) {
        rgb[0] *= f;
        rgb[1] *= f;
        rgb[2] *= f;
    }
    rgb
}



pub(super) fn shock_wave_mods(tokens: &[String]) -> Option<Vec<TexCoordMod>> {
    let start = tokens.windows(2).position(|w| w == ["texcoordmod", "("])? + 2;
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(start) {
        match token.as_str() {
            "(" => depth += 1,
            ")" if depth == 0 => return crate::renderer::formats::resource::parse_texcoord_mods(&tokens[start..i]),
            ")" => depth -= 1,
            _ => {}
        }
    }
    None
}

pub(in crate::frontend::map_view) fn parse_client_effect_sprays(
    entities: &[ParsedEntity<'_>],
    scripts: Option<&EffectorScriptIndex>,
) -> Vec<ParticleSprayInstance> {
    let Some(scripts) = scripts else { return Vec::new(); };
    let mut sprays = Vec::new();
    for ent in entities {
        let Some(classname) = ent.get("classname") else { continue };
        if !classname.eq_ignore_ascii_case("client_effect")
            && !classname.eq_ignore_ascii_case("map_effect")
        {
            continue;
        }
        let Some(clefname) = ent.get("clefname") else { continue };
        let Some(origin) = ent.get("origin").and_then(parse_vec3) else { continue };
        let yaw_deg = ent.get("angle")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .or_else(|| ent.get("angles").and_then(parse_vec3).map(|a| a[1]))
            .unwrap_or(0.0);
        let Some(tokens) = scripts.get(clefname) else { continue };
        let Some(config) = parse_particle_spray_config(tokens) else { continue };
        let mut spray = ParticleSprayInstance::new(origin, yaw_deg, config);
        if classname.eq_ignore_ascii_case("client_effect") {
            spray.client_effect = Some(clefname.as_bytes().to_ascii_lowercase());
        }
        sprays.push(spray);
    }
    sprays
}

pub(in crate::frontend::map_view) fn parse_map_effect_flares<F>(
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
            occlusion: Default::default(),
            attached_lift: None,
            attached_rotator: None,
            targetname: ent.get("targetname").map(|s| s.to_ascii_lowercase()),
            enabled: ent_u32(ent, "spawnflags") & 1 == 0,
        });
    }
    flares
}

// Approximate the original visibility-dependent render batches with connected
// surfaces of the same effector and mover. Different SLV texture-info records
// can name the same effector; exact shared positions connect their faces.
pub(in crate::frontend::map_view) fn assign_decay_group_maxima(surfaces: &mut [LoadedSurface]) {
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

pub(in crate::frontend::map_view) fn upload_lightmap_rgba(rgba: &[u8]) -> Option<u32> {
    if rgba.len() != lightmap::RGBA_BYTES {
        return None;
    }
    upload_clamped_rgba(rgba, LIGHTMAP_SIDE as c_int, LIGHTMAP_SIDE as c_int, true)
}

pub(super) fn upload_clamped_rgba(rgba: &[u8], width: c_int, height: c_int, lightmap: bool) -> Option<u32> {
    let mut id = 0u32;
    unsafe {
        glGenTextures(1, &mut id);
        if id == 0 {
            return None;
        }
        glBindTexture(GL_TEXTURE_2D, id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        // CLightOGL::mfUploadBlock (2005f9a0) uses GL_CLAMP, which
        // includes border texels in linear filtering. Core GL removed it;
        // clamp UVs in the shader and use its default black border instead.
        // Use the same wrap mode for T00_fog: on llvmpipe the edge
        // sampler rounds linear interpolation differently even inside
        // the texture. WebGL has no border sampler and requires RGBA.
        const GL_CLAMP: c_int = 0x2900;
        const GL_CLAMP_TO_BORDER: c_int = 0x812d;
        let desktop_lightmap = lightmap && !cfg!(target_os = "emscripten");
        let wrap = if cfg!(target_os = "emscripten") {
            GL_CLAMP_TO_EDGE
        } else if is_modern() {
            GL_CLAMP_TO_BORDER
        } else {
            GL_CLAMP
        };
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, wrap);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, wrap);
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            if desktop_lightmap { GL_RGB8 } else { GL_RGBA as c_int },
            width,
            height,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            rgba.as_ptr().cast(),
        );
    }
    Some(id)
}

pub(in crate::frontend::map_view) fn upload_dlight_spot_texture() -> u32 {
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
