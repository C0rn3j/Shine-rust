mod demo_models;
mod helpers;
mod impact_anims;
mod materials;
mod models;
mod world_effects;

use std::collections::HashMap;
use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::lightmap;
use crate::renderer::formats::resource::ShaderColorMode;
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::LitGeometry;

use super::types::*;
pub(super) use super::loader_entities::*;
pub(super) use super::loader_materials::*;
use super::*;
pub use helpers::{find_map_file_ci, parse_spawn_point};
use helpers::upload_clamped_rgba;
#[cfg(test)]
pub(super) use helpers::{parse_map_effect_flares, parse_pipe_delimited_light_style};
pub(super) use helpers::{
    assign_decay_group_maxima, flare_fade_factor, light_style_rgb, normalize_speaker_sound,
    parse_breakables, parse_client_effect_sprays, parse_effector_light_styles, parse_light_styles,
    parse_target_speakers, step_target_speaker_list,
    upload_dlight_spot_texture, upload_lightmap_rgba, RotatorSoundEvent, SpeakerSoundEvent,
};
use demo_models::register_face_variants;


pub(super) struct TextureLoader<'a, F> {
    pub(super) cache: &'a mut HashMap<Vec<u8>, u32>,
    pub(super) owned: &'a mut Vec<u32>,
    pub(super) no_mipmaps: &'a mut Vec<u32>,
    pub(super) upload: &'a mut F,
}

impl<F: FnMut(&[u8]) -> Option<u32>> TextureLoader<'_, F> {
    pub(super) fn load_cached_mode(&mut self, name: &[u8], no_mipmaps: bool) -> u32 {
        let mut key = name.to_ascii_lowercase();
        if no_mipmaps {
            key.extend_from_slice(b":nomips");
        }
        if let Some(&id) = self.cache.get(&key) {
            return id;
        }
        let id = (self.upload)(name).unwrap_or(0);
        if id != 0 {
            self.owned.push(id);
            if no_mipmaps && !self.no_mipmaps.contains(&id) {
                self.no_mipmaps.push(id);
            }
        }
        self.cache.insert(key, id);
        id
    }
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
    upload_texture: F,
    upload_sky_texture: Option<S>,
    world_detail: u8,
    lightmap_shift: u32,
) -> Result<LoadedMap, String>
where F: FnMut(&[u8]) -> Option<u32>, S: FnMut(&[u8]) -> Option<u32> {
    load_slv_map_with_fog_detail(path, layers, upload_texture, upload_sky_texture, world_detail, lightmap_shift, false)
}

pub(crate) fn load_slv_map_with_fog_detail<F, S>(
    path: &Path,
    layers: Option<&crate::engine::custom_maps::DataLayers>,
    mut upload_texture: F,
    mut upload_sky_texture: Option<S>,
    world_detail: u8,
    lightmap_shift: u32,
    tessellate_fog: bool,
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
    let mut tex = TextureLoader {
        cache: &mut texture_cache,
        owned: &mut owned_textures,
        no_mipmaps: &mut no_mipmaps_textures,
        upload: &mut upload_texture,
    };
    let materials::LoadedMapMaterials {
        materials,
        depth_writes,
        corona_colors,
        animations,
        wave_deforms,
        base_tc_mods,
        tc_mods_list,
        tex_gen_list,
        rgb_wave_list,
        alpha_wave_list,
        rgb_mode_list,
        alpha_mode_list,
        additive_env_layers_list,
        extra_wall_layers_list,
        decal_textures,
        detail_textures,
        overlays,
        use_lightmaps,
        tints,
        lava_animations,
        cull_modes,
        tesla_materials,
        purple_fire,
        blue_fire,
        red_fire,
        mut spark_procedures,
        mut water_procedures,
        lava_procedure,
        shared_lava_sources,
        sky,
        sky_materials,
        fog_only_materials,
        surface_materials,
        surface_material_sounds,
        surface_flags,
    } = materials::load_map_materials(
        &lit,
        layers,
        scripts.as_ref(),
        &declared_material_sounds,
        &mut tex,
        &mut upload_sky_texture,
    );
    let world_effects::LoadedWorldEffects {
        corona_textures,
        mut poly_blends,
        sky_planets,
        sun_dir,
        sun_flare,
        trees,
        mut map_effect_flares,
        break_spray,
    } = world_effects::load_world_effects(
        &entities,
        scripts.as_ref(),
        &corona_colors,
        &mut particle_sprays,
        &parsed_lifts,
        &parsed_rotators,
        &mut tex,
    );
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
    let mut animated_style_faces = Vec::new();
    let mut placement_ticks = vec![std::cell::Cell::new(Some(0)); total_style_placements];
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
        for (tick, placement) in placement_ticks.iter_mut().zip(&atlases.placements) {
            if animated_light_styles.get(&placement.style_index).is_some_and(|frames| frames.len() > 1) {
                tick.set(None);
            }
        }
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
                lightmap::composite_lightmap_placements(
                    base,
                    &mut composited,
                    &atlases.placements,
                    &lightmap_style_refs[lm_idx],
                    &atlases.images,
                    |placement, style_idx| placement_ticks[placement].get().map_or([0.0; 3], |tick|
                        light_style_rgb(&light_styles, &animated_light_styles, &HashMap::new(), style_idx, tick, [true, false])),
                );
                upload_lightmap_rgba(&composited).unwrap_or(0)
            };
            if id != 0 {
                tex.owned.push(id);
            }
            lightmap_ids.push(id);
        }
    } else {
        for base in &base_lightmaps {
            let id = upload_lightmap_rgba(base).unwrap_or(0);
            if id != 0 {
                tex.owned.push(id);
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
        if (tessellate_fog && surf_rec.fog >= 0)
            || wave_deforms.get(mesh.texture_info).is_some_and(Option::is_some) {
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
        for placement in surf_rec.style_range(total_style_placements) {
            if placement_ticks[placement].get().is_none() {
                animated_style_faces.push((surfaces.len(), placement));
            }
        }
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
            is_world_leaf_surface: false,
            shared_lava_source: shared_lava_sources.get(mesh.texture_info).copied().unwrap_or(false),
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

    let models::LoadedPickupsAndTorches {
        pickup_models,
        pickup_simple_icons,
        pickups,
        torch_model,
        torches,
    } = models::load_pickups_and_torches(
        &metadata,
        &collision,
        first_node,
        layers,
        scripts.as_ref(),
        &mut poly_blends,
        &mut target_speakers,
        &mut tex,
    );
    let mut impact_anims = impact_anims::load_impact_anims(
        layers,
        scripts.as_ref(),
        &mut spark_procedures,
        &mut tex,
    );
    let display_name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| map_name.to_string());
    let patch_collision = world_patch_collision(&lit.geometry, &collision, first_node, &metadata.submodels);
    let models::LoadedHandAndLevelModels {
        hand_models,
        debris_model,
        gib_models,
        robot_gib_models,
        cartridge_model,
        grenade_model,
        rocket_model,
        ctf_flag_models,
        dom_mark_models,
    } = models::load_hand_and_level_models(
        layers,
        scripts.as_ref(),
        &mut impact_anims,
        &mut tex,
    );
    let load_smoke_variants = |names: &[&[u8]], tex: &mut TextureLoader<'_, _>| -> Vec<u32> {
        names
            .iter()
            .map(|name| {
                let nomip = effector_has_nomipmaps(name, scripts.as_ref());
                resolve_smd_texture_name(name, scripts.as_ref())
                    .map(|tex_name| tex.load_cached_mode(&tex_name, nomip))
                    .unwrap_or(0)
            })
            .collect()
    };
    // ClientPrecacheGameMedia (0x1000b770): media 1 @ 0x1016a8f0 (8 variants),
    // media 0x22 @ 0x1016af80 (8 variants).
    let smoke_grey_sp_textures = load_smoke_variants(
        &[
            b"smokeGrey0_sp", b"smokeGrey1_sp", b"smokeGrey2_sp", b"smokeGrey3_sp",
            b"smokeGrey4_sp", b"smokeGrey5_sp", b"smokeGrey6_sp", b"smokeGrey7_sp",
        ],
        &mut tex,
    );
    let smoke_debris_sp_textures = load_smoke_variants(
        &[
            b"smtrail1_sp", b"smtrail2_sp", b"smtrail3_sp", b"smtrail4_sp",
            b"smtrail5_sp", b"smtrail6_sp", b"smtrail7_sp", b"smtrail8_sp",
        ],
        &mut tex,
    );

    // RendOGL 20080ad0: startup texture slot 1, flags 0x104000.
    let detail_mask = (tex.upload)(b"Lens/dot_r").unwrap_or(0);
    if detail_mask != 0 {
        tex.owned.push(detail_mask);
    }
    let fog_texture = if fog_volumes.iter().any(Option::is_some) {
        use crate::renderer::fog::{WIDTH, upload_pixels};
        upload_clamped_rgba(upload_pixels().as_flattened(), WIDTH as c_int, WIDTH as c_int, false).unwrap_or(0)
    } else { 0 };
    if fog_texture != 0 {
        tex.owned.push(fog_texture);
        tex.no_mipmaps.push(fog_texture);
    }
    // RendOGL 20080ad0: startup texture slot 1 (Lens/dot_r, flags 0x104000) is shared
    // between detail masks and dynamic light spot projection (20073200), keeping mipmaps.
    let dlight_spot_texture = if detail_mask != 0 {
        detail_mask
    } else {
        let id = upload_dlight_spot_texture();
        if id != 0 {
            tex.owned.push(id);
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
    let mut inline_procedures = Vec::new();
    for (model, sub) in metadata.submodels.iter().enumerate().skip(1) {
        let [_, start, count] = sub.source_words;
        for face in start as usize..start.saturating_add(count) as usize {
            let Some(&id) = face_textures.get(face) else { continue };
            let ti = lit.geometry.surfaces.get(face).map(|s| s.texture_info as usize).unwrap_or(usize::MAX);
            if procedure_ids.contains(&id) && !shared_lava_sources.get(ti).copied().unwrap_or(false) {
                inline_procedures.push(InlineProcedure { model, id, lo: sub.bounds_min, hi: sub.bounds_max, translation: None });
            }
        }
    }
    let procedure_leaves = collision.leaves.iter().enumerate().filter_map(|(i, leaf)| {
        let start = usize::try_from(leaf.first_leaf_face).ok()?;
        let end = start.checked_add(usize::try_from(leaf.leaf_face_count).ok()?)?;
        let mut ids = Vec::new();
        for &face in lit.geometry.leaf_faces.get(start..end)? {
            let Some(&id) = face_textures.get(face) else { continue };
            let ti = lit.geometry.surfaces.get(face).map(|s| s.texture_info as usize).unwrap_or(usize::MAX);
            if procedure_ids.contains(&id) && !shared_lava_sources.get(ti).copied().unwrap_or(false) && !ids.contains(&id) {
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
    for &raw_face in &lit.geometry.leaf_faces {
        if let Some(&(surf_idx, _, _, _)) = queue_faces.get(raw_face)
            && let Some(s) = surfaces.get_mut(surf_idx)
            && s.mover.is_none()
            && s.rotator.is_none()
            && s.breakable.is_none()
        {
            s.is_world_leaf_surface = true;
        }
    }
    let mut fog_equal = Vec::new();
    let mut overlay_surfaces = Vec::new();
    let mut detail_surfaces = Vec::new();
    let mut opaque_surfaces = Vec::new();
    let mut translucent_surfaces = Vec::new();
    let mut portal_surfaces = Vec::new();
    let mut flare_surfaces = Vec::new();
    let mut inline_brush_surfaces = Vec::new();
    let mut wall_occluder_candidates = Vec::new();
    let mut has_sky_surface = false;
    let mut fog_only = Vec::new();
    for (index, surface) in surfaces.iter().enumerate() {
        let is_portal = surface.is_portal_surface();
        if is_portal {
            portal_surfaces.push(index);
        }
        if surface.flare.is_some() {
            flare_surfaces.push(index);
        }
        if surface.overlay.is_some() && (is_portal || surface.blend != SurfaceBlend::Opaque) {
            overlay_surfaces.push(index);
        }
        if surface.detail_texture_id != 0 && matches!(surface.blend, SurfaceBlend::Opaque | SurfaceBlend::Cutout) {
            detail_surfaces.push(index);
        }
        match surface.blend {
            SurfaceBlend::Opaque | SurfaceBlend::Cutout => {
                if !is_portal {
                    opaque_surfaces.push(index);
                }
            }
            SurfaceBlend::Sky => {
                has_sky_surface = true;
            }
            SurfaceBlend::FogOnly => {}
            _ => {
                translucent_surfaces.push(index);
            }
        }
        if surface.blend == SurfaceBlend::Opaque
            && surface.depth_write
            && !is_portal
            && surface.portal_camera.is_none()
            && !surface.vertices.is_empty()
            && surface.indices.len() >= 3
            && (surface.mover.is_some() || surface.rotator.is_some() || surface.breakable.is_some())
        {
            inline_brush_surfaces.push(index);
        }
        if surface.blend == SurfaceBlend::Opaque
            && !is_portal
            && surface.mover.is_none()
            && surface.rotator.is_none()
            && surface.breakable.is_none()
            && surface.patch_source.is_none()
            && surface.wave_deform.is_none()
            && (4..=16).contains(&surface.vertices.len())
            && surface.indices.len() == 3 * (surface.vertices.len() - 2)
            && (surface.bounds_min[0] == surface.bounds_max[0])
                != (surface.bounds_min[1] == surface.bounds_max[1])
        {
            wall_occluder_candidates.push(index);
        }
        if surface.fog.is_none() { continue; }
        match surface.blend {
            SurfaceBlend::FogOnly => fog_only.push(index),
            SurfaceBlend::Opaque | SurfaceBlend::Cutout
                if surface.mover.is_none() && surface.rotator.is_none() => fog_equal.push(index),
            _ => {}
        }
    }
    let mut procedural_texture_ids: Vec<u32> = lava_procedure
        .as_ref()
        .map(|(id, _)| *id)
        .into_iter()
        .chain(purple_fire.as_ref().map(|(id, _)| *id))
        .chain(blue_fire.as_ref().map(|(id, _, _)| *id))
        .chain(red_fire.as_ref().map(|(id, _, _)| *id))
        .chain(spark_procedures.iter().map(|(id, _)| *id))
        .chain(water_procedures.iter().map(|(id, _)| *id))
        .filter(|&id| id != 0)
        .collect();
    procedural_texture_ids.sort_unstable();
    procedural_texture_ids.dedup();
    let _ = tex;
    let mut map = LoadedMap {
        name: display_name,
        gravity: worldspawn_gravity(&entities),
        movement: MovementSettings::from_worldspawn(&entities),
        surface_count: surfaces.len(),
        fog_equal,
        overlay_surfaces,
        detail_surfaces,
        opaque_surfaces,
        translucent_surfaces,
        portal_surfaces,
        flare_surfaces,
        inline_brush_surfaces,
        wall_occluder_candidates,
        has_sky_surface,
        procedural_texture_ids,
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
        deferred_water_binds: Default::default(),
        lava_source_updated: Default::default(),
        lava: lava_procedure.map(std::cell::RefCell::new),
        collision,
        patch_collision,
        first_node,
        spawn_pos: raw_spawn,
        load_view: raw_spawn,
        demo_procedures: false,
        world_procedure_ids: Vec::new(),
        inline_procedures,
        demo_mirror_model: None,
        demo_brush_models: Vec::new(),
        brush_radii: metadata.submodels.iter().map(|m| m.radius).collect(),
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
        bot_entity_ids: Default::default(),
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
        animated_style_faces,
        placement_ticks,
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
        replay_dlights: Vec::new(),
        replay_smoke: Vec::new(),
        pending_brass_sounds: std::cell::RefCell::new(Vec::new()),
        pending_gib_sounds: std::cell::RefCell::new(Vec::new()),
        world_effects: std::cell::RefCell::new(Vec::new()),
        curved_effects: std::cell::RefCell::new(Vec::new()),
        screen_blood_until: std::cell::Cell::new(0.0),
        screen_blood_amount: std::cell::Cell::new(5.0),
        screen_blood_offset: std::cell::Cell::new([0.0, 0.0]),
        smoke_grey_sp_textures,
        smoke_debris_sp_textures,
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
        let is_unregistered_item = matches!(kind, PickupKind::Weapon { weapon_idx: 0, .. });
        if !is_unregistered_item {
            let padding = match kind {
                PickupKind::Health { .. }
                | PickupKind::Ammo { .. }
                | PickupKind::Powerup(PowerupKind::Fatality | PowerupKind::Boomer | PowerupKind::Protector) => [10.0, 10.0, 0.0],
                _ => [16.0; 3],
            };
            for axis in 0..3 {
                min[axis] -= padding[axis];
                max[axis] += padding[axis];
            }
            if matches!(kind, PickupKind::Ammo { .. }) { max[2] = 16.0; }
        }
        map.pickups[i].mins = min;
        map.pickups[i].maxs = max;
        if drop_to_floor {
            map.pickups[i].origin = if is_unregistered_item {
                map.drop_unregistered_item_to_floor(origin, min, max)
            } else {
                map.drop_pickup_to_world_and_objects(origin, min, max)
            };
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
