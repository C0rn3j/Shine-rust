use std::collections::HashMap;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::{
    additive_wall_sequence, environment_wall_script, first_frame_environment_wall_sequence,
    layered_wreck_wall_script, lighting_n10_layers, lighting_n11_script,
    single_layer_additive_tcmod, surface_detail_texture, wall_effect_spec,
    wall_texture_sequence, ShaderColorMode, ShaderWave, TexCoordMod, TexGenMode,
    WallEffectBlend, WaveDeformSpec,
};
use crate::renderer::formats::slv_geometry::LitGeometry;

use super::super::types::*;
use super::super::*;
use super::demo_models::{link_shared_lava_sources, wall_tint};
use super::TextureLoader;

pub(super) struct LoadedMapMaterials {
    pub(super) materials: Vec<Option<(u32, SurfaceBlend)>>,
    pub(super) depth_writes: Vec<bool>,
    pub(super) corona_colors: Vec<Option<ParsedFlareSpec>>,
    pub(super) animations: Vec<Option<std::sync::Arc<WallAnimation>>>,
    pub(super) wave_deforms: Vec<Option<WaveDeformSpec>>,
    pub(super) base_tc_mods: Vec<Option<([f32; 2], f32)>>,
    pub(super) tc_mods_list: Vec<Vec<TexCoordMod>>,
    pub(super) tex_gen_list: Vec<TexGenMode>,
    pub(super) rgb_wave_list: Vec<Option<ShaderWave>>,
    pub(super) alpha_wave_list: Vec<Option<ShaderWave>>,
    pub(super) rgb_mode_list: Vec<ShaderColorMode>,
    pub(super) alpha_mode_list: Vec<ShaderColorMode>,
    pub(super) additive_env_layers_list: Vec<Vec<SurfaceOverlay>>,
    pub(super) extra_wall_layers_list: Vec<Vec<WallExtraLayer>>,
    pub(super) decal_textures: Vec<u32>,
    pub(super) detail_textures: Vec<u32>,
    pub(super) overlays: Vec<Option<SurfaceOverlay>>,
    pub(super) use_lightmaps: Vec<bool>,
    pub(super) tints: Vec<[f32; 4]>,
    pub(super) lava_animations: Vec<bool>,
    pub(super) cull_modes: Vec<u8>,
    pub(super) tesla_materials: Vec<Option<TeslaSurfaceLayers>>,
    pub(super) purple_fire: Option<(u32, crate::renderer::fire::PurpleFloorFire)>,
    pub(super) blue_fire: Option<(u32, crate::renderer::fire::DeskFire, u32)>,
    pub(super) red_fire: Option<(u32, crate::renderer::fire::DeskFire, u32)>,
    pub(super) spark_procedures: Vec<(u32, crate::renderer::fire::GenericSparkFire)>,
    pub(super) water_procedures: Vec<(u32, crate::renderer::water::WaterProcedure)>,
    pub(super) lava_procedure: Option<(u32, crate::renderer::lava::LavaPreview)>,
    pub(super) shared_lava_sources: Vec<bool>,
    pub(super) sky: Option<SkyPreview>,
    pub(super) sky_materials: Vec<bool>,
    pub(super) fog_only_materials: Vec<bool>,
    pub(super) surface_materials: Vec<Option<SurfaceMaterial>>,
    pub(super) surface_material_sounds: Vec<Option<SurfaceMaterialSounds>>,
    pub(super) surface_flags: Vec<u32>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn load_map_materials<F, S>(
    lit: &LitGeometry,
    layers: Option<&crate::engine::custom_maps::DataLayers>,
    scripts: Option<&EffectorScriptIndex>,
    declared_material_sounds: &HashMap<String, SurfaceMaterialSounds>,
    tex: &mut TextureLoader<'_, F>,
    upload_sky_texture: &mut Option<S>,
) -> LoadedMapMaterials
where
    F: FnMut(&[u8]) -> Option<u32>,
    S: FnMut(&[u8]) -> Option<u32>,
{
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
        let tesla_spec = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            tesla_script_spec(index.get(name)?)
        }).filter(|_| info.flags & SURF_NODRAW == 0);
        let tesla = tesla_spec.and_then(|spec| {
            let base_id = spec.base_opaque.map(|b| {
                tex.load_cached_mode(b.as_bytes(), false)
            }).unwrap_or(0);
            let electric = [
                tex.load_cached_mode(spec.electric[0].as_bytes(), false),
                tex.load_cached_mode(spec.electric[1].as_bytes(), false),
            ];
            let grid_id = spec.grid.map(|g| {
                tex.load_cached_mode(g.as_bytes(), false)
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
        let sky_definition = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            sky_script(index.get(name)?)
        });
        let is_fog_only = scripts.and_then(|index| {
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
                        None => (tex.upload)(&name).unwrap_or(0),
                    };
                    if *id != 0 {
                        tex.owned.push(*id);
                        // OG EffectorCompileParams (0x2003ab10) loads SkyBox faces with flags 0x8000b (no mipmaps).
                        if !tex.no_mipmaps.contains(id) {
                            tex.no_mipmaps.push(*id);
                        }
                    }
                }
                let cloud = if cloud.is_empty() { 0 } else {
                    // SkyQuality applies to cube faces. The cloud is a regular layer.
                    (tex.upload)(&cloud).unwrap_or(0)
                };
                if cloud != 0 {
                    tex.owned.push(cloud);
                }
                let lightning = scripts.and_then(|index| {
                    let name = std::str::from_utf8(&info.name).ok()?;
                    let spec = sky_lightning_script(index.get(name)?)?;
                    let (bolt_tex_name, bolt_depth, bolt_size) =
                        sky_lightning_bolt_layer(index.get(&spec.effector_name)?)?;
                    let bolt_nomips = effector_has_nomipmaps(spec.effector_name.as_bytes(), scripts);
                    let bolt_tex = match upload_sky_texture.as_mut() {
                        Some(sky_up) => sky_up(&bolt_tex_name).unwrap_or(0),
                        None => (tex.upload)(&bolt_tex_name).unwrap_or(0),
                    };
                    if bolt_tex == 0 {
                        return None;
                    }
                    tex.owned.push(bolt_tex);
                    if bolt_nomips && !tex.no_mipmaps.contains(&bolt_tex) {
                        tex.no_mipmaps.push(bolt_tex);
                    }
                    Some(std::cell::RefCell::new(SkyLightningRuntime::new(
                        bolt_tex,
                        bolt_depth,
                        bolt_size,
                        spec,
                    )))
                });
                let mut layers = Vec::new();
                if cloud != 0 && let Some(tokens) = scripts
                    .and_then(|index| index.get(std::str::from_utf8(&info.name).ok()?))
                {
                    let mask = tokens.windows(3).find(|w| w[0] == "skysmoothlayersmask")
                        .and_then(|w| w[2].parse::<u32>().ok()).unwrap_or(0);
                    layers.push(CloudLayer { cloud, gradient, speed, depth, size, smooth: mask & 1 != 0 });
                    if let Some(at) = tokens.windows(3).position(|w| w == ["layer", "1", "("])
                        && tokens[at..].windows(2).any(|w| w == ["blend", "one one"])
                        && let Some((name, gradient, speed, depth, size)) = cloud_script(tokens, at)
                        && let Some(cloud) = (tex.upload)(&name).filter(|id| *id != 0)
                    {
                        tex.owned.push(cloud);
                        if effector_has_nomipmaps(&info.name, scripts) {
                            tex.no_mipmaps.push(cloud);
                        }
                        layers.push(CloudLayer { cloud, gradient, speed, depth, size, smooth: mask & 2 != 0 });
                    }
                }
                sky = Some(SkyPreview { faces, layers, lightning });
            }
        }
        let cull_mode = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            effector_cull_mode(tokens)
        }).unwrap_or(0u8);
        cull_modes.push(cull_mode);
        let is_purple = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(purple_floor_script(index.get(name)?))
        }).unwrap_or(false);
        let is_blue = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(blue_ctf_script(index.get(name)?))
        }).unwrap_or(false);
        let is_red = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            Some(red_ctf_script(index.get(name)?))
        }).unwrap_or(false);
        let lava: Option<(Vec<u8>, [f32; 4])> = None;
        let spark_proc = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            generic_spark_proc_spec(index.get(name)?)
        });
        let water_proc = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            water_proc_spec(index.get(name)?)
        });
        let n11 = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            lighting_n11_script(index.get(name)?)
        });
        let n10 = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            lighting_n10_layers(index.get(name)?)
        });
        let base_tc_mod = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let (_, scale, rotate) = single_layer_additive_tcmod(index.get(name)?)?;
            Some((scale, rotate))
        });
        let wall_eff = scripts.and_then(|index| {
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
        use_lightmaps.push(!is_purple && !is_blue && !is_red && spark_proc.is_none() && scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            recognized_wall_uses_lightmap(index.get(name)?)
        }).unwrap_or(true));
        let corona = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            parse_surface_flare(index.get(name)?, index)
        });
        corona_colors.push(corona);
        let classified = if tesla.is_some() { Some((Vec::new(), SurfaceBlend::Additive)) }
            else if *sky_materials.last().unwrap() { None }
            else { classify_material(&info.name, info.flags, scripts) };
        let has_nomipmaps = effector_has_nomipmaps(&info.name, scripts);
        let resolved = classified.map(|(tex_name, blend)| {
            if let Some(layers) = tesla { return (layers.base_opaque.unwrap_or(layers.electric[0]), blend); }
            if lava.is_some() {
                if !lava_attempted {
                    lava_attempted = true;
                    lava_procedure = layers.and_then(upload_lava);
                    if let Some((id, _)) = &lava_procedure { tex.owned.push(*id); }
                }
                if let Some((id, _)) = &lava_procedure { return (*id, blend); }
            }
            if let Some((spark_tex, proc_name)) = spark_proc {
                let cache_key = (spark_tex.clone(), proc_name);
                let id = *spark_proc_cache.entry(cache_key).or_insert_with(|| {
                    let Some((id, mut fire)) = layers.and_then(|l| upload_spark_procedure(l, &spark_tex, proc_name))
                        else { return 0 };
                    fire.alternate_palette = is_purple;
                    tex.owned.push(id);
                    spark_procedures.push((id, fire));
                    id
                });
                if id != 0 { return (id, SurfaceBlend::Opaque); }
            }
            if is_purple {
                if !purple_attempted {
                    purple_attempted = true;
                    purple_fire = layers.and_then(upload_purple_floor);
                    if let Some((id, _)) = &purple_fire { tex.owned.push(*id); }
                }
                if let Some((id, _)) = &purple_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_blue {
                if !blue_attempted {
                    blue_attempted = true;
                    blue_fire = layers.and_then(|l| upload_ctf_fire(l, b"test/bluegradient1"));
                    if let Some((id, _, _)) = &blue_fire { tex.owned.push(*id); }
                }
                if let Some((id, _, _)) = &blue_fire { return (*id, SurfaceBlend::Opaque); }
            }
            if is_red {
                if !red_attempted {
                    red_attempted = true;
                    red_fire = layers.and_then(|l| upload_ctf_fire(l, b"test/redgradient1"));
                    if let Some((id, _, _)) = &red_fire { tex.owned.push(*id); }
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
                        tex.owned.push(id);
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
                        tex.owned.push(id);
                        water_procedures.push((id, water));
                        id
                    } else { 0 };
                    water_proc_cache.insert(proc_key, id);
                    if id != 0 { return (id, blend); }
                }
            }
            // OG LoadNumberedTextureSequence (0x2003f840 @ 0x2003fa7a) hardcodes flags=0.
            let has_sequence = scripts.is_some_and(|index| {
                std::str::from_utf8(&info.name)
                    .ok()
                    .and_then(|n| index.get(n))
                    .is_some_and(|tokens| tokens.iter().any(|t| t == "sequence"))
            });
            let base_nomip = has_nomipmaps && !has_sequence;
            let tex_id = tex.load_cached_mode(&tex_name, base_nomip);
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
        let animation = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            additive_wall_sequence(tokens)
                .or_else(|| wall_texture_sequence(tokens))
                .or_else(|| wall_effect_spec(tokens).and_then(|w| w.sequence))
        }).and_then(|(frames, frame_seconds)| {
            // OG LoadNumberedTextureSequence (0x2003f840 @ 0x2003fa7a) passes flags=0.
            let ids: Vec<_> = frames.iter().map(|name| {
                tex.load_cached_mode(name, false)
            }).collect();
            ids.iter().any(|&id| id != 0)
                .then(|| std::sync::Arc::new(WallAnimation { frames: ids, frame_seconds }))
        });
        animations.push(animation);
        let overlay = n11.as_ref().and_then(|(_, _, _, layer)| {
            let texture_id = tex.load_cached_mode(&layer.name, has_nomipmaps);
            (texture_id != 0).then_some(SurfaceOverlay {
                texture_id,
                alpha: layer.alpha,
                scale: layer.scale,
                additive: true,
                turbulence: layer.turbulence,
                rotate_deg_per_sec: layer.rotate_deg_per_sec,
                scroll: [0.0, 0.0],
            })
        }).or_else(|| scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            let tokens = index.get(name)?;
            environment_wall_script(tokens)
                .or_else(|| first_frame_environment_wall_sequence(tokens))
        }).and_then(|(_, overlay)| {
            // The weapon materials register env/chrome without mipmaps
            // before the world uses it (also shared by Env10 and Env11).
            let texture_id = tex.load_cached_mode(&overlay.name,
                has_nomipmaps || overlay.name.eq_ignore_ascii_case(b"env/chrome"));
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
                if has_nomipmaps || key == b"env/chrome" {
                    key.extend_from_slice(b":nomips");
                }
                layer.tex_gen == TexGenMode::Environment && layer.sequence.is_none()
                    && layer.blend == WallEffectBlend::Additive
                    && tex.cache.get(&key) == Some(&o.texture_id)
            })));
        overlays.push(overlay.map(|mut o| {
            o.alpha = f32::from((f64::from(o.alpha) * 255.0) as u8) / 255.0;
            o
        }));
        let mut env_layers: Vec<SurfaceOverlay> = n10.filter(|_| wall_eff.is_none()).unwrap_or_default().into_iter().filter_map(|layer| {
            let texture_id = tex.load_cached_mode(&layer.name, has_nomipmaps);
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
        let wreck = scripts.and_then(|index| {
            let name = std::str::from_utf8(&info.name).ok()?;
            layered_wreck_wall_script(index.get(name)?)
        });
        if let Some(ref w) = wreck {
            let texture_id = tex.load_cached_mode(&w.env_name, has_nomipmaps);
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
            tex.load_cached_mode(&w.decal_name, has_nomipmaps)
        }).unwrap_or(0);
        decal_textures.push(decal_id);
        additive_env_layers_list.push(env_layers);
        let mut extra_layers = Vec::new();
        // The Tesla pass already draws both electric layers and the optional grid.
        if let Some(ref w) = wall_eff && tesla.is_none() {
            for layer in &w.extra_layers {
                let layer_nomip = layer.sequence.is_none() && (has_nomipmaps
                    || (layer.tex_gen == TexGenMode::Environment && layer.base_name.eq_ignore_ascii_case(b"env/chrome")));
                let texture_id = tex.load_cached_mode(&layer.base_name, layer_nomip);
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
                        tex.load_cached_mode(f, false)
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
        // Tesla4/5 have a depth-writing base despite their additive sort.
        // ShineMap's NoLightmap excludes baked lighting, not the detail pass.
        let tesla_base = tesla.is_some_and(|layers| layers.base_opaque.is_some());
        let detail_id = if tesla_base || matches!(materials.last().and_then(|m| *m), Some((_, SurfaceBlend::Opaque | SurfaceBlend::Cutout))) {
            let tokens = scripts.and_then(|index| {
                std::str::from_utf8(&info.name).ok().and_then(|s| index.get(s))
            });
            surface_detail_texture(tokens).or_else(|| {
                (tesla_base && !tokens.is_some_and(|t| t.iter().any(|s| s == "nodetail")))
                    .then(|| b"detail/dirty".to_vec())
            }).map(|dname| {
                let key = dname.to_ascii_lowercase();
                if let Some(&id) = tex.cache.get(&key) { id } else {
                    let id = (tex.upload)(&dname).unwrap_or(0);
                    if id != 0 { tex.owned.push(id); }
                    tex.cache.insert(key, id);
                    id
                }
            }).unwrap_or(0)
        } else { 0 };
        detail_textures.push(detail_id);
    }

    // In OG (0x2007ee90 / 0x2007d6a0 / 0x20081360), ScrollN02 shares the exact
    // same liquids/lava01 GL handle as water::lava01. Until a procedural lava
    // face updates and switches MIN_FILTER to GL_LINEAR, mipmap incompleteness
    // makes ScrollN02 draw only its tint; afterward it scrolls the warped image.
    let shared_lava_sources = link_shared_lava_sources(&mut materials, &tex.cache, &water_proc_cache);

    LoadedMapMaterials {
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
        spark_procedures,
        water_procedures,
        lava_procedure,
        shared_lava_sources,
        sky,
        sky_materials,
        fog_only_materials,
        surface_materials,
        surface_material_sounds,
        surface_flags,
    }
}
