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

pub(in crate::frontend::map_view) fn normalize_speaker_sound(raw: &str) -> Option<String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() { return None; }
    let rel = trimmed.strip_prefix("Sounds/").or_else(|| trimmed.strip_prefix("sounds/")).unwrap_or(&trimmed);
    let mut out = rel.to_string();
    if !out.rsplit('/').next().is_some_and(|name| name.contains('.')) {
        out.push_str(".wav");
    }
    Some(out)
}

pub(in crate::frontend::map_view) type SpeakerSoundEvent = (String, f32, Option<[f32; 3]>);
pub(in crate::frontend::map_view) type RotatorSoundEvent = (String, [f32; 3]);

pub(in crate::frontend::map_view) fn step_target_speaker_list(
    speakers: &mut [TargetSpeaker],
    listener: [f32; 3],
    dt: f32,
) -> (Vec<SpeakerSoundEvent>, Vec<SpeakerSoundEvent>) {
    let mut one_shots = Vec::new();
    let mut active_loops: Vec<SpeakerSoundEvent> = Vec::new();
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
            if spk.loop_active && gain > 0.01 {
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
                for (i, weight) in weights[..count].iter_mut().enumerate() {
                    total_w += if spk.last_index == Some(i) { 0.25 } else { 1.0 };
                    *weight = total_w;
                }
                let r = lcg_unit_f32(&mut spk.rng) * total_w;
                let mut chosen = 0usize;
                for (i, &weight) in weights[..count].iter().enumerate() {
                    chosen = i;
                    if r <= weight { break; }
                }
                spk.last_index = Some(chosen);
                if gain > 0.01 {
                    one_shots.push((spk.noises[chosen].clone(), gain, pos));
                }
                let r2 = lcg_unit_f32(&mut spk.rng);
                spk.next_play_time = spk.tradius + r2 * spk.randomwait;
            }
        }
    }
    (one_shots, active_loops)
}

pub(in crate::frontend::map_view) fn parse_target_speakers(entities: &[ParsedEntity<'_>]) -> Vec<TargetSpeaker> {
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
        let mut volume = ent_f32(ent, "volume", 1.0, |v| v.is_finite());
        if volume <= 0.0 { volume = 1.0; }
        if volume > 1.0 { volume *= 0.00390625; }
        let volume = (volume.clamp(0.0, 1.0)) * 0.5;
        let raw_atten = ent_f32(ent, "attenuation", 0.0, |v| v.is_finite());
        let attenuation = if raw_atten == 0.0 { 1.0 } else if raw_atten == -1.0 { 0.0 } else { raw_atten.max(0.0) };
        let tradius = ent.get("tradius")
            .or_else(|| ent.get("wait"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(10.0);
        let randomwait = ent_f32(ent, "randomwait", 0.0, |v| v.is_finite() && *v >= 0.0);
        let spawnflags = ent_u32(ent, "spawnflags");
        let targetname = ent.get("targetname")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());
        let mut rng = 0x51a7_3c1du32.wrapping_add((idx as u32 + 1).wrapping_mul(2_654_435_761));
        let mut next_f32 = || lcg_unit_f32(&mut rng);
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
            targetname,
            loop_active: (spawnflags & 1) != 0,
        });
    }
    speakers
}

pub(in crate::frontend::map_view) fn parse_breakables(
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
        let sub = &submodels[model];
        let origin = ent.get("origin").and_then(parse_vec3).unwrap_or([0.0; 3]);
        let bounds_min = std::array::from_fn(|i| sub.bounds_min[i] + origin[i]);
        let bounds_max = std::array::from_fn(|i| sub.bounds_max[i] + origin[i]);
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
            first_node: sub.source_words[0],
            origin,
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

pub(in crate::frontend::map_view) fn parse_teleporter_effects(entities: &[ParsedEntity<'_>]) -> Vec<[f32; 3]> {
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
        if clefname.eq_ignore_ascii_case("teleporter") { continue; }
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
