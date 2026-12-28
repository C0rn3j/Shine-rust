use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::{
    parse_orient_table, parse_poly_blend_spec, parse_sun_flares, parse_tree_spec, OrientBasis,
};

use super::super::types::*;
use super::super::*;
use super::helpers::parse_map_effect_flares;
use super::TextureLoader;

pub(super) struct LoadedWorldEffects {
    pub(super) corona_textures: Vec<u32>,
    pub(super) teleporter_effect_texture: u32,
    pub(super) poly_blends: Vec<PolyBlendInstance>,
    pub(super) sky_planets: Vec<PolyBlendInstance>,
    pub(super) sun_dir: [f32; 3],
    pub(super) sun_flare: Vec<SunFlareRenderEntry>,
    pub(super) trees: Vec<TreeMesh>,
    pub(super) map_effect_flares: Vec<SurfaceFlare>,
    pub(super) break_spray: Option<(ParticleSprayConfig, u32)>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn load_world_effects<F>(
    entities: &[ParsedEntity<'_>],
    scripts: Option<&EffectorScriptIndex>,
    corona_colors: &[Option<ParsedFlareSpec>],
    teleporter_sprays: &[TeleporterSpray],
    particle_sprays: &mut [ParticleSprayInstance],
    parsed_lifts: &[(usize, Lift)],
    parsed_rotators: &[(usize, RotatingBrush)],
    tex: &mut TextureLoader<'_, F>,
) -> LoadedWorldEffects
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    let corona_textures: Vec<u32> = corona_colors.iter().map(|spec| {
        let Some(spec) = spec else { return 0; };
        let key = spec.texture.to_ascii_lowercase();
        if let Some(&id) = tex.cache.get(&key) {
            return id;
        }
        let id = (tex.upload)(&spec.texture).unwrap_or(0);
        if id != 0 { tex.owned.push(id); }
        tex.cache.insert(key, id);
        id
    }).collect();
    let teleporter_effect_texture = if !teleporter_sprays.is_empty() {
        let id = (tex.upload)(b"lens/a03").unwrap_or(0);
        if id != 0 { tex.owned.push(id); }
        id
    } else { 0 };
    for spray in &mut *particle_sprays {
        if matches!(
            spray.config.mode,
            ParticleSprayMode::PolySegs | ParticleSprayMode::Polygons | ParticleSprayMode::Beam
        ) {
            if let Some(seq) = &spray.config.sequence {
                spray.sequence_ids = seq.frames.iter().map(|name| tex.load_cached_mode(name, false)).collect();
                spray.texture_id = spray.sequence_ids.first().copied().unwrap_or(0);
            } else if let Some(name) = spray.config.texture_name.as_deref() {
                // Both shipped snow sprays sample mip levels of Lens/Shine6
                // despite their NoMipmaps directive. Droplets use level zero.
                spray.texture_id = tex.load_cached_mode(name, spray.config.no_mipmaps && !name.eq_ignore_ascii_case(b"lens/shine6"));
            }
        }
    }
    let mut poly_blends = Vec::new();
    let mut sky_planets = Vec::new();
    let mut sun_dir = [0.441835f32, 0.56807, 0.694313];
    let mut sun_flare = Vec::new();
    if let Some(scripts) = scripts {
        let sun_flare_specs = scripts
            .get("SunFlares")
            .map(parse_sun_flares)
            .unwrap_or_default();
        let orient_table: Vec<OrientBasis> = scripts
            .get("Orients")
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        for ent in entities {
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
                    let tex_id = if let Some(&cached) = tex.cache.get(&key) {
                        cached
                    } else {
                        let id = (tex.upload)(&entry.texture).unwrap_or(0);
                        if id != 0 {
                            tex.owned.push(id);
                        }
                        tex.cache.insert(key, id);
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
                    tex.load_cached_mode(name, poly_nomip)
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
    if let Some(scripts) = scripts {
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
                if let Some(&cached) = tex.cache.get(&key) {
                    cached
                } else {
                    let id = (tex.upload)(n).unwrap_or(0);
                    if id != 0 { tex.owned.push(id); }
                    tex.cache.insert(key, id);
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
    for spray in &mut *particle_sprays {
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
        scripts,
        &mut tex.cache,
        &mut tex.owned,
        &mut *tex.upload,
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
    let break_spray = scripts
        .and_then(|s| s.get("partBreak0"))
        .and_then(parse_particle_spray_config)
        .map(|cfg| {
            let tex = cfg.texture_name.as_deref().map_or(0, |name| {
                tex.load_cached_mode(name, cfg.no_mipmaps)
            });
            (cfg, tex)
        });

    LoadedWorldEffects {
        corona_textures,
        teleporter_effect_texture,
        poly_blends,
        sky_planets,
        sun_dir,
        sun_flare,
        trees,
        map_effect_flares,
        break_spray,
    }
}
