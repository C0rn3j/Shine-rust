use std::collections::HashMap;
use std::os::raw::c_int;
use std::path::{Path, PathBuf};

use crate::renderer::formats::effector::{parse_ui_effector_body, EffectorScriptIndex};
use crate::renderer::formats::lightmap::{self, SIDE as LIGHTMAP_SIDE};
use crate::renderer::formats::resource::{
    additive_wall_sequence, environment_wall_script, first_frame_environment_wall_sequence,
    layered_wreck_wall_script, lighting_n10_layers, lighting_n11_script,
    parse_orient_table, parse_poly_blend_spec, parse_sun_flares, parse_tree_spec,
    single_layer_additive_tcmod, surface_detail_texture, wall_effect_spec,
    wall_texture_sequence, OrientBasis, PolyBlendSpec, ShaderColorMode, ShaderWave,
    TexCoordMod, TexGenMode, WallEffectBlend,
};
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::LitGeometry;

use super::gl::*;
use super::types::*;
pub(super) use super::loader_entities::*;
pub(super) use super::loader_materials::*;
use super::*;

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

pub(super) fn parse_light_styles(entities: &[ParsedEntity<'_>]) -> Vec<LightStyleState> {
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
pub(super) fn parse_pipe_delimited_light_style(spec: &str) -> Vec<[f32; 3]> {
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
pub(super) fn parse_effector_light_styles(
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
pub(super) fn flare_fade_factor(fade_start: f32, fade_end: f32, time_sec: f32) -> f32 {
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

pub(super) fn light_style_rgb(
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

pub(super) fn normalize_speaker_sound(raw: &str) -> Option<String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() { return None; }
    let rel = trimmed.strip_prefix("Sounds/").or_else(|| trimmed.strip_prefix("sounds/")).unwrap_or(&trimmed);
    let mut out = rel.to_string();
    if !out.rsplit('/').next().is_some_and(|name| name.contains('.')) {
        out.push_str(".wav");
    }
    Some(out)
}

pub(super) type SpeakerSoundEvent = (String, f32, Option<[f32; 3]>);
pub(super) type RotatorSoundEvent = (String, [f32; 3]);

pub(super) fn step_target_speaker_list(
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

pub(super) fn parse_target_speakers(entities: &[ParsedEntity<'_>]) -> Vec<TargetSpeaker> {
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

pub(super) fn parse_breakables(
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

pub(super) fn parse_teleporter_effects(entities: &[ParsedEntity<'_>]) -> Vec<[f32; 3]> {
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

fn shock_wave_mods(tokens: &[String]) -> Option<Vec<TexCoordMod>> {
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

pub(super) fn parse_client_effect_sprays(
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

pub(super) fn parse_map_effect_flares<F>(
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
pub(super) fn assign_decay_group_maxima(surfaces: &mut [LoadedSurface]) {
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

pub(super) fn upload_lightmap_rgba(rgba: &[u8]) -> Option<u32> {
    if rgba.len() != lightmap::RGBA_BYTES {
        return None;
    }
    upload_clamped_rgba(rgba, LIGHTMAP_SIDE as c_int, LIGHTMAP_SIDE as c_int, true)
}

fn upload_clamped_rgba(rgba: &[u8], width: c_int, height: c_int, lightmap: bool) -> Option<u32> {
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

pub(super) fn upload_dlight_spot_texture() -> u32 {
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
    upload_texture: F,
    upload_sky_texture: Option<S>,
    world_detail: u8,
    lightmap_shift: u32,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
    S: FnMut(&[u8]) -> Option<u32>,
{
    let path = find_map_file_ci(maps_dir, map_name)
        .ok_or_else(|| format!("map '{map_name}' not found in {}", maps_dir.display()))?;
    let layers = data_dir.map(|d| crate::engine::custom_maps::DataLayers::single(d.to_path_buf()));
    load_slv_map_with_layers(
        &path,
        layers.as_ref(),
        upload_texture,
        upload_sky_texture,
        world_detail,
        lightmap_shift,
    )
}

/// Load a specific `.slv` file using an ordered stack of `Data/`-layout layers
/// (highest-priority custom overlay first, base OG `Data/` last).
pub fn load_slv_map_with_layers<F, S>(
    path: &Path,
    layers: Option<&crate::engine::custom_maps::DataLayers>,
    mut upload_texture: F,
    mut upload_sky_texture: Option<S>,
    world_detail: u8,
    lightmap_shift: u32,
) -> Result<LoadedMap, String>
where
    F: FnMut(&[u8]) -> Option<u32>,
    S: FnMut(&[u8]) -> Option<u32>,
{
    let map_name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let map_name = map_name.as_str();
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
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
    let effect_triggers = parse_effect_triggers(&entities, &metadata.submodels, &parsed_lifts);
    let trigger_relays = parse_trigger_relays(&entities);
    let light_styles = parse_light_styles(&entities);
    let breakables = parse_breakables(&entities, &metadata.submodels);
    let portal_cameras = parse_portal_cameras(&entities, &metadata.submodels);
    let mut target_speakers = parse_target_speakers(&entities);
    let teleporter_sprays: Vec<TeleporterSpray> = parse_teleporter_effects(&entities)
        .into_iter()
        .enumerate()
        .map(|(i, origin)| TeleporterSpray::new(origin, 0x9e37_79b9u32.wrapping_add(i as u32 + 1)))
        .collect();

    let scripts = layers.and_then(|l| EffectorScriptIndex::scan_directories(&l.roots).ok());
    let declared_material_sounds = scripts
        .as_ref()
        .map(parse_declared_material_sounds)
        .unwrap_or_default();
    let mut animated_light_styles = parse_effector_light_styles(scripts.as_ref());
    let mut particle_sprays = parse_client_effect_sprays(&entities, scripts.as_ref());
    let fog_volumes = parse_bsp_fog_volumes(&bytes, &collision, scripts.as_ref());
    let mut owned_textures = Vec::new();
    let mut no_mipmaps_textures = Vec::new();
    let mut texture_cache: HashMap<Vec<u8>, u32> = HashMap::new();
    let load_cached_tex_mode = |name: &[u8],
                                    no_mipmaps: bool,
                                    cache: &mut HashMap<Vec<u8>, u32>,
                                    owned: &mut Vec<u32>,
                                    nomips: &mut Vec<u32>,
                                    upload: &mut F|
     -> u32 {
        let mut key = name.to_ascii_lowercase();
        if no_mipmaps {
            key.extend_from_slice(b":nomips");
        }
        if let Some(&id) = cache.get(&key) {
            return id;
        }
        let id = upload(name).unwrap_or(0);
        if id != 0 {
            owned.push(id);
            if no_mipmaps && !nomips.contains(&id) {
                nomips.push(id);
            }
        }
        cache.insert(key, id);
        id
    };
    let mut materials: Vec<Option<(u32, SurfaceBlend)>> = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut depth_writes: Vec<bool> = Vec::with_capacity(lit.geometry.texture_info.len());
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
    let mut fog_only_materials = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut surface_materials = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut surface_material_sounds = Vec::with_capacity(lit.geometry.texture_info.len());
    let mut surface_flags = Vec::with_capacity(lit.geometry.texture_info.len());

    // RendOGL 2005f020 clears both bump bits without NV_register_combiners.
    // Neither native backend implements that extension. Follow 200398a0's
    // common-script lookup and 2003ced0's rejection of bump layers.
    for info in &lit.geometry.texture_info {
        let (surf_mat, surf_sounds) = if info.flags & SURF_NODRAW != 0 {
            (None, None)
        } else {
            let mat_name = scripts
                .as_ref()
                .and_then(|index| {
                    std::str::from_utf8(&info.name)
                        .ok()
                        .and_then(|n| effector_surface_material_name(n, index))
                });
            let mat = mat_name
                .as_deref()
                .map(SurfaceMaterial::from_material_name)
                .unwrap_or(SurfaceMaterial::Beton);
            let sounds = mat_name
                .as_deref()
                .and_then(|n| declared_material_sounds.get(&n.to_ascii_lowercase()).cloned())
                .or_else(|| Some(SurfaceMaterialSounds::from(mat)));
            (Some(mat), sounds)
        };
        surface_materials.push(surf_mat);
        surface_material_sounds.push(surf_sounds);
        surface_flags.push(info.flags);
        let tesla_spec = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            tesla_script_spec(index.get(name)?)
        }).filter(|_| info.flags & SURF_NODRAW == 0);
        let tesla = tesla_spec.and_then(|spec| {
            let base_id = spec.base_opaque.map(|b| {
                load_cached_tex_mode(b.as_bytes(), false, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
            }).unwrap_or(0);
            let electric = [
                load_cached_tex_mode(spec.electric[0].as_bytes(), false, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture),
                load_cached_tex_mode(spec.electric[1].as_bytes(), false, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture),
            ];
            let grid_id = spec.grid.map(|g| {
                load_cached_tex_mode(g.as_bytes(), false, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
            }).unwrap_or(0);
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
        let is_fog_only = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            Some(tokens.iter().any(|t| t.eq_ignore_ascii_case("fogonly")))
        }).unwrap_or(false);
        fog_only_materials.push(is_fog_only);
        sky_materials.push(sky_definition.is_some());
        // Each compiled SkyBox replaces the active sky, including on maps
        // where several effectors reference different faces.
        {
            if let Some((base, cloud, gradient, speed, depth, size)) = sky_definition {
                let mut faces = [0; 6];
                for (id, suffix) in faces.iter_mut().zip(["_ft", "_bk", "_lf", "_rt", "_dn", "_up"]) {
                    let mut name = base.clone();
                    name.extend_from_slice(suffix.as_bytes());
                    *id = match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&name).unwrap_or(0),
                        None => upload_texture(&name).unwrap_or(0),
                    };
                    if *id != 0 {
                        owned_textures.push(*id);
                        // OG EffectorCompileParams (0x2003ab10) loads SkyBox faces with flags 0x8000b (no mipmaps).
                        if !no_mipmaps_textures.contains(id) {
                            no_mipmaps_textures.push(*id);
                        }
                    }
                }
                let cloud = if cloud.is_empty() { 0 } else {
                    // SkyQuality applies to cube faces. The cloud is a regular layer.
                    upload_texture(&cloud).unwrap_or(0)
                };
                if cloud != 0 {
                    owned_textures.push(cloud);
                }
                let lightning = scripts.as_ref().and_then(|index| {
                    let name = std::str::from_utf8(&info.name).ok()?;
                    let spec = sky_lightning_script(index.get(name)?)?;
                    let (bolt_tex_name, bolt_depth, bolt_size) =
                        sky_lightning_bolt_layer(index.get(&spec.effector_name)?)?;
                    let bolt_nomips = effector_has_nomipmaps(spec.effector_name.as_bytes(), scripts.as_ref());
                    let bolt_tex = match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&bolt_tex_name).unwrap_or(0),
                        None => upload_texture(&bolt_tex_name).unwrap_or(0),
                    };
                    if bolt_tex == 0 {
                        return None;
                    }
                    owned_textures.push(bolt_tex);
                    if bolt_nomips && !no_mipmaps_textures.contains(&bolt_tex) {
                        no_mipmaps_textures.push(bolt_tex);
                    }
                    Some(std::cell::RefCell::new(SkyLightningRuntime::new(
                        bolt_tex,
                        bolt_depth,
                        bolt_size,
                        spec,
                    )))
                });
                let mut layers = Vec::new();
                if cloud != 0 && let Some(tokens) = scripts.as_ref()
                    .and_then(|index| index.get(std::str::from_utf8(&info.name).ok()?))
                {
                    let mask = tokens.windows(3).find(|w| w[0] == "skysmoothlayersmask")
                        .and_then(|w| w[2].parse::<u32>().ok()).unwrap_or(0);
                    layers.push(CloudLayer { cloud, gradient, speed, depth, size, smooth: mask & 1 != 0 });
                    if let Some(at) = tokens.windows(3).position(|w| w == ["layer", "1", "("])
                        && tokens[at..].windows(2).any(|w| w == ["blend", "one one"])
                        && let Some((name, gradient, speed, depth, size)) = cloud_script(tokens, at)
                        && let Some(cloud) = upload_texture(&name).filter(|id| *id != 0)
                    {
                        owned_textures.push(cloud);
                        if effector_has_nomipmaps(&info.name, scripts.as_ref()) {
                            no_mipmaps_textures.push(cloud);
                        }
                        layers.push(CloudLayer { cloud, gradient, speed, depth, size, smooth: mask & 2 != 0 });
                    }
                }
                sky = Some(SkyPreview { faces, layers, lightning });
            }
        }
        let cull_mode = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            effector_cull_mode(tokens)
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
        let lava: Option<(Vec<u8>, [f32; 4])> = None;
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
            n11.as_ref().map(|(_, tint, _, _)| {
                wall_tint(*tint, ShaderColorMode::Fixed, ShaderColorMode::Identity)
            })
                .or_else(|| lava.as_ref().map(|(_, tint)| *tint))
                .or_else(|| wall_eff.as_ref().map(|w| wall_tint(w.tint, w.rgb_mode, w.alpha_mode)))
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
        let has_nomipmaps = effector_has_nomipmaps(&info.name, scripts.as_ref());
        let resolved = classified.map(|(tex_name, blend)| {
            if let Some(layers) = tesla { return (layers.base_opaque.unwrap_or(layers.electric[0]), blend); }
            if lava.is_some() {
                if !lava_attempted {
                    lava_attempted = true;
                    lava_procedure = layers.and_then(upload_lava);
                    if let Some((id, _)) = &lava_procedure { owned_textures.push(*id); }
                }
                if let Some((id, _)) = &lava_procedure { return (*id, blend); }
            }
            if let Some((spark_tex, proc_name)) = spark_proc {
                let cache_key = (spark_tex.clone(), proc_name);
                let id = *spark_proc_cache.entry(cache_key).or_insert_with(|| {
                    let Some((id, mut fire)) = layers.and_then(|l| upload_spark_procedure(l, &spark_tex, proc_name))
                        else { return 0 };
                    fire.alternate_palette = is_purple;
                    owned_textures.push(id);
                    spark_procedures.push((id, fire));
                    id
                });
                if id != 0 { return (id, SurfaceBlend::Opaque); }
            }
            if is_purple {
                if !purple_attempted {
                    purple_attempted = true;
                    purple_fire = layers.and_then(upload_purple_floor);
                    if let Some((id, _)) = &purple_fire { owned_textures.push(*id); }
                }
                if let Some((id, _)) = &purple_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_blue {
                if !blue_attempted {
                    blue_attempted = true;
                    blue_fire = layers.and_then(|l| upload_ctf_fire(l, b"test/bluegradient1"));
                    if let Some((id, _, _)) = &blue_fire { owned_textures.push(*id); }
                }
                if let Some((id, _, _)) = &blue_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_red {
                if !red_attempted {
                    red_attempted = true;
                    red_fire = layers.and_then(|l| upload_ctf_fire(l, b"test/redgradient1"));
                    if let Some((id, _, _)) = &red_fire { owned_textures.push(*id); }
                }
                if let Some((id, _, _)) = &red_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if let Some((water_tex, proc_name)) = water_proc {
                let proc_key = (water_tex.to_ascii_lowercase(), proc_name);
                if let Some(&cached_id) = water_proc_cache.get(&proc_key) {
                    if cached_id != 0 { return (cached_id, blend); }
                } else {
                    let uploaded = layers.and_then(|l| upload_water_procedure(l, &water_tex, proc_name));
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
                    let uploaded = layers.and_then(|l| upload_water_procedure(l, &tex_name, "water::pattern01"));
                    let id = if let Some((id, water)) = uploaded {
                        owned_textures.push(id);
                        water_procedures.push((id, water));
                        id
                    } else { 0 };
                    water_proc_cache.insert(proc_key, id);
                    if id != 0 { return (id, blend); }
                }
            }
            // OG LoadNumberedTextureSequence (0x2003f840 @ 0x2003fa7a) hardcodes flags=0.
            let has_sequence = scripts.as_ref().is_some_and(|index| {
                std::str::from_utf8(&info.name)
                    .ok()
                    .and_then(|n| index.get(n))
                    .is_some_and(|tokens| tokens.iter().any(|t| t == "sequence"))
            });
            let base_nomip = has_nomipmaps && !has_sequence;
            let tex_id = load_cached_tex_mode(
                &tex_name,
                base_nomip,
                &mut texture_cache,
                &mut owned_textures,
                &mut no_mipmaps_textures,
                &mut upload_texture,
            );
            (tex_id, blend)
        });
        let depth_write = wall_eff
            .as_ref()
            .and_then(|w| w.depth_mask)
            .unwrap_or_else(|| {
                resolved.is_some_and(|(_, b)| matches!(b, SurfaceBlend::Opaque | SurfaceBlend::Cutout))
            });
        depth_writes.push(depth_write);
        materials.push(resolved);
        let animation = scripts.as_ref().and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            additive_wall_sequence(tokens)
                .or_else(|| wall_texture_sequence(tokens))
                .or_else(|| wall_effect_spec(tokens).and_then(|w| w.sequence))
        }).and_then(|(frames, frame_seconds)| {
            // OG LoadNumberedTextureSequence (0x2003f840 @ 0x2003fa7a) passes flags=0.
            let ids: Vec<_> = frames.iter().map(|name| {
                load_cached_tex_mode(name, false, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
            }).collect();
            ids.iter().any(|&id| id != 0)
                .then(|| std::sync::Arc::new(WallAnimation { frames: ids, frame_seconds }))
        });
        animations.push(animation);
        let overlay = n11.as_ref().and_then(|(_, _, _, layer)| {
            let texture_id = load_cached_tex_mode(&layer.name, has_nomipmaps, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture);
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
            let texture_id = load_cached_tex_mode(&overlay.name, has_nomipmaps, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture);
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id, alpha: overlay.alpha, scale: overlay.scale,
                additive: overlay.additive, turbulence: overlay.lighting_n04_turbulence,
                rotate_deg_per_sec: 0.0,
                scroll: [0.0, 0.0],
            })
        }));
        // EffectorCompileLayer 2003da3d: AlphaGen Fixed is multiplied by
        // 255.0 and truncated by _ftol before 2004a2d0 emits the color byte.
        // Keep the parsed value for matching the generic layer below.
        // LightingN11 also matches the generic parser. Keep its ordered
        // turbulence and scale chain, avoiding a second additive pass.
        let overlay = overlay.filter(|o| !o.additive || !wall_eff.as_ref().is_some_and(|w|
            w.extra_layers.iter().any(|layer| {
                let mut key = layer.base_name.to_ascii_lowercase();
                if has_nomipmaps {
                    key.extend_from_slice(b":nomips");
                }
                layer.tex_gen == TexGenMode::Environment && layer.sequence.is_none()
                    && layer.blend == WallEffectBlend::Additive
                    && texture_cache.get(&key) == Some(&o.texture_id)
            })));
        overlays.push(overlay.map(|mut o| {
            o.alpha = f32::from((f64::from(o.alpha) * 255.0) as u8) / 255.0;
            o
        }));
        let mut env_layers: Vec<SurfaceOverlay> = n10.unwrap_or_default().into_iter().filter_map(|layer| {
            let texture_id = load_cached_tex_mode(&layer.name, has_nomipmaps, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture);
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
            let texture_id = load_cached_tex_mode(&w.env_name, has_nomipmaps, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture);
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
            load_cached_tex_mode(&w.decal_name, has_nomipmaps, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
        }).unwrap_or(0);
        decal_textures.push(decal_id);
        additive_env_layers_list.push(env_layers);
        let mut extra_layers = Vec::new();
        // The Tesla pass already draws both electric layers and the optional grid.
        if let Some(ref w) = wall_eff && tesla.is_none() {
            for layer in &w.extra_layers {
                let layer_nomip = has_nomipmaps && layer.sequence.is_none();
                let texture_id = load_cached_tex_mode(&layer.base_name, layer_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture);
                // EnvN03 and Env10 also match the generic layer parser. Draw
                // their chrome once, after the lightmap, via SurfaceOverlay.
                if layer.tex_gen == TexGenMode::Environment && layer.sequence.is_none()
                    && overlay.is_some_and(|o| !o.additive && o.texture_id == texture_id
                        && layer.blend == WallEffectBlend::Alpha(o.alpha))
                {
                    continue;
                }
                let animation = layer.sequence.as_ref().and_then(|(frames, sec)| {
                    // OG LoadNumberedTextureSequence (0x2003f840 @ 0x2003fa7a) passes flags=0.
                    let ids: Vec<u32> = frames.iter().map(|f| {
                        load_cached_tex_mode(f, false, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
                    }).collect();
                    ids.iter().any(|&id| id != 0).then_some((ids, *sec))
                });
                if texture_id != 0 || animation.is_some() {
                    extra_layers.push(WallExtraLayer {
                        after_lightmap: w.lightmap_first,
                        texture_id,
                        animation,
                        blend: layer.blend,
                        tint: wall_tint(layer.tint, layer.rgb_mode, layer.alpha_mode),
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

    // In OG, loading a lava procedure leaves its shared source indexed.
    // Ordinary layers then draw only their tint. Resolve after all materials
    // so a later procedure also affects earlier references (ScrollN02).
    unbind_lava_sources(&mut materials, &texture_cache, &water_proc_cache);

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
            if let Some(seq) = &spray.config.sequence {
                spray.sequence_ids = seq.frames.iter().map(|name| load_cached_tex_mode(
                    name, false, &mut texture_cache, &mut owned_textures,
                    &mut no_mipmaps_textures, &mut upload_texture,
                )).collect();
                spray.texture_id = spray.sequence_ids.first().copied().unwrap_or(0);
            } else if let Some(name) = spray.config.texture_name.as_deref() {
                // Both shipped snow sprays sample mip levels of Lens/Shine6
                // despite their NoMipmaps directive. Droplets use level zero.
                spray.texture_id = load_cached_tex_mode(
                    name,
                    spray.config.no_mipmaps && !name.eq_ignore_ascii_case(b"lens/shine6"),
                    &mut texture_cache,
                    &mut owned_textures,
                    &mut no_mipmaps_textures,
                    &mut upload_texture,
                );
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
            .map(parse_sun_flares)
            .unwrap_or_default();
        let orient_table: Vec<OrientBasis> = scripts
            .get("Orients")
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        for ent in &entities {
            let Some(classname) = ent.get("classname") else { continue };
            let is_planet = classname.eq_ignore_ascii_case("planet");
            // `SpawnMapEffectEntity` (0x1011e100) marks `map_effect` entities `nRemoved_or_invalid = 1`
            // on spawn; only `client_effect` (`SpawnMiscEffectorEntity` 0x1011e360) spawns live.
            let is_effect = classname.eq_ignore_ascii_case("client_effect");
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
            let poly_nomip = !spec.is_anim && tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps"));
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|name| {
                    load_cached_tex_mode(name, poly_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
                })
                .collect();
            if frames.iter().all(|&id| id == 0) {
                continue;
            }
            let spawnflags = ent_u32(ent, "spawnflags");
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
            let initial_fade = if !is_planet && spec.no_depth_test { 0.0 } else { 1.0 };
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
                enabled: spawnflags & 1 == 0,
                fade_alpha: std::cell::Cell::new(initial_fade),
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
            spray.enabled = ent_u32(ent, "spawnflags") & 1 == 0;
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
        .and_then(parse_particle_spray_config)
        .map(|cfg| {
            let tex = cfg.texture_name.as_deref().map_or(0, |name| {
                load_cached_tex_mode(name, cfg.no_mipmaps, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
            });
            (cfg, tex)
        });

    let base_lightmaps = lit.static_lightmaps.clone().unwrap_or_default();
    // 2002ba80 copies the source style (+0x80) to the breakable flare's
    // private slot (+0x84) before the client copies the default table.
    for surface in &lit.geometry.surfaces {
        let Some(flare) = surface.compiled_flare() else { continue };
        let Some(Some(spec)) = corona_colors.get(surface.texture_info as usize) else { continue };
        if spec.no_break || !(128..256).contains(&flare.style) { continue; }
        let source = i32::from_le_bytes(surface.disk_record[128..132].try_into().unwrap());
        if source != flare.style && let Some(frames) = animated_light_styles.get(&source).cloned() {
            animated_light_styles.insert(flare.style, frames);
        }
    }
    let style_atlases = lit.style_atlases;
    let total_style_placements = style_atlases.as_ref().map_or(0, |a| a.placements.len());
    let mut lightmap_style_refs = vec![Vec::new(); base_lightmaps.len()];
    let mut lightmap_ids = Vec::with_capacity(base_lightmaps.len());

    let hidden_trigger_ranges: Vec<(usize, usize)> = entities
        .iter()
        .filter_map(|ent| {
            let classname = ent.get("classname")?;
            let lower = classname.to_ascii_lowercase();
            if (!lower.starts_with("trigger_") || lower == "trigger_jumppad")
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
                    |style_idx| light_style_rgb(&light_styles, &animated_light_styles, &HashMap::new(), style_idx, 0, [true, false]),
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

    // Kind 4 has its own effect even without a wall (e.g. AF's LampFlareN90).
    // Move linked instances onto the owning face for motion and break events.
    let mut world_flares = HashMap::new();
    for (idx, surface) in lit.geometry.surfaces.iter().enumerate() {
        let Some(compiled) = surface.compiled_flare() else { continue };
        let ti = surface.texture_info as usize;
        let Some(Some(spec)) = corona_colors.get(ti) else { continue };
        let texture_id = corona_textures[ti];
        if texture_id == 0 { continue; }
        world_flares.insert(idx, SurfaceFlare {
            texture_id,
            center: compiled.origin,
            normal: compiled.normal,
            offset: 0.0,
            emit_point: spec.emit_point,
            scale: spec.scale,
            color: if spec.light_style.is_some() { [1.0; 3] } else { compiled.color },
            light_style: spec.light_style.map(|_| compiled.style),
            breakable_light_style: (compiled.style >= 128 && !spec.no_break).then_some(compiled.style),
            no_break: spec.no_break,
            fade_start_time: 0.0,
            fade_end_time: 0.0,
            occlusion: Default::default(),
            attached_lift: None,
            attached_rotator: None,
            targetname: None,
            enabled: true,
        });
    }
    let mut surfaces = Vec::new();
    let mut face_textures = vec![0; lit.geometry.surfaces.len()];
    let mut queue_faces = vec![(usize::MAX, 0, 0, false); face_textures.len()];
    let mut decay_materials: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut triangle_count = 0usize;
    let mut min_pt = [f32::INFINITY; 3];
    let mut max_pt = [f32::NEG_INFINITY; 3];

    for idx in 0..lit.geometry.surfaces.len() {
        if hidden_trigger_ranges.iter().any(|&(start, end)| idx >= start && idx < end) {
            continue;
        }
        let surf_rec = &lit.geometry.surfaces[idx];
        let (mut mesh, patch_source) = if surf_rec.kind == 2 {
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
                    uv_normalized: surf_rec.uv_normalized(),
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
        if wave_deforms.get(mesh.texture_info).is_some_and(Option::is_some) {
            // Keep the base polygon when a custom map has an invalid grid.
            let _ = lit.geometry.use_deform_grid(surf_rec, &mut mesh);
        }
        if mesh.indices.is_empty() || mesh.vertices.is_empty() {
            continue;
        }
        let material = if sky_materials.get(mesh.texture_info).copied().unwrap_or(false) {
            Some((0, SurfaceBlend::Sky))
        } else if fog_only_materials.get(mesh.texture_info).copied().unwrap_or(false) {
            queue_faces[idx] = (usize::MAX - 1 - idx, 0, -1, false);
            // Matches RendOGL LoadBspSurfaces (0x20010d30): FogOnly surfaces are retained
            // when assigned to a BSP fog volume (surface->fog >= 0) so the fog layer renders.
            (lit.geometry.surfaces[idx].fog >= 0).then_some((0, SurfaceBlend::FogOnly))
        } else { materials.get(mesh.texture_info).copied().flatten() };
        let Some((texture_id, blend)) = material else {
            continue;
        };
        let breakable = breakables.iter().position(|brk| {
            let words = metadata.submodels[brk.model].source_words;
            let Ok(start) = usize::try_from(words[1]) else { return false };
            let Ok(count) = usize::try_from(words[2]) else { return false };
            start.checked_add(count).is_some_and(|end| idx >= start && idx < end)
        });
        if let Some(index) = breakable {
            let origin = breakables[index].origin;
            for v in &mut mesh.vertices {
                v.position = std::array::from_fn(|i| v.position[i] + origin[i]);
            }
        }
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
        let flare = surf_rec.flare_index(&lit.geometry.surfaces).and_then(|i| world_flares.remove(&i));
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
        face_textures[idx] = texture_id;
        queue_faces[idx] = (surfaces.len(), 0, lit.geometry.surfaces[idx].fog, false);
        surfaces.push(LoadedSurface {
            texture_id,
            decal_texture_id: decal_textures.get(mesh.texture_info).copied().unwrap_or(0),
            animation: animations.get(mesh.texture_info).cloned().flatten(),
            lightmap_id,
            detail_texture_id: detail_textures.get(mesh.texture_info).copied().unwrap_or(0),
            blend,
            depth_write: depth_writes.get(mesh.texture_info).copied().unwrap_or_else(|| {
                matches!(blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout)
            }),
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
            texture_info: mesh.texture_info,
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
            breakable,
            is_mirror,
            portal_camera: portal_cameras.iter().find_map(|(model, cam)| {
                let words = metadata.submodels[*model].source_words;
                let Ok(start) = usize::try_from(words[1]) else { return None };
                let Ok(count) = usize::try_from(words[2]) else { return None };
                start.checked_add(count).is_some_and(|end| idx >= start && idx < end).then(|| cam.clone())
            }),
        });
    }
    map_effect_flares.extend(world_flares.into_values());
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
    // Exact OG `SelectFallbackPlayerSpawnPoint` (`0x10114790`) + `RespawnClientEntity`
    // (`0x10117a80`: `ent->aOrigin[2] += 1.0`, no floor snapping) spawn lists in map entity order.
    let og_dm_spawns: Vec<([f32; 3], f32)> = [
        "testplayerstart",
        "info_player_deathmatch",
        "info_player_start",
        "player_start",
        "info_player_team1",
        "info_player_team2",
    ]
    .into_iter()
    .find_map(|wanted| {
        let list: Vec<_> = entities
            .iter()
            .filter_map(|ent| {
                if !ent.get("classname")?.eq_ignore_ascii_case(wanted) {
                    return None;
                }
                let p = ent.get("origin").and_then(parse_vec3)?;
                let angle = ent
                    .get("angle")
                    .and_then(|a| a.parse::<f32>().ok())
                    .filter(|a| a.is_finite())
                    .unwrap_or(0.0);
                Some(([p[0], p[1], p[2] + 1.0], angle))
            })
            .collect();
        (!list.is_empty()).then_some(list)
    })
    .unwrap_or_default();
    let og_team_spawns: [Vec<([f32; 3], f32)>; 2] = std::array::from_fn(|team| {
        team_spawns[team]
            .iter()
            .map(|&(p, yaw)| ([p[0], p[1], p[2] + 1.0], yaw))
            .collect()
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
        Some(DominationPoint { origin, owner_team: 0 })
    }).collect();
    let (jumppads, teleports, hurts) = parse_map_triggers(&metadata.objects, &metadata.submodels);
    let gravity_triggers = parse_gravity_triggers(&metadata.objects, &metadata.submodels);
    let gravity_controls = parse_gravity_controls(&metadata.objects, &metadata.submodels, &gravity_triggers);

    let mut pickup_models: Vec<LoadedPickupModel> = Vec::new();
    let mut pickup_model_cache: HashMap<&'static str, usize> = HashMap::new();
    let mut pickup_simple_icons: HashMap<&'static str, u32> = HashMap::new();
    let mut pickups: Vec<PickupItem> = Vec::new();
    if let Some(d) = layers {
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
                let Some(smd_path) = d.find_relative_file_ci(&parts) else {
                    continue;
                };
                let Ok(smd_bytes) = std::fs::read(&smd_path) else {
                    continue;
                };
                let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes) else {
                    continue;
                };
                let pickup_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts.as_ref());
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .map(|tex_name| {
                        load_cached_tex_mode(&tex_name, pickup_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
                    })
                    .unwrap_or(0);
                let idx = pickup_models.len();
                // Level SMD vertices are bone-local: health25 and shotgun use
                // different Joint1 bases. Pose once before the world-Z spin.
                mesh.prepare_rigid_player_preview();
                let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts.as_ref());
                pickup_models.push(LoadedPickupModel {
                    cull_mode: scripts.as_ref()
                        .and_then(|index| index.get(std::str::from_utf8(&mesh.default_effector).ok()?))
                        .and_then(|tokens| effector_cull_mode(tokens))
                        .unwrap_or(2),
                    mesh,
                    texture_id: tex_id,
                    lighting_diffuse,
                });
                pickup_model_cache.insert(smd_rel, idx);
                idx
            };
            pickups.push(PickupItem {
                entity_slot: None,
                origin,
                yaw,
                kind,
                model_index,
                respawn_timer: 0.0,
                despawn_timer: None,
                drop_to_floor: ent.get("spawnflags").and_then(|v| v.parse::<u32>().ok())
                    .is_none_or(|flags| flags & 0x1000 == 0),
                mins: [-16.0; 3],
                maxs: [16.0; 3],
            });
            let icon_name = kind.simple_icon_name();
            pickup_simple_icons.entry(icon_name).or_insert_with(|| {
                let path = format!("iweapon/{icon_name}");
                let key = path.to_ascii_lowercase().into_bytes();
                if let Some(&cached) = texture_cache.get(&key) {
                    cached
                } else {
                    let id = upload_texture(path.as_bytes()).unwrap_or(0);
                    if id != 0 {
                        owned_textures.push(id);
                    }
                    texture_cache.insert(key, id);
                    id
                }
            });
        }
    }

    let mut torch_model: Option<LoadedPickupModel> = None;
    let mut torches: Vec<([f32; 3], f32, f32)> = Vec::new();
    if let Some(d) = layers {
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
                && let Some(smd_path) = d.find_relative_file_ci(&["models", "decor", "torch.smd"])
                && let Ok(smd_bytes) = std::fs::read(&smd_path)
                && let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes)
            {
                let torch_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts.as_ref());
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .map(|tex_name| {
                        load_cached_tex_mode(&tex_name, torch_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
                    })
                    .unwrap_or(0);
                mesh.prepare_rigid_player_preview();
                let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts.as_ref());
                torch_model = Some(LoadedPickupModel { mesh, texture_id: tex_id, lighting_diffuse, cull_mode: 2 });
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
                targetname: None,
                loop_active: true,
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
                        fade_alpha: std::cell::Cell::new(if spec.no_depth_test { 0.0 } else { 1.0 }),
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
            // OG LoadNumberedTextureSequence (0x2003f840 @ 0x2003fa7a) passes flags=0,
            // so animated sequences (e.g. ExpN01) do not get TEX_FLAG_NOMIPMAPS.
            let no_mips = !spec.is_anim && tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps"));
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|f| {
                    load_cached_tex_mode(f, no_mips, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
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
        impact_anims.beam_blaster = load_anim("polyBeamBlaster0");
        impact_anims.beam_mgun = load_anim("polyBeamMgun0");
        impact_anims.beam_sonic = load_anim("polyBeamSonic0");
        impact_anims.proj_sonic = load_anim("SonicProjectile");
        impact_anims.rocket_glow = load_anim("Rocket_Glow");
        for name in ["HBExp1", "HBExp2"] {
            if let Some(v) = load_anim(name) { impact_anims.hb_exp.push(v); }
        }
        // ClientDispatchSnapshotEvent (0x10008e40): SNAP_EVENT_ROCKET_MARK spawns only
        // ExpN01 (AnimPolyBlend) + partExplRocketSpark0 (spray) + 8 debris + burn mark;
        // SNAP_EVENT_GRENADE_MARK spawns only the 3 sprays + 5 debris + burn mark.
        if let Some(v) = load_anim("ExpN01") {
            impact_anims.rocket_exp.push(v);
        }
        impact_anims.sonic_preshot = load_anim("SonicPreShot");
        impact_anims.pulser_ribbon = load_anim("PulserRibbon");
        drop(load_anim);
        let mut load_sprite_anim = |name: &str, default_size: f32| -> Option<(PolyBlendSpec, Vec<u32>)> {
            let tokens = scripts.get(name)?;
            let mut spec = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table)?;
            spec.width = default_size;
            spec.height = default_size;
            spec.loop_anim = false;
            let no_mips = !spec.is_anim && tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps"));
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|f| {
                    load_cached_tex_mode(f, no_mips, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
                })
                .collect();
            frames.iter().any(|&id| id != 0).then_some((spec, frames))
        };
        // Blood.ses defines individual single-map materials. Client time selects
        // the hit frame; trails keep their own material throughout their life.
        let mut blood_texture = |name: &str| load_sprite_anim(name, 20.0)?.1.into_iter().find(|&id| id != 0);
        impact_anims.blood = (1..=5).filter_map(|i| blood_texture(&format!("polyBloodExplode{i}"))).collect();
        impact_anims.oil = (1..=5).filter_map(|i| blood_texture(&format!("polyOilExplode{i}"))).collect();
        impact_anims.blood_trail = ["BloodTrail0", "BloodTrail1"].map(blood_texture);
        impact_anims.screen_blood = load_sprite_anim("ScreenBlood0", 20.0);
        // These effectors have no `ClientEffect` block, only `Layer '0'`.
        impact_anims.proj_blaster = load_sprite_anim("HBFly", 6.0);
        impact_anims.hb_fly_trail = load_sprite_anim("HBfly_trail", 10.0).map(|(spec, frames)| {
            let mods = scripts.get("HBfly_trail").and_then(shock_wave_mods).unwrap_or_default();
            (spec, frames, mods)
        });
        impact_anims.water_bubble = load_sprite_anim("waterBubble0", 3.0);
        impact_anims.hb_wave = load_sprite_anim("HBExpWave", 8.0);
        // ClientEmitEntitySpriteEffect (0x1000f440): ClientCreateSpriteEffect(..., 0x4a, 0x1000, 0.1, 0.0, 10.0, [252/255, 252/255, 252/255, 1.0]).
        impact_anims.friend_sprite = load_sprite_anim("PlSprFriend", 10.0).map(|(mut spec, frames)| {
            spec.tint = [0.988_235, 0.988_235, 0.988_235, 1.0];
            (spec, frames)
        });
        impact_anims.shock_wave = load_sprite_anim("ShockWave", 1.0).map(|(spec, frames)| ShockWaveMaterial {
            texture: frames[0],
            blend: (spec.blend_src, spec.blend_dst),
            mods: scripts.get("ShockWave").and_then(shock_wave_mods).unwrap_or_default(),
        });
        drop(load_sprite_anim);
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
                // The original spawn burst samples mipmapped Lens/a03 despite
                // the script's Nomipmaps flag (visible on the last small quads).
                let nomip = cfg.no_mipmaps && !name.eq_ignore_ascii_case("player_spawn");
                load_cached_tex_mode(tex_name, nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
            } else {
                0
            };
            Some((cfg, tex_id))
        };
        impact_anims.player_spawn = load_spray("player_spawn");
        impact_anims.sonic_cloud = load_spray("SonicCloud");
        impact_anims.tele_out = load_spray("tele_out");
        if let Some(s) = load_spray("partExplRocketSpark0") {
            impact_anims.rocket_sprays.push(s);
        }
        for name in ["partExplGrenFire0", "partExplGrenSmoke0", "partExplGrenSpark0"] {
            if let Some(s) = load_spray(name) { impact_anims.grenade_sprays.push(s); }
        }
        for name in ["partGrey0", "partGrey1", "partGrey2"] {
            if let Some(s) = load_spray(name) { impact_anims.bullet_sparks.push(s); }
        }
        drop(load_spray);
        let mut load_mark = |name: &str| -> u32 {
            let Some(tokens) = scripts.get(name) else { return 0; };
            let Some(spec) = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table) else { return 0; };
            let Some(first) = spec.frames.first() else { return 0; };
            let no_mips = !spec.is_anim && tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps"));
            load_cached_tex_mode(first, no_mips, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
        };
        impact_anims.mark_bullet = load_mark("S/bullet_mrk");
        impact_anims.mark_burn = load_mark("S/burn_med_mrk");
        for name in ["BloodMark0", "BloodMark1", "BloodMark2", "BloodMark3"] {
            let id = load_mark(name);
            if id != 0 { impact_anims.mark_blood.push(id); }
        }
        for name in ["OilMark0", "OilMark1", "OilMark2", "OilMark3"] {
            let id = load_mark(name);
            if id != 0 { impact_anims.mark_oil.push(id); }
        }
        impact_anims.mark_blood_flow = load_mark("markBloodFlow0");
        impact_anims.mark_oil_flow = load_mark("markOilFlow0");
        impact_anims.mark_hb = load_mark("HB_Mark");
        impact_anims.mark_shadow = load_mark("ShadowMark");
        impact_anims.mark_wake = load_mark("WakeMark");
        impact_anims.mark_wake_layers = scripts
            .get("WakeMark")
            .and_then(wall_effect_spec)
            .map(|spec| {
                let mut layers = Vec::with_capacity(1 + spec.extra_layers.len());
                layers.push(crate::renderer::formats::resource::WallEffectLayer {
                    base_name: spec.base_name,
                    sequence: spec.sequence,
                    blend: spec.blend,
                    tint: spec.tint,
                    tc_mods: spec.tc_mods,
                    tex_gen: spec.tex_gen,
                    rgb_wave: spec.rgb_wave,
                    alpha_wave: spec.alpha_wave,
                    rgb_mode: spec.rgb_mode,
                    alpha_mode: spec.alpha_mode,
                    alpha_func: spec.alpha_func,
                    depth_mask: spec.depth_mask,
                    depth_func: spec.depth_func,
                    clamp_tex_coords: spec.clamp_tex_coords,
                });
                layers.extend(spec.extra_layers);
                layers
            })
            .unwrap_or_default();
        // Blood.ses omits markOilFlow0 in the shipped data, but blood.stx has the pool.
        if impact_anims.mark_oil_flow == 0 {
            let key = b"blood/blood_7oil";
            impact_anims.mark_oil_flow = *texture_cache.entry(key.to_vec()).or_insert_with(|| {
                let id = upload_texture(key).unwrap_or(0);
                if id != 0 { owned_textures.push(id); }
                id
            });
        }
        // OG Player.ses Layer 1 progressive body-damage overlays (Blood/bloodlevel1, Blood/bloodlevel2);
        // all referencing Player.ses effectors request NoMipmaps.
        for (slot, tex_name) in ["Blood/bloodlevel1", "Blood/bloodlevel2"].into_iter().enumerate() {
            impact_anims.blood_overlay[slot] = load_cached_tex_mode(
                tex_name.as_bytes(),
                true,
                &mut texture_cache,
                &mut owned_textures,
                &mut no_mipmaps_textures,
                &mut upload_texture,
            );
        }
        // OG Player.ses robot (lr300) progressive damage overlays (Sparks::LightningBlue256_01/02).
        if let Some(d) = layers {
            for (slot, (tex, proc_name)) in [
                (&b"test/bluegradientrobo256_01"[..], "Sparks::LightningBlue256_01"),
                (&b"test/bluegradientrobo256_02"[..], "Sparks::LightningBlue256_02"),
            ]
            .into_iter()
            .enumerate()
            {
                if let Some((id, fire)) = upload_spark_procedure(d, tex, proc_name) {
                    owned_textures.push(id);
                    spark_procedures.push((id, fire));
                    impact_anims.robot_damage_overlay[slot] = id;
                }
            }
        }
    }

    let mut hand_models = std::array::from_fn(|_| None);
    if let Some(d) = layers {
        for (idx, wdef) in WEAPONS.iter().enumerate() {
            let parts: Vec<&str> = std::iter::once("models")
                .chain(wdef.hand_smd.split('/'))
                .collect();
            let Some(smd_path) = d.find_relative_file_ci(&parts) else {
                continue;
            };
            let Ok(smd_bytes) = std::fs::read(&smd_path) else {
                continue;
            };
            let Ok(mut mesh) = crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&smd_bytes) else {
                continue;
            };
            let Some((triangles, flash_triangles)) = held_weapon_triangles(&mesh, wdef.hand_smd) else {
                continue;
            };
            let held_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts.as_ref());
            let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                .map(|tex_name| {
                    load_cached_tex_mode(&tex_name, held_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
                })
                .unwrap_or(0);
            let held_lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts.as_ref());
            let attachment_cull = scripts.as_ref()
                .and_then(|index| index.get(std::str::from_utf8(&mesh.default_effector).ok()?))
                .and_then(|tokens| effector_cull_mode(tokens)).unwrap_or(2);
            // The hands/ meshes are player attachments. The camera has a
            // separate, articulated model under models/<weapon>/<weapon>.smd.
            let basename = wdef.hand_smd.rsplit('/').next().unwrap_or("").trim_end_matches(".smd");
            let filename = format!("{basename}.smd");
            let mut view_model = None;
            if let Some(mut view) = d.find_relative_file_ci(&["models", basename, &filename])
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&bytes).ok())
                .filter(|model| model.skeleton.is_some())
            {
                if view.prepare_rigid_player_preview() {
                    let skeleton = view.skeleton.as_ref().unwrap();
                    let mut groups = Vec::new();
                    for (bone, &range) in skeleton.vertex_ranges.iter().enumerate() {
                        if range.1 == 0 { continue; }
                        let material = skeleton.bone_materials.get(bone).and_then(Option::as_deref)
                            .unwrap_or(&view.default_effector);
                        let mat_nomip = effector_has_nomipmaps(material, scripts.as_ref());
                        let texture = resolve_smd_texture_name(material, scripts.as_ref()).map(|name| {
                            load_cached_tex_mode(&name, mat_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
                        }).unwrap_or(0);
                        let lighting_diffuse = effector_uses_lighting_diffuse(material, scripts.as_ref());
                        let chrome_texture = std::str::from_utf8(material).ok()
                            .and_then(|name| scripts.as_ref()?.get(name))
                            .filter(|tokens| view_weapon_chrome_layer(tokens))
                            .map(|_| {
                                // Nomipmaps applies to every layer. Keep a separate
                                // texture object so world chrome retains its filter.
                                load_cached_tex_mode(b"env/chrome", mat_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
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
                        if !vertices.is_empty() {
                            groups.push(ViewWeaponGroup {
                                bone,
                                cull: std::str::from_utf8(material).ok()
                                    .and_then(|name| scripts.as_ref()?.get(name))
                                    .and_then(|tokens| tokens.windows(3).find(|w|
                                        w[0].eq_ignore_ascii_case("cull") && w[1] == "="))
                                    .map_or(2, |w| match w[2].to_ascii_lowercase().as_str() {
                                        "front" => 0, "back" => 1, _ => 2,
                                    }),
                                texture,
                                chrome_texture,
                                lighting_diffuse,
                                corners: vertices,
                            });
                        }
                    }
                    let animation_file = format!("{basename}.sma");
                    let script_file = format!("{basename}.sms");
                    let action = d.find_relative_file_ci(&["models", basename, &animation_file])
                        .and_then(|path| std::fs::read(path).ok())
                        .and_then(|bytes| crate::renderer::formats::sma::parse_actions(&bytes).ok())
                        .or_else(|| d.find_relative_file_ci(&["models", basename, &script_file])
                            .and_then(|path| std::fs::read_to_string(path).ok())
                            .and_then(|text| crate::renderer::formats::sms_animation::parse_player_actions(&text).ok()))
                        .and_then(|actions| actions.into_iter().next());
                    if !groups.is_empty() { view_model = Some(ViewWeaponModel { mesh: view, action, groups, batch_normals: Default::default() }); }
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
            let flash_nomip = effector_has_nomipmaps(flash_material, scripts.as_ref());
            let flash_texture_id = resolve_smd_texture_name(flash_material, scripts.as_ref())
                .map(|tex_name| {
                    load_cached_tex_mode(&tex_name, flash_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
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
                attachment_cull,
                texture_id: tex_id,
                lighting_diffuse: held_lighting_diffuse,
            });
        }
    }

    let display_name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| map_name.to_string());

    let patch_collision = world_patch_collision(&lit.geometry, &collision, first_node, &metadata.submodels);
    let mut load_simple_smd = |rel: &[&str]| -> Option<LoadedPickupModel> {
        let d = layers?;
        let smd_path = d.find_relative_file_ci(rel)?;
        let smd_bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let smd_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts.as_ref());
        let texture_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
            .map(|tex_name| {
                load_cached_tex_mode(&tex_name, smd_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
            })
            .unwrap_or(0);
        let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts.as_ref());
        let cull_mode = scripts.as_ref()
            .and_then(|index| index.get(std::str::from_utf8(&mesh.default_effector).ok()?))
            .and_then(|tokens| effector_cull_mode(tokens))
            .unwrap_or(2);
        Some(LoadedPickupModel { mesh, texture_id, lighting_diffuse, cull_mode })
    };
    let debris_model = load_simple_smd(&["models", "grenadeDebris.smd"]);
    // g_aClient_gib_media_ids (0x1016da98):
    // Row 0 (human): gib1, gib2, gib9, gib4, gib9, gib4, gib3, gib5
    // Row 1 (lr300): head, body, hand, leg, hand, leg, elbow, shoulder
    let gib_models = [
        "gib1.smd", "gib2.smd", "gib9.smd", "gib4.smd",
        "gib9.smd", "gib4.smd", "gib3.smd", "gib5.smd",
    ]
    .iter()
    .filter_map(|name| load_simple_smd(&["models", "gibs", name]))
    .collect::<Vec<_>>();
    let robot_gib_models = [
        "head.smd", "body.smd", "hand.smd", "leg.smd",
        "hand.smd", "leg.smd", "elbow.smd", "shoulder.smd",
    ]
    .iter()
    .filter_map(|name| load_simple_smd(&["models", "gibs", name]))
    .collect::<Vec<_>>();
    let cartridge_model = load_simple_smd(&["models", "cartridge.smd"]);
    let grenade_model = load_simple_smd(&["models", "level", "grenade.smd"]);
    let rocket_model = load_simple_smd(&["models", "level", "rocket.smd"]);
    if let Some(rocket) = rocket_model.as_ref()
        && let Some(skel) = rocket.mesh.skeleton.as_ref()
        && let Ok(mats) = skel.static_preview_matrices()
    {
        let glow_bone = skel
            .bone_materials
            .iter()
            .position(|m| m.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(b"Rocket_Glow")))
            .or_else(|| skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Joint2")));
        if let Some(idx) = glow_bone
            && let Some(m) = mats.get(idx)
        {
            impact_anims.rocket_glow_offset = [m[12], m[13], m[14]];
        } else if let Some(m) = mats.first() {
            impact_anims.rocket_glow_offset = [m[12], m[13], m[14]];
        }
    }

    let mut load_ctf_flag = |filename: &str, default_color: [f32; 4]| -> Option<LoadedFlagModel> {
        let d = layers?;
        let smd_path = d.find_relative_file_ci(&["models", "level", filename])?;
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

    let smoke_trail_nomip = effector_has_nomipmaps(b"smtrail1_sp", scripts.as_ref());
    let smoke_trail_texture = resolve_smd_texture_name(b"smtrail1_sp", scripts.as_ref())
        .map(|tex_name| {
            load_cached_tex_mode(&tex_name, smoke_trail_nomip, &mut texture_cache, &mut owned_textures, &mut no_mipmaps_textures, &mut upload_texture)
        })
        .unwrap_or(0);

    // RendOGL 20080ad0: startup texture slot 1, flags 0x104000.
    let detail_mask = upload_texture(b"Lens/dot_r").unwrap_or(0);
    if detail_mask != 0 {
        owned_textures.push(detail_mask);
    }
    let fog_texture = if fog_volumes.iter().any(Option::is_some) {
        use crate::renderer::fog::{WIDTH, HEIGHT, generate_fog_rgba};
        upload_clamped_rgba(&generate_fog_rgba(), WIDTH as c_int, HEIGHT as c_int, false).unwrap_or(0)
    } else { 0 };
    if fog_texture != 0 {
        owned_textures.push(fog_texture);
        no_mipmaps_textures.push(fog_texture);
    }
    // RendOGL 20080ad0: startup texture slot 1 (Lens/dot_r, flags 0x104000) is shared
    // between detail masks and dynamic light spot projection (20073200), keeping mipmaps.
    let dlight_spot_texture = if detail_mask != 0 {
        detail_mask
    } else {
        let id = upload_dlight_spot_texture();
        if id != 0 {
            owned_textures.push(id);
        }
        id
    };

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

    // Sample each shared source once, before procedural displacement.
    // Keep a stable owner for the shared simulation even when only a
    // subset of its source textures is visible in the current frame.
    // Equal-sort effectors bind in reverse material registration order.
    // An earlier material may already have cached the same source/procedure
    // pair (CapsulaWaterGreen01 and Water02Green06, for example).
    let registration: HashMap<_, _> = materials.iter().enumerate()
        .filter_map(|(i, m)| m.as_ref().map(|(id, _)| (*id, i))).collect();
    water_procedures.sort_by(|(i, a), (j, b)| a.name.cmp(&b.name)
        .then_with(|| registration.get(j).cmp(&registration.get(i))));
    // 20012600 groups faces by first encounter of each effector name,
    // prepending each face to its group. Lightmap variants therefore
    // register in reverse face order within each group.
    let mut groups = Vec::<Vec<usize>>::new();
    let mut names = HashMap::new();
    for (i, face) in lit.geometry.surfaces.iter().enumerate() {
        let Some(t) = lit.geometry.texture_info.get(face.texture_info as usize) else { continue };
        let group = *names.entry(t.name.to_ascii_lowercase()).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(i);
    }
    let mut next = 0u32;
    // Tessellated faces resolve their effectors during BSP loading
    // (20010d30), before the grouped registration pass.
    let mut groups: Vec<_> = groups.into_iter().map(|group| {
        let t = &lit.geometry.texture_info[lit.geometry.surfaces[group[0]].texture_info as usize];
        let tokens = scripts.as_ref().and_then(|s| s.get(std::str::from_utf8(&t.name).ok()?));
        let tess = tokens.is_some_and(|ts| ts.iter().any(|t| t == "tesssize"));
        let water = tokens.is_some_and(|ts| ts.windows(3).any(|w| w == ["sort", "=", "water"]));
        (tess, water, group)
    }).collect();
    groups.sort_by_key(|(tess, _, _)| !tess);
    for (_, water, group) in groups {
        register_face_variants(&mut next, &group, |i| lit.geometry.surfaces[i].lightmap, |i, rank| {
            queue_faces[i].1 = rank;
            queue_faces[i].3 = water;
        });
    }
    let procedure_ids: std::collections::HashSet<_> = spark_procedures.iter().map(|p| p.0)
        .chain(water_procedures.iter().map(|p| p.0)).collect();
    let procedure_leaves = collision.leaves.iter().enumerate().filter_map(|(i, leaf)| {
        let start = usize::try_from(leaf.first_leaf_face).ok()?;
        let end = start.checked_add(usize::try_from(leaf.leaf_face_count).ok()?)?;
        let mut ids = Vec::new();
        for &face in lit.geometry.leaf_faces.get(start..end)? {
            let Some(&id) = face_textures.get(face) else { continue };
            if procedure_ids.contains(&id) && !ids.contains(&id) {
                ids.push(id);
            }
        }
        (!ids.is_empty()).then_some((i, ids))
    }).collect();
    let colors: HashMap<_, _> = water_procedures.iter().map(|(id, p)| (*id, p.source_rgb())).collect();
    let liquid_colors = materials.iter().enumerate().filter_map(|(i, m)| {
        let (id, _) = m.as_ref()?;
        Some((i, *colors.get(id)?))
    }).collect();
    let mut fog_equal = Vec::new();
    let mut overlay_surfaces = Vec::new();
    let mut detail_surfaces = Vec::new();
    let mut fog_only = Vec::new();
    for (index, surface) in surfaces.iter().enumerate() {
        if surface.overlay.is_some() { overlay_surfaces.push(index); }
        if surface.detail_texture_id != 0 && matches!(surface.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) {
            detail_surfaces.push(index);
        }
        if surface.fog.is_none() { continue; }
        match surface.blend {
            SurfaceBlend::FogOnly => fog_only.push(index),
            SurfaceBlend::Opaque | SurfaceBlend::Cutout
                if surface.mover.is_none() && surface.rotator.is_none() => fog_equal.push(index),
            _ => {}
        }
    }
    let mut map = LoadedMap {
        name: display_name,
        gravity: worldspawn_gravity(&entities),
        movement: MovementSettings::from_worldspawn(&entities),
        surface_count: surfaces.len(),
        fog_equal,
        overlay_surfaces,
        detail_surfaces,
        liquid_colors,
        fog_only,
        surfaces,
        sky,
        fog_texture,
        view_fogs: fog_volumes.into_iter().flatten().collect(),
        owned_textures,
        purple_fire: purple_fire.map(std::cell::RefCell::new),
        blue_fire: blue_fire.map(std::cell::RefCell::new),
        red_fire: red_fire.map(std::cell::RefCell::new),
        spark_procedures: std::cell::RefCell::new(spark_procedures),
        live_spark_rng: Default::default(),
        procedure_leaves,
        queue_faces: lit.geometry.leaf_faces.iter().map(|&i|
            queue_faces.get(i).copied().unwrap_or((usize::MAX, 0, 0, false))).collect(),
        live_spark_start: Default::default(),
        water_procedures: std::cell::RefCell::new(water_procedures),
        lava: lava_procedure.map(std::cell::RefCell::new),
        collision,
        patch_collision,
        first_node,
        spawn_pos: raw_spawn,
        spawn_yaw,
        bot_spawns,
        team_spawns,
        og_dm_spawns,
        og_team_spawns,
        spawn_cursors: std::array::from_fn(|_| std::cell::Cell::new(0)),
        ctf_bases,
        dom_points,
        dom_scores: [0, 0],
        dom_clock: Default::default(),
        dom_commander: Default::default(),
        sv_game_type: "DM".to_string(),
        developer_cvar: 0.0,
        ee_event_queue: Vec::new(),
        bot_patrol_graph: Vec::new(),
        bot_refpoint_clusters: Vec::new(),
        fast_rand_idx: 0,
        triangle_count,
        jumppads,
        teleports: Vec::new(),
        teleporter_sprays: std::cell::RefCell::new(teleporter_sprays),
        teleporter_effect_texture,
        particle_sprays: std::cell::RefCell::new(particle_sprays),
        demo_spray_templates: Default::default(),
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
        has_intermission_candidates: entities.iter().any(|e| e.get("classname").is_some_and(|class| {
            ["info_player_intermission", "info_player_start", "info_player_deathmatch",
             "info_player_team1", "info_player_team2"].iter().any(|name| class.eq_ignore_ascii_case(name))
        })),
        spray_rng: std::cell::RefCell::new(crate::engine::runtime::MsvcrtRandom::seeded(1)),
        spray_alpha: Default::default(),
        last_break_sound: None,
        target_speakers,
        surface_materials,
        surface_material_sounds,
        surface_flags,
        powerup_respawned: false,
        hurts,
        hurt_clock: 0.0,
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
        animated_light_styles,
        base_lightmaps,
        lightmap_ids,
        no_mipmaps_textures,
        style_atlases,
        lightmap_style_refs,
        lightmaps_dirty: std::cell::Cell::new(false),
        last_light_styles_opt: std::cell::Cell::new([true, false]),
        last_lightstyle_tick: std::cell::Cell::new(0),
        breakables,
        debris_model,
        gib_models,
        robot_gib_models,
        cartridge_model,
        grenade_model,
        rocket_model,
        debris_fragments: std::cell::RefCell::new(Vec::new()),
        replay_brass: Vec::new(),
        pending_brass_sounds: std::cell::RefCell::new(Vec::new()),
        pending_gib_sounds: std::cell::RefCell::new(Vec::new()),
        world_effects: std::cell::RefCell::new(Vec::new()),
        curved_effects: std::cell::RefCell::new(Vec::new()),
        screen_blood_until: std::cell::Cell::new(0.0),
        screen_blood_amount: std::cell::Cell::new(5.0),
        screen_blood_offset: std::cell::Cell::new([0.0, 0.0]),
        smoke_trail_texture,
        dlight_spot_texture,
        detail_mask,
        smoke_puffs: std::cell::RefCell::new(Vec::new()),
        last_flare_time: std::cell::Cell::new(0.0),
        corona_frame: Default::default(),
        pickup_models,
        pickup_simple_icons,
        pickups,
        entity_slots: Default::default(),
        torch_model,
        torches,
        trees,
        ctf_flag_models,
        dom_mark_models,
        hand_models,
        local_player_model: None,
        local_player_anim: std::cell::RefCell::new(PlayerAnimState::default()),
        local_player_anim_time: std::cell::Cell::new(-1.0),
        local_player_prev_fire_age: std::cell::Cell::new(None),
        player_corpses: Vec::new(),
        player_corpse_cursor: 0,
        bot_models: Vec::new(),
        bots: Vec::new(),
        visibility,
        light_grid,
        surface_marks: std::cell::RefCell::new(Vec::new()),
        hb_waves: std::cell::RefCell::new(Vec::new()),
        last_time: std::cell::Cell::new(0.0),
        demo_smd_models: HashMap::new(),
        demo_entities: Vec::new(),
    };
    for i in 0..map.pickups.len() {
        let (origin, kind, model_index, drop_to_floor) = {
            let pickup = &map.pickups[i];
            (pickup.origin, pickup.kind, pickup.model_index, pickup.drop_to_floor)
        };
        let mesh = &map.pickup_models[model_index].mesh;
        let (mut min, mut max) = mesh.render_bounds();
        let padding = match kind {
            PickupKind::Health { .. } | PickupKind::Ammo { .. } => [10.0, 10.0, 0.0],
            _ => [16.0; 3],
        };
        for axis in 0..3 {
            min[axis] -= padding[axis];
            max[axis] += padding[axis];
        }
        if matches!(kind, PickupKind::Ammo { .. }) { max[2] = 16.0; }
        map.pickups[i].mins = min;
        map.pickups[i].maxs = max;
        if drop_to_floor {
            let dropped = map.drop_pickup_to_world_and_objects(origin, min, max);
            map.pickups[i].origin = dropped;
        }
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

impl LoadedMap {
    /// Returns whether a demo `.smd` model path has already been attempted/cached.
    pub fn has_demo_smd_model(&self, model_name: &str) -> bool {
        self.demo_smd_models.contains_key(&model_name.to_ascii_lowercase())
    }

    pub fn no_mipmaps_textures(&self) -> &[u32] {
        &self.no_mipmaps_textures
    }

    /// Loads and caches a single recorded demo `.smd` model under `data_dir/models/`.
    /// Any uploaded GL texture is registered in `owned_textures` for automatic cleanup.
    pub fn load_demo_smd_model<F: FnMut(&[u8]) -> Option<u32>>(
        &mut self,
        data_dir: &Path,
        model_name: &str,
        upload_texture: F,
    ) -> bool {
        let layers = crate::engine::custom_maps::DataLayers::single(data_dir.to_path_buf());
        self.load_demo_smd_model_with_layers(&layers, model_name, upload_texture)
    }

    pub fn load_demo_smd_model_with_layers<F: FnMut(&[u8]) -> Option<u32>>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        model_name: &str,
        mut upload_texture: F,
    ) -> bool {
        let key = model_name.to_ascii_lowercase();
        if let Some(existing) = self.demo_smd_models.get(&key) {
            return existing.is_some();
        }
        let mut parts: Vec<&str> = vec!["models"];
        for seg in model_name.split(['/', '\\']) {
            if seg.is_empty() || seg == "." || seg == ".." {
                continue;
            }
            parts.push(seg);
        }
        if parts.len() <= 1 || !key.ends_with(".smd") {
            self.demo_smd_models.insert(key, None);
            return false;
        }
        let scripts = EffectorScriptIndex::scan_directories(&layers.roots).ok();
        if let ["models", dir, file] = parts.as_slice()
            && dir.eq_ignore_ascii_case("players")
            && let Some(stem) = file.get(..file.len().saturating_sub(4))
            && let Some((player, texture)) = super::sim::load_player_model_for_team_layered(
                layers, stem.as_bytes(), false, None, scripts.as_ref(), &mut upload_texture,
            )
        {
            if texture != 0 {
                self.owned_textures.push(texture);
                if effector_has_nomipmaps(&player.model.mesh.default_effector, scripts.as_ref())
                    && !self.no_mipmaps_textures.contains(&texture)
                {
                    self.no_mipmaps_textures.push(texture);
                }
            }
            self.demo_smd_models.insert(key, Some(super::DemoModel::Player(player)));
            return true;
        }
        let loaded = layers.find_relative_file_ci(&parts)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())
            .map(|mut mesh| {
                mesh.prepare_rigid_player_preview();
                let texture_id = resolve_smd_texture_name(&mesh.default_effector, scripts.as_ref())
                    .and_then(|tex_name| upload_texture(&tex_name))
                    .unwrap_or(0);
                if texture_id != 0 {
                    self.owned_textures.push(texture_id);
                    if effector_has_nomipmaps(&mesh.default_effector, scripts.as_ref())
                        && !self.no_mipmaps_textures.contains(&texture_id)
                    {
                        self.no_mipmaps_textures.push(texture_id);
                    }
                }
                let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts.as_ref());
                LoadedPickupModel { mesh, texture_id, lighting_diffuse, cull_mode: 2 }
            });
        let ok = loaded.is_some();
        self.demo_smd_models.insert(key, loaded.map(super::DemoModel::Rigid));
        ok
    }
}

fn register_face_variants(next: &mut u32, faces: &[usize], lightmap: impl Fn(usize) -> i32,
                          mut assign: impl FnMut(usize, u32)) {
    let mut variants = HashMap::new();
    for &i in faces.iter().rev() {
        let rank = variants.entry(lightmap(i)).or_insert_with(|| {
            *next += 1;
            *next
        });
        assign(i, *rank);
    }
}

#[test]
fn face_variants_register_in_reverse_and_share_only_within_effector() {
    let mut next = 0;
    let mut ranks = [0; 5];
    for group in [&[0, 2, 3, 4][..], &[1][..]] {
        register_face_variants(&mut next, group, |i| [4, 4, 5, 4, -1][i],
            |i, rank| ranks[i] = rank);
    }
    assert_eq!(ranks, [2, 4, 3, 2, 1]);
}

// Fixed RGB generators supply byte colors to the vertex batch. Alpha has
// its own generator and may be replaced per vertex (e.g. VertDecay).
fn wall_tint(mut tint: [f32; 4], mode: ShaderColorMode, alpha: ShaderColorMode) -> [f32; 4] {
    // RgbGen Fixed can supply the fourth component without AlphaGen.
    if matches!(alpha, ShaderColorMode::Fixed)
        || matches!((mode, alpha), (ShaderColorMode::Fixed, ShaderColorMode::Identity))
    {
        tint[3] = f32::from((tint[3] * 255.0) as u8) / 255.0;
    }
    if matches!(mode, ShaderColorMode::Fixed) {
        for channel in &mut tint[..3] {
            *channel = f32::from((*channel * 255.0) as u8) / 255.0;
        }
    }
    tint
}

#[test]
fn fixed_wall_rgb_truncates_before_modulation() {
    let tint = [0.1, 0.5, 0.07, 0.75];
    use ShaderColorMode::{Fixed, Identity};
    assert_eq!(wall_tint(tint, Fixed, Identity), [25.0 / 255.0, 127.0 / 255.0, 17.0 / 255.0, 191.0 / 255.0]);
    assert_eq!(wall_tint(tint, Identity, Identity), tint);
    assert_eq!(wall_tint(tint, Identity, Fixed), [0.1, 0.5, 0.07, 191.0 / 255.0]);
}

fn unbind_lava_sources(
    materials: &mut [Option<(u32, SurfaceBlend)>],
    textures: &HashMap<Vec<u8>, u32>,
    procedures: &HashMap<(Vec<u8>, &'static str), u32>,
) {
    for ((source, procedure), &id) in procedures {
        if *procedure != "water::lava01" || id == 0 { continue; }
        let Some(&ordinary) = textures.get(source) else { continue };
        if ordinary == id { continue; }
        for (texture, _) in materials.iter_mut().flatten() {
            if *texture == ordinary { *texture = 0; }
        }
    }
}

#[test]
fn shared_lava_source_keeps_procedure_and_blend() {
    let mut materials = [Some((7, SurfaceBlend::Alpha(1.0))), None, Some((8, SurfaceBlend::Opaque))];
    let textures = HashMap::from([(b"liquids/lava01".to_vec(), 7)]);
    let mut procedures = HashMap::new();
    unbind_lava_sources(&mut materials, &textures, &procedures);
    assert_eq!(materials[0], Some((7, SurfaceBlend::Alpha(1.0))));
    procedures.insert((b"liquids/lava01".to_vec(), "water::lava01"), 8);
    unbind_lava_sources(&mut materials, &textures, &procedures);
    assert_eq!(materials, [Some((0, SurfaceBlend::Alpha(1.0))), None, Some((8, SurfaceBlend::Opaque))]);
}

