use std::collections::HashMap;

use crate::renderer::formats::effector::{parse_ui_effector_body, EffectorScriptIndex};
use crate::renderer::formats::resource::{
    parse_orient_table, parse_poly_blend_spec, OrientBasis,
};
use crate::renderer::formats::smd::SmdModelData;
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};

use super::super::types::*;
use super::super::*;
use super::TextureLoader;

pub(super) struct LoadedPickupsAndTorches {
    pub(super) pickup_models: Vec<LoadedPickupModel>,
    pub(super) pickup_simple_icons: HashMap<&'static str, u32>,
    pub(super) pickups: Vec<PickupItem>,
    pub(super) torch_model: Option<LoadedPickupModel>,
    pub(super) torches: Vec<([f32; 3], f32, f32)>,
}

pub(super) fn load_pickups_and_torches<F>(
    metadata: &SlvMetadata,
    collision: &CollisionData,
    first_node: i32,
    layers: Option<&crate::engine::custom_maps::DataLayers>,
    scripts: Option<&EffectorScriptIndex>,
    poly_blends: &mut Vec<PolyBlendInstance>,
    target_speakers: &mut Vec<TargetSpeaker>,
    tex: &mut TextureLoader<'_, F>,
) -> LoadedPickupsAndTorches
where
    F: FnMut(&[u8]) -> Option<u32>,
{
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
            // Skip aliases not registered as map pickup entities in OG ShineEng.dll.
            if matches!(
                classname.to_ascii_lowercase().as_str(),
                "weapon_rifle"
                    | "weapon_bfg"
                    | "ammo_nails"
                    | "item_armor_shard"
                    | "item_armor_jacket"
                    | "item_quad"
                    | "item_pack"
            ) {
                continue;
            }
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
                use crate::renderer::formats::smd::SmdModelData;
                let parse = if matches!(kind, PickupKind::Weapon { .. }) {
                    SmdModelData::parse_view_weapon
                } else {
                    SmdModelData::parse
                };
                let Ok(mut mesh) = parse(&smd_bytes) else {
                    continue;
                };
                let pickup_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts);
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts)
                    .map(|tex_name| {
                        tex.load_cached_mode(&tex_name, pickup_nomip)
                    })
                    .unwrap_or(0);
                let idx = pickup_models.len();
                // Level SMD vertices are bone-local: health25 and shotgun use
                // different Joint1 bases. Pose once before the world-Z spin.
                mesh.prepare_rigid_player_preview();
                let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts);
                pickup_models.push(LoadedPickupModel {
                    cull_mode: scripts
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
                if let Some(&cached) = tex.cache.get(&key) {
                    cached
                } else {
                    let id = (tex.upload)(path.as_bytes()).unwrap_or(0);
                    if id != 0 {
                        tex.owned.push(id);
                    }
                    tex.cache.insert(key, id);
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
                let torch_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts);
                let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts)
                    .map(|tex_name| {
                        tex.load_cached_mode(&tex_name, torch_nomip)
                    })
                    .unwrap_or(0);
                mesh.prepare_rigid_player_preview();
                let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts);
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
                            if let Some(&cached) = tex.cache.get(&key) {
                                cached
                            } else {
                                let id = (tex.upload)(name).unwrap_or(0);
                                if id != 0 { tex.owned.push(id); }
                                tex.cache.insert(key, id);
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

    LoadedPickupsAndTorches {
        pickup_models,
        pickup_simple_icons,
        pickups,
        torch_model,
        torches,
    }
}

pub(super) struct LoadedHandAndLevelModels {
    pub(super) hand_models: [Option<HeldWeaponModel>; 9],
    pub(super) debris_model: Option<LoadedPickupModel>,
    pub(super) gib_models: Vec<LoadedPickupModel>,
    pub(super) robot_gib_models: Vec<LoadedPickupModel>,
    pub(super) cartridge_model: Option<LoadedPickupModel>,
    pub(super) grenade_model: Option<LoadedPickupModel>,
    pub(super) rocket_model: Option<LoadedPickupModel>,
    pub(super) ctf_flag_models: [Option<LoadedFlagModel>; 2],
    pub(super) dom_mark_models: [Option<LoadedFlagModel>; 3],
}

pub(super) fn load_hand_and_level_models<F>(
    layers: Option<&crate::engine::custom_maps::DataLayers>,
    scripts: Option<&EffectorScriptIndex>,
    impact_anims: &mut ImpactAnimSet,
    tex: &mut TextureLoader<'_, F>,
) -> LoadedHandAndLevelModels
where
    F: FnMut(&[u8]) -> Option<u32>,
{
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
            let held_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts);
            let tex_id = resolve_smd_texture_name(&mesh.default_effector, scripts)
                .map(|tex_name| {
                    tex.load_cached_mode(&tex_name, held_nomip)
                })
                .unwrap_or(0);
            let held_lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts);
            let attachment_cull = scripts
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
                    let orient_table: Vec<OrientBasis> = scripts
                        .and_then(|s| s.get("orients"))
                        .map(parse_orient_table)
                        .unwrap_or_default();
                    let mut flash = None;
                    for (bone, &range) in skeleton.vertex_ranges.iter().enumerate() {
                        if range.1 == 0 {
                            if flash.is_none()
                                && let Some(material) = skeleton.bone_materials.get(bone).and_then(Option::as_deref)
                                && let Some(tokens) = std::str::from_utf8(material).ok().and_then(|n| scripts?.get(n))
                                && let Some(spec) = parse_poly_blend_spec(tokens, &orient_table)
                            {
                                let mat_nomip = effector_has_nomipmaps(material, scripts);
                                let texture = resolve_smd_texture_name(material, scripts)
                                    .map(|name| tex.load_cached_mode(&name, mat_nomip))
                                    .unwrap_or(0);
                                if texture != 0 {
                                    flash = Some(ViewWeaponFlash { bone, spec, texture });
                                }
                            }
                            continue;
                        }
                        let material = skeleton.bone_materials.get(bone).and_then(Option::as_deref)
                            .unwrap_or(&view.default_effector);
                        let mat_nomip = effector_has_nomipmaps(material, scripts);
                        let texture = resolve_smd_texture_name(material, scripts).map(|name| {
                            tex.load_cached_mode(&name, mat_nomip)
                        }).unwrap_or(0);
                        let lighting_diffuse = effector_uses_lighting_diffuse(material, scripts);
                        let chrome_texture = std::str::from_utf8(material).ok()
                            .and_then(|name| scripts?.get(name))
                            .filter(|tokens| view_weapon_chrome_layer(tokens))
                            .map(|_| {
                                // Nomipmaps applies to every layer. Keep a separate
                                // texture object so world chrome retains its filter.
                                tex.load_cached_mode(b"env/chrome", mat_nomip)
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
                                    .and_then(|name| scripts?.get(name))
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
                    if !groups.is_empty() { view_model = Some(ViewWeaponModel { mesh: view, action, groups, flash, batch_normals: Default::default() }); }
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
            let flash_nomip = effector_has_nomipmaps(flash_material, scripts);
            let flash_texture_id = resolve_smd_texture_name(flash_material, scripts)
                .map(|tex_name| {
                    tex.load_cached_mode(&tex_name, flash_nomip)
                })
                .unwrap_or(0);
            let flash_blend = std::str::from_utf8(flash_material)
                .ok()
                .and_then(|name| scripts?.get(name))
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

    let mut load_simple_smd = |rel: &[&str]| -> Option<LoadedPickupModel> {
        let d = layers?;
        let smd_path = d.find_relative_file_ci(rel)?;
        let smd_bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = if rel.last() == Some(&"rocket.smd") {
            SmdModelData::parse_view_weapon(&smd_bytes)
        } else {
            SmdModelData::parse(&smd_bytes)
        }.ok()?;
        mesh.prepare_rigid_player_preview();
        let smd_nomip = effector_has_nomipmaps(&mesh.default_effector, scripts);
        let texture_id = resolve_smd_texture_name(&mesh.default_effector, scripts)
            .map(|tex_name| {
                tex.load_cached_mode(&tex_name, smd_nomip)
            })
            .unwrap_or(0);
        let lighting_diffuse = effector_uses_lighting_diffuse(&mesh.default_effector, scripts);
        let cull_mode = scripts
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
    let mut rocket_model = load_simple_smd(&["models", "level", "rocket.smd"]);
    if let Some(rocket) = rocket_model.as_mut()
        && let Some(offset) = pose_rocket(&mut rocket.mesh)
    {
        impact_anims.rocket_glow_offset = offset;
    }

    let mut load_ctf_flag = |filename: &str, default_color: [f32; 4]| -> Option<LoadedFlagModel> {
        let d = layers?;
        let smd_path = d.find_relative_file_ci(&["models", "level", filename])?;
        let smd_bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&smd_bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let color = std::str::from_utf8(&mesh.default_effector).ok()
            .and_then(|eff| scripts?.get(eff))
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
        let chrome_texture_id = if let Some(&cached) = tex.cache.get(&chrome_key) {
            cached
        } else {
            let id = (tex.upload)(b"env/chrome").unwrap_or(0);
            if id != 0 {
                tex.owned.push(id);
            }
            tex.cache.insert(chrome_key, id);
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

    LoadedHandAndLevelModels {
        hand_models,
        debris_model,
        gib_models,
        robot_gib_models,
        cartridge_model,
        grenade_model,
        rocket_model,
        ctf_flag_models,
        dom_mark_models,
    }
}

// Rocket_Glow inherits the body's near-quarter-turn bind rotation. Rebuild
// both from the same Euler pose before rounding the attachment in world space.
fn pose_rocket(mesh: &mut SmdModelData) -> Option<[f32; 3]> {
    let skel = mesh.skeleton.as_ref()?;
    let posed = skel.pose_bones.as_deref().and_then(|bones| {
        let matrices = crate::renderer::formats::skeleton::smd_pose::pose_matrices::<true>(
            bones, &vec![([0.; 3], [0.; 3]); bones.len()],
        ).ok()?;
        let source = mesh.rigid_source_vertices.as_deref()?;
        mesh.vertices = skel.rigid_vertices_from_matrices(source, &matrices).ok()?;
        Some(matrices)
    });
    let matrices = posed.or_else(|| skel.static_preview_matrices().ok())?;
    let glow = skel.bone_materials.iter()
        .position(|m| m.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(b"Rocket_Glow")))
        .or_else(|| skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Joint2")));
    let m = glow.and_then(|idx| matrices.get(idx)).or_else(|| matrices.first())?;
    Some([m[12], m[13], m[14]])
}

#[test]
fn rocket_body_and_glow_share_runtime_bind_rotation() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let bytes = std::fs::read(std::path::Path::new(&data).join("models/level/rocket.smd")).unwrap();
    let mut mesh = SmdModelData::parse_view_weapon(&bytes).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    let preview = mesh.vertices.clone();
    let offset = pose_rocket(&mut mesh).unwrap();
    assert_ne!(mesh.vertices, preview);
    // Projectiles01: the original glow quad is four float steps behind Y=180.
    assert_eq!(180.0 + offset[1], 179.99994_f32);
}
