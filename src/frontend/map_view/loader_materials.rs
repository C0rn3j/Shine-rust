//! Material classification, procedural fire/water/lava uploaders, and flare parsing.

use std::os::raw::c_int;
use std::path::{Path, PathBuf};

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::{
    additive_wall_sequence, cutout_wall_script, direct_wall_texture_name,
    environment_wall_script, fallback_wall_script_texture,
    first_frame_environment_wall_sequence, first_frame_wall_sequence,
    flare_wall_script_base, invisible_clip_wall_script, lava_wall_preview,
    layered_wreck_wall_script, lightflow_wall_preview, lighting_n10_layers,
    lighting_n11_script, normalize_archive_texture_name, translucent_glass_wall_script,
    wall_effect_spec, wall_script_texture, FallbackWallBlend, WallAlphaFunc, WallEffectBlend,
};

use super::gl::*;
use super::types::*;

#[test]
fn shipped_waving_cutouts_keep_their_alpha_test() {
    let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&dir)).unwrap();
    for color in ["Pink", "Purple", "Blue", "Green", "Yellow"] {
        for suffix in ["", "Dirt", "DirtHole"] {
            let name = format!("Flag{color}{suffix}");
            let (_, blend) = classify_material(name.as_bytes(), 0, Some(&scripts)).unwrap();
            let expected = if suffix == "DirtHole" { SurfaceBlend::Cutout } else { SurfaceBlend::Opaque };
            assert_eq!(blend, expected, "{name}");
        }
    }
}

pub(super) fn fallback_script_texture(tokens: &[String]) -> Option<(Vec<u8>, SurfaceBlend)> {
    let (name, blend) = fallback_wall_script_texture(tokens)?;
    Some((name, match blend {
        FallbackWallBlend::Opaque => SurfaceBlend::Opaque,
        FallbackWallBlend::Alpha(alpha) => SurfaceBlend::Alpha(alpha),
        FallbackWallBlend::Additive => SurfaceBlend::Additive,
        FallbackWallBlend::AdditiveAlpha => SurfaceBlend::AdditiveAlpha,
    }))
}

// The material gate is deliberately exact: unknown modifiers use fallback.
pub(super) fn purple_floor_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", "nospots", ")", "layer", "0", "(", "map", "=",
        "test/purplegradient05", "procedure", "=", "hellfire05", ")"])
}

pub(super) fn blue_ctf_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=",
        "test/bluegradient1", "procedure", "=", "ctf_base", ")"])
}

pub(super) fn red_ctf_script(tokens: &[String]) -> bool {
    let words: Vec<&str> = tokens.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["shinemap", "(", "nolightmap", ")", "params", "(",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=",
        "test/redgradient1", "procedure", "=", "ctf_base", ")"])
}

pub(super) fn upload_ctf_fire(layers: &crate::engine::custom_maps::DataLayers, palette_name: &[u8]) -> Option<(u32, crate::renderer::fire::DeskFire, u32)> {
    let textures = layers.find_relative_dirs_ci(&["Textures"]);
    let source = crate::renderer::formats::resource::load_named_texture_source_from_dirs(
        &textures, palette_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let script = std::fs::read(layers.find_relative_file_ci(&["Effectors", "basic", "spark_procedures.ses"])?).ok()?;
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

pub(super) fn upload_purple_floor(layers: &crate::engine::custom_maps::DataLayers) -> Option<(u32, crate::renderer::fire::PurpleFloorFire)> {
    let textures = layers.find_relative_dirs_ci(&["Textures"]);
    let source = crate::renderer::formats::resource::load_named_texture_source_from_dirs(
        &textures, b"test/purplegradient05", 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let path = layers.find_relative_file_ci(&["Effectors", "basic", "spark_procedures.ses"])?;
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

pub(super) fn upload_spark_procedure(
    layers: &crate::engine::custom_maps::DataLayers,
    tex_name: &[u8],
    proc_name: &str,
) -> Option<(u32, crate::renderer::fire::GenericSparkFire)> {
    let textures = layers.find_relative_dirs_ci(&["Textures"]);
    let source = crate::renderer::formats::resource::load_named_texture_source_from_dirs(
        &textures, tex_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let path = layers.find_relative_file_ci(&["Effectors", "basic", "spark_procedures.ses"])?;
    let script = std::fs::read(path).ok()?;
    let indexed = source.indexed?;
    let mut fire = crate::renderer::fire::GenericSparkFire::from_named_script(
        &script, proc_name, indexed.palette)?;
    fire.initialize_pixels(&indexed.indices);
    fire.source_name = tex_name.to_ascii_lowercase();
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

/// Resolve the heightmap texture name from a `<name>_bump` effector script (`TexType = Bump`).
/// When `Map = $AutoPic` (e.g. `BumpDetect = Intensity`), uses the preceding layer's diffuse
/// `Map` texture (matching OG `EffectorCompileLayer` `0x2003ced0`), falling back to `name`.
#[cfg(test)]
pub(super) fn bump_layer_texture_name(name: &str, scripts: &EffectorScriptIndex) -> Option<Vec<u8>> {
    let bump_key = format!("{name}_bump");
    let tokens = scripts.get(&bump_key)?;
    let mut prev_layer_map: Option<Vec<u8>> = None;
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("layer") {
            let open = if tokens.get(i + 1).map(String::as_str) == Some("(") { i + 1 } else { i + 2 };
            if open >= tokens.len() || tokens[open] != "(" {
                i += 1;
                continue;
            }
            let mut depth = 0usize;
            let mut end = None;
            for (idx, tok) in tokens.iter().enumerate().skip(open) {
                if tok == "(" { depth += 1; }
                else if tok == ")" {
                    depth -= 1;
                    if depth == 0 { end = Some(idx); break; }
                }
            }
            let Some(end) = end else { break };
            let body = &tokens[open + 1..end];
            let map_val = body.windows(3).find_map(|w| {
                (w[0].eq_ignore_ascii_case("map") && w[1] == "=").then(|| w[2].as_str())
            });
            let is_bump = body.windows(3).any(|w| {
                w[0].eq_ignore_ascii_case("textype")
                    && w[1] == "="
                    && w[2].eq_ignore_ascii_case("bump")
            });
            if is_bump {
                let fallback = || {
                    prev_layer_map
                        .clone()
                        .unwrap_or_else(|| name.replace('\\', "/").to_ascii_lowercase().into_bytes())
                };
                return match map_val {
                    Some(m) if m.eq_ignore_ascii_case("$autopic") => Some(fallback()),
                    Some(m) if m.eq_ignore_ascii_case("$autoproc") || m.eq_ignore_ascii_case("none") => None,
                    Some(m) => Some(m.replace('\\', "/").to_ascii_lowercase().into_bytes()),
                    None => body.windows(3).any(|w| {
                        w[0].eq_ignore_ascii_case("bumpdetect")
                            && w[1] == "="
                            && w[2].eq_ignore_ascii_case("intensity")
                    }).then(fallback),
                };
            }
            if let Some(m) = map_val
                && !m.starts_with('$')
                && !m.eq_ignore_ascii_case("none")
            {
                prev_layer_map = Some(m.replace('\\', "/").to_ascii_lowercase().into_bytes());
            }
            i = end + 1;
        } else {
            i += 1;
        }
    }
    None
}

/// Convert RGBA heightmap pixels into a renormalized tangent-space normal map mip chain,
/// matching OG `RendOGL.dll` `BuildHeightmapNormalVectorMipChain` (`0x2006cd80`) and
/// `BuildAndUploadHeightmapNormalTexture` (`0x2006d6f0`, `GL_RGB8` encoding).
#[cfg(test)]
pub(super) fn build_heightmap_normal_mip_chain(
    width: usize,
    height: usize,
    rgba: &[u8],
) -> Option<Vec<(usize, usize, Vec<u8>)>> {
    if width < 2 || height < 2 || rgba.len() < width * height * 4 {
        return None;
    }
    let h_at = |x: usize, y: usize| -> f32 {
        let idx = (y * width + x) * 4;
        ((rgba[idx] as u32 + rgba[idx + 1] as u32 + rgba[idx + 2] as u32) / 3) as f32
    };
    let aspect = (width as f32) / (height as f32);
    let (sx, sy, sz) = if aspect >= 1.0 {
        (aspect, 1.0, 1.0)
    } else {
        (1.0, 1.0 / aspect, 1.0)
    };
    let mut normals = vec![[0.0f32, 0.0, 1.0]; width * height];
    if width > 2 && height > 2 {
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let dx = (h_at(x + 1, y) - h_at(x - 1, y)) * (1.0 / 255.0) * -2.0 * sx;
                let dy = (h_at(x, y + 1) - h_at(x, y - 1)) * (1.0 / 255.0) * -2.0 * sy;
                let dz = 4.0 * sz;
                let len = (dx * dx + dy * dy + dz * dz).sqrt();
                normals[y * width + x] = if len > 1e-5 {
                    [dx / len, dy / len, dz / len]
                } else {
                    [dx, dy, dz]
                };
            }
        }
    }
    // Edge copy matching 0x2006cd80.
    for x in 0..width {
        normals[x] = normals[width + x];
        normals[(height - 1) * width + x] = normals[(height - 2) * width + x];
    }
    for y in 0..height {
        normals[y * width] = normals[y * width + 1];
        normals[y * width + width - 1] = normals[y * width + width - 2];
    }

    let encode_level = |vecs: &[[f32; 3]]| -> Vec<u8> {
        let mut out = Vec::with_capacity(vecs.len() * 4);
        for n in vecs {
            out.push((n[0] * 127.0 + 128.0).clamp(0.0, 255.0) as u8);
            out.push((n[1] * 127.0 + 128.0).clamp(0.0, 255.0) as u8);
            out.push((n[2] * 127.0 + 128.0).clamp(0.0, 255.0) as u8);
            out.push(255);
        }
        out
    };

    let mut levels = vec![(width, height, encode_level(&normals))];
    if width.is_power_of_two() && height.is_power_of_two() {
        let mut cur_w = width;
        let mut cur_h = height;
        let mut cur = normals;
        while cur_w > 1 || cur_h > 1 {
            let next_w = (cur_w / 2).max(1);
            let next_h = (cur_h / 2).max(1);
            let mut next = vec![[0.0f32, 0.0, 1.0]; next_w * next_h];
            for y in 0..next_h {
                let sy0 = (y * 2).min(cur_h - 1);
                let sy1 = (sy0 + 1).min(cur_h - 1);
                for x in 0..next_w {
                    let sx0 = (x * 2).min(cur_w - 1);
                    let sx1 = (sx0 + 1).min(cur_w - 1);
                    let n00 = cur[sy0 * cur_w + sx0];
                    let n10 = cur[sy0 * cur_w + sx1];
                    let n01 = cur[sy1 * cur_w + sx0];
                    let n11 = cur[sy1 * cur_w + sx1];
                    let sum = [
                        n00[0] + n10[0] + n01[0] + n11[0],
                        n00[1] + n10[1] + n01[1] + n11[1],
                        n00[2] + n10[2] + n01[2] + n11[2],
                    ];
                    let len = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
                    next[y * next_w + x] = if len > 1e-5 {
                        [sum[0] / len, sum[1] / len, sum[2] / len]
                    } else {
                        [0.0, 0.0, 1.0]
                    };
                }
            }
            levels.push((next_w, next_h, encode_level(&next)));
            cur_w = next_w;
            cur_h = next_h;
            cur = next;
        }
    }
    Some(levels)
}

/// Convert RGBA heightmap pixels into tangent-space unsigned normal map RGBA8 bytes, matching
/// OG `RendOGL.dll` `BuildHeightmapNormalVectorMipChain` (0x2006cd80) and
/// `BuildAndUploadHeightmapNormalTexture` (0x2006d6f0, `GL_RGB8` path).
#[cfg(test)]
pub(super) fn build_heightmap_normal_rgba(width: usize, height: usize, rgba: &[u8]) -> Option<Vec<u8>> {
    build_heightmap_normal_mip_chain(width, height, rgba)
        .and_then(|mut levels| levels.drain(..1).next().map(|(_, _, data)| data))
}

pub(super) fn upload_water_procedure(
    layers: &crate::engine::custom_maps::DataLayers,
    tex_name: &[u8],
    proc_name: &str,
) -> Option<(u32, crate::renderer::water::WaterProcedure)> {
    let textures = layers.find_relative_dirs_ci(&["Textures"]);
    let source = crate::renderer::formats::resource::load_named_texture_source_from_dirs(
        &textures, tex_name, 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let lower = proc_name.to_ascii_lowercase();
    let candidates: Vec<String> = if lower.contains("::") {
        vec![lower]
    } else {
        vec![format!("water::{lower}"), format!("waterphong::{lower}")]
    };
    let mut water = None;
    'outer: for script_name in ["special_procedures.ses", "liquid_procedures.ses", "liquid_procedures_bump.ses"] {
        let Some(path) = layers.find_relative_file_ci(&["Effectors", "basic", script_name]) else {
            continue;
        };
        let Ok(script) = std::fs::read(path) else {
            continue;
        };
        for cand in &candidates {
            if let Some(inst) = crate::renderer::water::WaterProcedure::from_named_script(
                &script, cand, source.width, source.height, &source.pixels,
            ) {
                water = Some(inst);
                break 'outer;
            }
        }
    }
    let mut water = water?;
    water.source_name = tex_name.to_ascii_lowercase();
    if let Some(indexed) = source.indexed { water.set_indices(indexed.indices); }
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

pub(super) fn generic_spark_proc_spec(tokens: &[String]) -> Option<(Vec<u8>, &'static str)> {
    let map_tex = tokens
        .windows(3)
        .find(|w| w[0] == "map" && w[1] == "=")
        .and_then(|w| normalize_archive_texture_name(w[2].as_bytes()));
    for w in tokens.windows(3) {
        if w[0] == "procedure" && w[1] == "=" {
            let (default_tex, proc_name): (&[u8], &'static str) = match w[2].as_str() {
                "monitornoise" => (b"test/graygradient", "sparks::monitornoise"),
                "ctf_base" => (b"test/redgradient1", "sparks::ctf_base"),
                "hellfire01" => (b"test/firegradient01", "sparks::hellfire01"),
                "hellfire02" => (b"test/firegradient02", "sparks::hellfire02"),
                "hellfire03" => (b"test/firegradient03", "sparks::hellfire03"),
                "hellfire04" => (b"test/firegradient04", "sparks::hellfire04"),
                "hellfire05" => (b"test/firegradient05", "sparks::hellfire05"),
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

pub(super) fn water_proc_spec(tokens: &[String]) -> Option<(Vec<u8>, &'static str)> {
    let mut current_map: Option<Vec<u8>> = None;
    for w in tokens.windows(3) {
        if w[0] == "map" && w[1] == "=" {
            if w[2] != "$lightmap" {
                if let Some(tex) = normalize_archive_texture_name(w[2].as_bytes()) {
                    current_map = Some(tex);
                }
            }
        } else if w[0] == "procedure" && w[1] == "=" {
            let proc_name: &'static str = match w[2].as_str() {
                "pacific01" => "water::pacific01",
                "pacific02" => "water::pacific02",
                "lightrain01" => "water::lightrain01",
                "heavyrain01" => "water::heavyrain01",
                "proforpool01" => "water::proforpool01",
                "swamp01" => "water::swamp01",
                "noisy01" => "water::noisy01",
                "noisy02" => "water::noisy02",
                "lava01" => "water::lava01",
                "pattern01" => "water::pattern01",
                "pacific01_bump" => "waterphong::pacific01_bump",
                "pacific02_bump" => "waterphong::pacific02_bump",
                "lightrain01_bump" => "waterphong::lightrain01_bump",
                "heavyrain01_bump" => "waterphong::heavyrain01_bump",
                "swamp01_bump" => "waterphong::swamp01_bump",
                "noisy01_bump" => "waterphong::noisy01_bump",
                "noisy02_bump" => "waterphong::noisy02_bump",
                _ => continue,
            };
            if let Some(map_tex) = current_map {
                return Some((map_tex, proc_name));
            }
        }
    }
    None
}

pub(super) fn upload_lava(layers: &crate::engine::custom_maps::DataLayers) -> Option<(u32, crate::renderer::lava::LavaPreview)> {
    let textures = layers.find_relative_dirs_ci(&["Textures"]);
    let source = crate::renderer::formats::resource::load_named_texture_source_from_dirs(
        &textures, b"liquids/lava01", 64 * 1024 * 1024, 4 * 1024 * 1024).ok()?;
    let script = std::fs::read(layers.find_relative_file_ci(&["Effectors", "basic", "liquid_procedures.ses"])?).ok()?;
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

pub(super) fn is_editor_utility_texture(name: &[u8]) -> bool {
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

pub(crate) fn pickup_spec_for_classname(classname: &str) -> Option<(&'static str, PickupKind)> {
    match classname.to_ascii_lowercase().as_str() {
        "item_health_small" => Some(("level/health10.smd", PickupKind::Health { amount: 10, overheal: false })),
        "item_health" => Some(("level/health25.smd", PickupKind::Health { amount: 25, overheal: false })),
        "item_health_large" => Some(("level/health50.smd", PickupKind::Health { amount: 50, overheal: false })),
        "item_health_mega" => Some(("level/health100.smd", PickupKind::Health { amount: 100, overheal: true })),
        "item_armor_jacket" | "item_armor_shard" => {
            Some(("level/armor_kevlar.smd", PickupKind::Armor { amount: 25, max_armor: 200 }))
        }
        "item_armor_combat" => Some(("level/armor_kevlar.smd", PickupKind::Armor { amount: 50, max_armor: 200 })),
        "item_armor_body" => Some(("level/armor_titanium.smd", PickupKind::Armor { amount: 100, max_armor: 200 })),
        "weapon_pistol" => Some(("level/pistol.smd", PickupKind::Weapon { weapon_idx: 0, ammo_amount: 0 })),
        "weapon_machinegun" => Some(("level/machinegun.smd", PickupKind::Weapon { weapon_idx: 1, ammo_amount: 50 })),
        "weapon_shotgun" => Some(("level/shotgun.smd", PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 })),
        "weapon_grenadelauncher" => Some(("level/glauncher.smd", PickupKind::Weapon { weapon_idx: 3, ammo_amount: 6 })),
        "weapon_railgun" | "weapon_rifle" => Some(("level/rifle.smd", PickupKind::Weapon { weapon_idx: 4, ammo_amount: 5 })),
        "weapon_rocketlauncher" => Some(("level/rlauncher.smd", PickupKind::Weapon { weapon_idx: 5, ammo_amount: 5 })),
        "weapon_hyperblaster" => Some(("level/hyperblaster.smd", PickupKind::Weapon { weapon_idx: 6, ammo_amount: 50 })),
        "weapon_elektra" => Some(("level/elektra.smd", PickupKind::Weapon { weapon_idx: 7, ammo_amount: 50 })),
        "weapon_supersonic" | "weapon_bfg" => Some(("level/supersonic.smd", PickupKind::Weapon { weapon_idx: 8, ammo_amount: 100 })),
        "ammo_bullets" => Some(("level/ammob1.smd", PickupKind::Ammo { weapon_idx: 1, amount: 50 })),
        "ammo_shells" => Some(("level/ammob2.smd", PickupKind::Ammo { weapon_idx: 2, amount: 10 })),
        "ammo_slugs" | "ammo_nails" => Some(("level/ammob3.smd", PickupKind::Ammo { weapon_idx: 4, amount: 5 })),
        "ammo_grenades" => Some(("level/gbox.smd", PickupKind::Ammo { weapon_idx: 3, amount: 6 })),
        "ammo_rockets" => Some(("level/rbox.smd", PickupKind::Ammo { weapon_idx: 5, amount: 5 })),
        "ammo_cells" => Some(("level/cells.smd", PickupKind::Ammo { weapon_idx: 6, amount: 50 })),
        "ammo_elektra" => Some(("level/ete_pack.smd", PickupKind::Ammo { weapon_idx: 7, amount: 50 })),
        "item_quad" | "item_fatality" => Some(("level/fatality.smd", PickupKind::Powerup(PowerupKind::Fatality))),
        "item_protector" => Some(("level/protector.smd", PickupKind::Powerup(PowerupKind::Protector))),
        "item_boomerang" => Some(("level/boomerang.smd", PickupKind::Powerup(PowerupKind::Boomer))),
        "item_pack" => Some(("level/ete_pack.smd", PickupKind::Powerup(PowerupKind::Pack))),
        "item_medipack" => Some(("level/mediKit.smd", PickupKind::Medipack)),
        _ => None,
    }
}

pub(super) fn find_relative_file_ci(root: &Path, rel_parts: &[&str]) -> Option<PathBuf> {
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

/// Reads `<subdir>/<stem>.7z` when present (preferring it over `<stem>.map`),
/// falling back to `<subdir>/<stem>.map`. Paths are matched case-insensitively.
fn read_map_or_7z_ci_entry(
    root: &Path,
    subdir: &str,
    stem: &str,
) -> Option<(PathBuf, u64, Option<std::time::SystemTime>, std::sync::Arc<[u8]>)> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::SystemTime;

    type CacheKey = (PathBuf, u64, Option<SystemTime>);
    static CACHE: OnceLock<Mutex<HashMap<CacheKey, Arc<[u8]>>>> = OnceLock::new();

    let stat_key = |path: &Path| -> Option<CacheKey> {
        let meta = std::fs::metadata(path).ok()?;
        Some((path.to_path_buf(), meta.len(), meta.modified().ok()))
    };
    let archive_name = format!("{stem}.7z");
    if let Some(archive_path) = find_relative_file_ci(root, &[subdir, &archive_name])
        && let Some(key) = stat_key(&archive_path)
    {
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock()
            && let Some(bytes) = guard.get(&key)
        {
            return Some((key.0, key.1, key.2, Arc::clone(bytes)));
        }
        if let Ok(file) = std::fs::File::open(&archive_path)
            && let Ok(mut archive) =
                sevenz_turbo::ArchiveReader::new(file, sevenz_turbo::Password::empty())
        {
            let mut extracted = None;
            let _ = archive.for_each_entries(|entry, reader| {
                if !entry.is_directory() && extracted.is_none() {
                    let entry_name = entry.name().replace('\\', "/");
                    let filename = entry_name.rsplit('/').next().unwrap_or(&entry_name);
                    if filename.to_ascii_lowercase().ends_with(".map") {
                        let mut buf = Vec::new();
                        reader.read_to_end(&mut buf)?;
                        extracted = Some(buf);
                        return Ok(false);
                    }
                }
                Ok(true)
            });
            if let Some(buf) = extracted {
                let arc: Arc<[u8]> = Arc::from(buf);
                if let Ok(mut guard) = cache.lock() {
                    guard.insert(key.clone(), Arc::clone(&arc));
                }
                return Some((key.0, key.1, key.2, arc));
            }
        }
    }
    let map_name = format!("{stem}.map");
    let path = find_relative_file_ci(root, &[subdir, &map_name])?;
    let key = stat_key(&path)?;
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(bytes) = guard.get(&key)
    {
        return Some((key.0, key.1, key.2, Arc::clone(bytes)));
    }
    let buf = std::fs::read(&path).ok()?;
    let arc: Arc<[u8]> = Arc::from(buf);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key.clone(), Arc::clone(&arc));
    }
    Some((key.0, key.1, key.2, arc))
}

#[cfg(test)]
pub(super) fn read_map_or_7z_ci(root: &Path, subdir: &str, stem: &str) -> Option<Vec<u8>> {
    read_map_or_7z_ci_entry(root, subdir, stem).map(|(_, _, _, arc)| arc.to_vec())
}

/// Reads `<subdir>/<stem>.{7z,map}` from the highest-priority layer in `layers`,
/// returning its stat-validated cache key alongside shared bytes.
pub(super) fn read_map_or_7z_ci_layered_arc(
    layers: &crate::engine::custom_maps::DataLayers,
    subdir: &str,
    stem: &str,
) -> Option<(PathBuf, u64, Option<std::time::SystemTime>, std::sync::Arc<[u8]>)> {
    for root in &layers.roots {
        if let Some(entry) = read_map_or_7z_ci_entry(root, subdir, stem) {
            return Some(entry);
        }
    }
    None
}

/// Reads `<subdir>/<stem>.{7z,map}` from the highest-priority layer in `layers`.
#[cfg(test)]
pub(super) fn read_map_or_7z_ci_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    subdir: &str,
    stem: &str,
) -> Option<Vec<u8>> {
    read_map_or_7z_ci_layered_arc(layers, subdir, stem).map(|(_, _, _, arc)| arc.to_vec())
}

pub(super) fn resolve_smd_texture_name(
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

pub(super) fn effector_cull_mode(tokens: &[String]) -> Option<u8> {
    tokens.windows(3).find_map(|w| {
        if !w[0].eq_ignore_ascii_case("cull") || w[1] != "=" {
            return None;
        }
        match w[2].to_ascii_lowercase().as_str() {
            "front" => Some(0),
            "back" => Some(1),
            "twosided" | "disable" | "none" => Some(2),
            _ => None,
        }
    })
}

/// Returns `true` if the effector script specifies `RgbGen = LightingDiffuse` or
/// `DynLightingDiffuse` on any layer, matching `RendOGL` `RenderSortedSurfaceRange`
/// (`0x200747d0` flag `0x8000000`) and `GenerateShaderStageVertexColors` (`0x2004a2d0`
/// default `rgb_gen_mode == 0` -> `0xffffffff`).
pub(super) fn effector_uses_lighting_diffuse(
    effector_name: &[u8],
    scripts: Option<&EffectorScriptIndex>,
) -> bool {
    let Some(tokens) = scripts.and_then(|idx| {
        std::str::from_utf8(effector_name).ok().and_then(|s| idx.get(s))
    }) else {
        return false;
    };
    let mut i = 0;
    while i + 2 < tokens.len() {
        if tokens[i].eq_ignore_ascii_case("rgbgen")
            && tokens[i + 1] == "="
            && (tokens[i + 2].eq_ignore_ascii_case("lightingdiffuse")
                || tokens[i + 2].eq_ignore_ascii_case("dynlightingdiffuse"))
        {
            return true;
        }
        i += 1;
    }
    false
}

/// Returns `true` if the effector script specifies `Nomipmaps`.
pub(super) fn effector_has_nomipmaps(
    effector_name: &[u8],
    scripts: Option<&EffectorScriptIndex>,
) -> bool {
    scripts
        .and_then(|idx| std::str::from_utf8(effector_name).ok().and_then(|s| idx.get(s)))
        .is_some_and(|tokens| tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps")))
}

// Player materials are named <model>_<skin>0; model names can contain underscores.
// Only select an actual scripted team material, so custom models keep their default.
pub(super) fn player_team_texture_name(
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

pub(super) fn classify_material(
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
        if let Some(layers) = lighting_n10_layers(tokens)
            && let Some(first) = layers.into_iter().next()
        {
            return Some((first.name, SurfaceBlend::Additive));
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
        if let Some((frames, _)) = additive_wall_sequence(tokens)
            && let Some(first) = frames.into_iter().next()
        {
            return Some((first, SurfaceBlend::Additive));
        }
        if let Some(spec) = wall_effect_spec(tokens) {
            let blend = match spec.blend {
                WallEffectBlend::Opaque if spec.alpha_func == Some(WallAlphaFunc::Ge128) => SurfaceBlend::Cutout,
                WallEffectBlend::Opaque => SurfaceBlend::Opaque,
                WallEffectBlend::DstColorSrcAlpha => return None, // extra layers only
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
pub(super) fn recognized_wall_uses_lightmap(tokens: &[String]) -> Option<bool> {
    if lighting_n10_layers(tokens).is_some() || lighting_n11_script(tokens).is_some() {
        return Some(false);
    }
    wall_script_texture(tokens).map(|t| t.use_lightmap)
        .or_else(|| layered_wreck_wall_script(tokens).map(|w| w.use_lightmap))
        .or_else(|| environment_wall_script(tokens).map(|(base, _)| base.use_lightmap))
        .or_else(|| cutout_wall_script(tokens).map(|t| t.use_lightmap))
        .or_else(|| flare_wall_script_base(tokens).map(|t| t.use_lightmap))
        .or_else(|| first_frame_wall_sequence(tokens).map(|t| t.use_lightmap))
        .or_else(|| first_frame_environment_wall_sequence(tokens).map(|(base, _)| base.use_lightmap))
        .or_else(|| wall_effect_spec(tokens).map(|w| w.use_lightmap))
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParsedFlareSpec {
    pub(super) texture: Vec<u8>,
    pub(super) scale: f32,
    pub(super) color: [f32; 3],
    pub(super) offset: f32,
    pub(super) emit_point: bool,
    pub(super) light_style: Option<i32>,
    pub(super) no_break: bool,
}

pub(super) fn parse_flare_block(tokens: &[String]) -> Option<&[String]> {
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

pub(super) fn parse_surface_flare(tokens: &[String], scripts: &EffectorScriptIndex) -> Option<ParsedFlareSpec> {
    let block = parse_flare_block(tokens)?;
    let mut flare_name: Option<&str> = None;
    let mut base_color: Option<[f32; 3]> = None;
    let mut color_scale = 1.0f32;
    let mut offset = 0.0f32;
    // Both constructors set +0x3c to 1 (2003f2d4, 200400f5).
    let mut emit_point = true;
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
                    match block.get(i + 2).map(String::as_str) {
                        Some("poly") => emit_point = false,
                        Some("point") => emit_point = true,
                        _ => {}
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
#[cfg(test)]
pub(super) fn fixed_corona_color(tokens: &[String], scripts: &EffectorScriptIndex) -> Option<[f32; 3]> {
    flare_wall_script_base(tokens)?;
    parse_surface_flare(tokens, scripts).map(|spec| spec.color)
}

#[cfg(test)]
mod map_7z_tests {
    use super::read_map_or_7z_ci;
    use std::path::Path;

    #[test]
    fn prefers_7z_and_matches_original_map_bytes() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let data = Path::new(&data);
        let orig_script = std::fs::read(data.join("Scripts/mario.map")).unwrap();
        let loaded_script = read_map_or_7z_ci(data, "Scripts", "mario").unwrap();
        assert_eq!(loaded_script, orig_script);

        let orig_nav = std::fs::read(data.join("BotMaps/af_rmp.map")).unwrap();
        let loaded_nav = read_map_or_7z_ci(data, "BotMaps", "af_rmp").unwrap();
        assert_eq!(loaded_nav, orig_nav);

        // Verify .7z wins over a differing .map in an isolated temp dir.
        let tmp = std::env::temp_dir().join(format!("shine_map_7z_test_{}", std::process::id()));
        let sub = tmp.join("Scripts");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::copy(data.join("Scripts/mario.7z"), sub.join("mario.7z")).unwrap();
        std::fs::write(sub.join("mario.map"), b"dummy-map-should-not-win").unwrap();
        assert_eq!(read_map_or_7z_ci(&tmp, "Scripts", "mario").unwrap(), orig_script);

        // Verify fallback to .map when .7z does not exist.
        std::fs::remove_file(sub.join("mario.7z")).unwrap();
        assert_eq!(
            read_map_or_7z_ci(&tmp, "Scripts", "mario").unwrap(),
            b"dummy-map-should-not-win"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

