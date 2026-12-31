//! Headless gameplay world state (`MapWorld`) and GPU-free SLV map loader.
//!
//! Contains collision, material flags/sounds, entities, spawns, triggers, movers,
//! breakables, pickups, corpses, navigation graph, and bots with zero OpenGL,
//! texture, or model-mesh dependencies.

use std::collections::HashMap;
use std::path::Path;

use crate::engine::custom_maps::DataLayers;
use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::Geometry;
use crate::renderer::formats::smd::SmdModelData;

use super::loader_entities::{
    find_map_file_ci, parse_breakables, parse_effect_triggers, parse_entities,
    parse_gravity_controls, parse_gravity_triggers, parse_lifts, parse_map_triggers,
    parse_rotating_brushes, parse_rotator_triggers, parse_spawn_point, parse_target_speakers,
    parse_trigger_relays, parse_vec3, pickup_spec_for_classname, worldspawn_gravity,
    EffectTrigger, MovementSettings, PendingTrigger, TriggerRelay,
};
use super::sonic::EntitySlots;
use super::types::*;
use super::{world_patch_collision, PlayerCorpse};

/// Pure gameplay world state shared by headless servers, tests, and `LoadedMap`.
pub struct MapWorld {
    pub name: String,
    /// Worldspawn's initial `sv_gravity`; dynamic cvar changes are not yet modeled.
    pub gravity: f32,
    pub movement: MovementSettings,
    pub item_respawn: ItemRespawnSettings,
    pub door_sound_defaults: DoorSoundDefaults,
    pub bodyque_time: f32,
    pub weapons_stay: bool,
    pub allow_powerups: bool,
    pub team_game_pickups: bool,
    pub mark_time: f32,
    pub(super) collision: CollisionData,
    pub(super) patch_collision: Vec<crate::renderer::formats::patch_collision::PatchCollision>,
    pub(super) first_node: i32,
    pub(super) brush_radii: Vec<f32>,
    pub(super) area_portals: AreaPortalGraph,
    pub(super) sky_texture_infos: Vec<bool>,
    pub(super) surface_materials: Vec<Option<SurfaceMaterial>>,
    pub(super) surface_material_sounds: Vec<Option<SurfaceMaterialSounds>>,
    pub(super) surface_flags: Vec<u32>,
    /// Per-weapon first-person animation frame times parsed from `.sma`/`.sms`.
    pub(super) view_weapon_frame_times: [f32; 9],
    /// Bounding boxes for Domination marker models `[white, blue, red]`.
    pub(super) dom_mark_bounds: [Option<([f32; 3], [f32; 3])>; 3],
    pub spawn_pos: [f32; 3],
    pub spawn_yaw: f32,
    pub bot_spawns: Vec<([f32; 3], f32)>,
    pub(super) team_spawns: [Vec<([f32; 3], f32)>; 2],
    pub(crate) og_dm_spawns: Vec<([f32; 3], f32)>,
    pub(crate) og_team_spawns: [Vec<([f32; 3], f32)>; 2],
    pub(super) spawn_cursors: [std::cell::Cell<usize>; 3],
    pub ctf_bases: Option<[[f32; 3]; 2]>,
    pub dom_points: Vec<DominationPoint>,
    pub dom_scores: [i32; 2],
    pub(super) dom_clock: DominationClock,
    pub(super) dom_commander: crate::engine::bot_logic::DomCommanderState,
    /// Dynamic `sv_GameType` cvar (used by `EE_Main_Think` `0x100a1c00`, `"sex"`).
    pub sv_game_type: String,
    /// Dynamic `Developer` cvar (used by `EE_Main_Think` `0x100a1c00`, `|val - PI| < 0.0001`).
    pub developer_cvar: f32,
    /// Queued inter-bot `EE_*` events delivered across ticks.
    pub(super) ee_event_queue: Vec<crate::engine::ee_logic::EeEvent>,
    pub(super) bot_patrol_graph: Vec<crate::engine::bot_logic::PatrolPoint>,
    pub(super) bot_refpoint_clusters: Vec<crate::engine::bot_logic::RefPointCluster>,
    /// Persistent `g_byFastRandIndex` (`0x1046cc40`) index for `SearchReachableWaypointGraph`.
    pub(super) fast_rand_idx: u8,
    pub(crate) bot_entity_ids: crate::engine::sim::EntityIdAllocator,
    pub bots: Vec<BotActor>,
    pub jumppads: Vec<JumpPadTrigger>,
    pub teleports: Vec<TeleportTrigger>,
    pub hurts: Vec<HurtTrigger>,
    pub(super) hurt_clock: f32,
    pub(super) gravity_triggers: Vec<GravityTrigger>,
    pub(super) gravity_controls: Vec<RotatorTrigger>,
    pub(super) lifts: Vec<Lift>,
    pub(super) rotators: Vec<RotatingBrush>,
    pub(super) rotator_time: f32,
    pub(super) rotator_triggers: Vec<RotatorTrigger>,
    pub(super) effect_triggers: Vec<EffectTrigger>,
    pub(super) trigger_relays: Vec<TriggerRelay>,
    pub(super) pending_triggers: Vec<PendingTrigger>,
    pub(super) rotator_damage_cooldown: f32,
    pub(super) rotator_one_shots: Vec<(String, [f32; 3])>,
    pub(super) breakables: Vec<BreakableBrush>,
    pub(super) target_speakers: Vec<TargetSpeaker>,
    pub(super) last_break_sound: Option<String>,
    pub(super) powerup_respawned: bool,
    pub pickups: Vec<PickupItem>,
    pub(crate) entity_slots: EntitySlots,
    pub(super) player_corpses: Vec<PlayerCorpse>,
    pub(super) player_corpse_cursor: usize,
    pub(super) last_time: std::cell::Cell<f32>,
    /// Client visual queues flushed by `LoadedMap::flush_world_visual_events()`.
    pub(super) pending_blood_splatters: Vec<([f32; 3], [f32; 3], bool)>,
    pub(super) pending_bleed_marks: Vec<([f32; 3], bool)>,
    pub(super) pending_triggered_targets: Vec<String>,
    pub(super) pending_breakable_debris: Vec<([f32; 3], usize)>,
}

impl MapWorld {
    /// Read-only accessors for headless inspection and tests.
    pub fn surface_flags(&self) -> &[u32] {
        &self.surface_flags
    }

    pub fn surface_materials(&self) -> &[Option<SurfaceMaterial>] {
        &self.surface_materials
    }

    pub fn bot_patrol_graph(&self) -> &[crate::engine::bot_logic::PatrolPoint] {
        &self.bot_patrol_graph
    }

    pub fn mover_count(&self) -> usize {
        self.lifts.len() + self.rotators.len()
    }

    /// Exports layout-independent snapshots of all dynamic lifts and rotators.
    pub fn mover_snapshots(&self) -> Vec<crate::engine::sim::MoverSnapshot> {
        let mut out = Vec::with_capacity(self.lifts.len() + self.rotators.len());
        for lift in &self.lifts {
            out.push(crate::engine::sim::MoverSnapshot {
                kind: 0,
                submodel: lift.submodel.min(u16::MAX as usize) as u16,
                translation: lift.translation(),
                angle_deg: 0.0,
            });
        }
        for rot in &self.rotators {
            out.push(crate::engine::sim::MoverSnapshot {
                kind: 1,
                submodel: rot.submodel.min(u16::MAX as usize) as u16,
                translation: [0.0; 3],
                angle_deg: rot.angle(self.rotator_time),
            });
        }
        out
    }

    pub fn view_weapon_frame_times(&self) -> &[f32; 9] {
        &self.view_weapon_frame_times
    }

    /// Resets dynamic match entities, movers, pickups, breakables, bots, corpses,
    /// domination state, and visual queues back to their initial post-load state.
    pub fn reset_for_restart(&mut self) {
        self.pickups.retain(|p| p.despawn_timer.is_none());
        for p in &mut self.pickups {
            p.respawn_timer = 0.0;
            p.entity_slot = None;
        }
        for brk in &mut self.breakables {
            brk.broken = false;
            brk.health = brk.max_health;
            brk.respawn_timer = 0.0;
        }
        for lift in &mut self.lifts {
            if !lift.waypoints.is_empty() {
                let shift: [f32; 3] =
                    std::array::from_fn(|i| lift.initial_bounds_min[i] - lift.bounds_min[i]);
                lift.bounds_min = std::array::from_fn(|i| lift.bounds_min[i] + shift[i]);
                lift.bounds_max = std::array::from_fn(|i| lift.bounds_max[i] + shift[i]);
                lift.phase = LiftPhase::Up;
            } else {
                lift.phase = LiftPhase::Bottom;
            }
            lift.demo_translation = None;
            lift.offset = 0.0;
            lift.waypoint_idx = 0;
            lift.waypoint_wait = 0.0;
            lift.train_time = 0.0;
            lift.train_leg = None;
            lift.correction = None;
            lift.door_time = 0.0;
            lift.door_leg = None;
            lift.door_correction = None;
            lift.trigger_cooldown_until = 0.0;
            lift.damage_cooldown = 0.0;
            let open = (lift.spawnflags & 1) != 0;
            lift.portal_open = open;
            if let Some((a, b)) = lift.portal_areas {
                self.area_portals.set_portal(a, b, open);
            }
        }
        for rot in &mut self.rotators {
            rot.active = rot.starts_on;
            rot.base_angle = 0.0;
            rot.changed_at = 0.0;
            rot.simulation_time = None;
            rot.door_phase = LiftPhase::Bottom;
            rot.door_angle = 0.0;
            let open = false;
            rot.portal_open = open;
            if let Some((a, b)) = rot.portal_areas {
                self.area_portals.set_portal(a, b, open);
            }
        }
        for pt in &mut self.dom_points {
            pt.owner_team = 0;
        }
        self.dom_scores = [0, 0];
        self.dom_clock = Default::default();
        self.dom_commander = Default::default();
        self.bots.clear();
        self.bot_entity_ids = Default::default();
        for cursor in &self.spawn_cursors {
            cursor.set(0);
        }
        self.fast_rand_idx = 0;
        self.ee_event_queue.clear();
        self.player_corpses.clear();
        self.player_corpse_cursor = 0;
        self.entity_slots = Default::default();
        self.rotator_time = 0.0;
        self.rotator_damage_cooldown = 0.0;
        self.rotator_one_shots.clear();
        self.pending_triggers.clear();
        self.hurt_clock = 0.0;
        self.last_break_sound = None;
        self.powerup_respawned = false;
        self.last_time.set(0.0);
        self.pending_blood_splatters.clear();
        self.pending_bleed_marks.clear();
        self.pending_triggered_targets.clear();
        self.pending_breakable_debris.clear();
    }

    /// Return the actual BSP impact surface normal between `start` and `end`, falling back to
    /// `fallback` if the trace does not intersect world geometry.
    pub fn surface_normal_at_hit(&self, start: [f32; 3], end: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
        let dx = end[0] - start[0];
        let dy = end[1] - start[1];
        let dz = end[2] - start[2];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len > 1e-3 {
            let ext = [
                end[0] + dx / len * 4.0,
                end[1] + dy / len * 4.0,
                end[2] + dz / len * 4.0,
            ];
            if let Ok(hit) = self.trace_world_box(start, ext, [0.0; 3], [0.0; 3])
                && hit.fraction < 1.0
                && !hit.start_solid
            {
                return super::types::normalize3_or(hit.normal, fallback);
            }
        }
        fallback
    }
}

/// Optional precomputed asset metadata passed by `LoadedMap` loading so `.smd`/`.sma`
/// files are not parsed twice when GPU models are already loaded.
pub(super) struct WorldAssetHints {
    pub(super) sky_texture_infos: Vec<bool>,
    pub(super) surface_materials: Vec<Option<SurfaceMaterial>>,
    pub(super) surface_material_sounds: Vec<Option<SurfaceMaterialSounds>>,
    pub(super) surface_flags: Vec<u32>,
    pub(super) pickups: Vec<PickupItem>,
    pub(super) pickup_bounds: Vec<([f32; 3], [f32; 3])>,
    pub(super) view_weapon_frame_times: [f32; 9],
    pub(super) dom_mark_bounds: [Option<([f32; 3], [f32; 3])>; 3],
    pub(super) target_speakers: Vec<TargetSpeaker>,
    pub(super) parsed_lifts: Vec<(usize, Lift)>,
    pub(super) parsed_rotators: Vec<(usize, RotatingBrush)>,
    pub(super) rotator_triggers: Vec<RotatorTrigger>,
    pub(super) effect_triggers: Vec<EffectTrigger>,
    pub(super) trigger_relays: Vec<TriggerRelay>,
    pub(super) breakables: Vec<BreakableBrush>,
}

/// Pure-CPU surface material, sound, flag, and sky classification from `Geometry::texture_info`.
pub(super) fn load_surface_materials_and_flags(
    geometry: &Geometry,
    scripts: Option<&EffectorScriptIndex>,
    declared_material_sounds: &HashMap<String, SurfaceMaterialSounds>,
) -> (
    Vec<Option<SurfaceMaterial>>,
    Vec<Option<SurfaceMaterialSounds>>,
    Vec<u32>,
    Vec<bool>,
) {
    let n = geometry.texture_info.len();
    let mut surface_materials = Vec::with_capacity(n);
    let mut surface_material_sounds = Vec::with_capacity(n);
    let mut surface_flags = Vec::with_capacity(n);
    let mut sky_texture_infos = Vec::with_capacity(n);
    for info in &geometry.texture_info {
        let (surf_mat, surf_sounds) = if info.flags & SURF_NODRAW != 0 {
            (None, None)
        } else {
            let mat_name = scripts.as_ref().and_then(|index| {
                std::str::from_utf8(&info.name)
                    .ok()
                    .and_then(|name| effector_surface_material_name(name, index))
            });
            let mat = mat_name
                .as_deref()
                .map(SurfaceMaterial::from_material_name)
                .unwrap_or(SurfaceMaterial::Beton);
            let sounds = mat_name
                .as_deref()
                .and_then(|name| declared_material_sounds.get(&name.to_ascii_lowercase()).cloned())
                .or_else(|| Some(SurfaceMaterialSounds::from(mat)));
            (Some(mat), sounds)
        };
        surface_materials.push(surf_mat);
        surface_material_sounds.push(surf_sounds);
        surface_flags.push(info.flags);
        let is_sky_script = scripts
            .and_then(|index| {
                let name = std::str::from_utf8(&info.name).ok()?;
                let tokens = index.get(name)?;
                Some(tokens.iter().any(|t| t.eq_ignore_ascii_case("skybox"))
                    || tokens.windows(2).any(|w| w[0].eq_ignore_ascii_case("skyparms")))
            })
            .unwrap_or(false);
        sky_texture_infos.push((info.flags & 4) != 0 || is_sky_script);
    }
    (surface_materials, surface_material_sounds, surface_flags, sky_texture_infos)
}

/// Pure-CPU weapon frame times parsed from `models/<weapon>/<weapon>.{sma,sms}`.
pub(super) fn parse_weapon_frame_times_headless(layers: Option<&DataLayers>) -> [f32; 9] {
    let mut times = [0.033f32; 9];
    let Some(d) = layers else {
        return times;
    };
    for (idx, wdef) in WEAPONS.iter().enumerate() {
        let basename = wdef.hand_smd.rsplit('/').next().unwrap_or("").trim_end_matches(".smd");
        let animation_file = format!("{basename}.sma");
        let script_file = format!("{basename}.sms");
        let action = d
            .find_relative_file_ci(&["models", basename, &animation_file])
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| crate::renderer::formats::sma::parse_actions(&bytes).ok())
            .or_else(|| {
                d.find_relative_file_ci(&["models", basename, &script_file])
                    .and_then(|path| std::fs::read_to_string(path).ok())
                    .and_then(|text| crate::renderer::formats::sms_animation::parse_player_actions(&text).ok())
            })
            .and_then(|actions| actions.into_iter().next());
        if let Some(ft) = action
            .and_then(|a| a.frame_time)
            .filter(|t| t.is_finite() && *t > 0.0)
        {
            times[idx] = ft;
        }
    }
    times
}

/// Pure-CPU Domination marker bounding boxes parsed from `models/level/{white,blue,red}mark.smd`.
pub(super) fn parse_dom_mark_bounds_headless(
    layers: Option<&DataLayers>,
) -> [Option<([f32; 3], [f32; 3])>; 3] {
    let load_bounds = |filename: &str| -> Option<([f32; 3], [f32; 3])> {
        let d = layers?;
        let path = d.find_relative_file_ci(&["models", "level", filename])?;
        let bytes = std::fs::read(path).ok()?;
        let mut mesh = SmdModelData::parse(&bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        Some(mesh.render_bounds())
    };
    [
        load_bounds("whitemark.smd"),
        load_bounds("bluemark.smd"),
        load_bounds("redmark.smd"),
    ]
}

/// Pure-CPU pickup entity parsing with SMD bounding boxes (zero textures or model storage).
fn load_pickups_headless(
    metadata: &SlvMetadata,
    layers: Option<&DataLayers>,
) -> (Vec<PickupItem>, Vec<([f32; 3], [f32; 3])>) {
    let mut pickups = Vec::new();
    let mut bounds_cache: HashMap<&'static str, ([f32; 3], [f32; 3])> = HashMap::new();
    let mut model_indices: HashMap<&'static str, usize> = HashMap::new();
    let mut pickup_bounds = Vec::new();
    let Some(d) = layers else {
        return (pickups, pickup_bounds);
    };
    let obj_text = String::from_utf8_lossy(&metadata.objects);
    for ent in parse_entities(&obj_text) {
        let Some(classname) = ent.get("classname") else {
            continue;
        };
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
        let (model_index, bounds) = if let Some(&idx) = model_indices.get(smd_rel) {
            (idx, bounds_cache[smd_rel])
        } else {
            let parts: Vec<&str> = std::iter::once("models").chain(smd_rel.split('/')).collect();
            let Some(smd_path) = d.find_relative_file_ci(&parts) else {
                continue;
            };
            let Ok(smd_bytes) = std::fs::read(&smd_path) else {
                continue;
            };
            let Ok(mut mesh) = SmdModelData::parse_view_weapon(&smd_bytes) else {
                continue;
            };
            mesh.prepare_rigid_player_preview();
            let b = mesh.render_bounds();
            let idx = pickup_bounds.len();
            pickup_bounds.push(b);
            bounds_cache.insert(smd_rel, b);
            model_indices.insert(smd_rel, idx);
            (idx, b)
        };
        let _ = bounds;
        pickups.push(PickupItem {
            entity_slot: None,
            origin,
            yaw,
            kind,
            model_index,
            respawn_timer: 0.0,
            despawn_timer: None,
            drop_to_floor: ent
                .get("spawnflags")
                .and_then(|v| v.parse::<u32>().ok())
                .is_none_or(|flags| flags & 0x1000 == 0),
            mins: [-16.0; 3],
            maxs: [16.0; 3],
        });
    }
    (pickups, pickup_bounds)
}

/// Shared gameplay world construction used by both [`load_headless_map_with_layers`]
/// and `LoadedMap` loading.
pub(super) fn build_map_world(
    display_name: String,
    metadata: &SlvMetadata,
    collision: CollisionData,
    geometry: &Geometry,
    layers: Option<&DataLayers>,
    scripts: Option<&EffectorScriptIndex>,
    hints: Option<WorldAssetHints>,
) -> MapWorld {
    let first_node = metadata.submodels.first().map_or(0, |m| m.source_words[0]);
    let object_text = String::from_utf8_lossy(&metadata.objects);
    let entities = parse_entities(&object_text);

    let (
        sky_texture_infos,
        surface_materials,
        surface_material_sounds,
        surface_flags,
        pickups,
        pickup_bounds,
        view_weapon_frame_times,
        dom_mark_bounds,
        target_speakers,
        mut parsed_lifts,
        mut parsed_rotators,
        rotator_triggers,
        effect_triggers,
        trigger_relays,
        breakables,
    ) = if let Some(h) = hints {
        (
            h.sky_texture_infos,
            h.surface_materials,
            h.surface_material_sounds,
            h.surface_flags,
            h.pickups,
            h.pickup_bounds,
            h.view_weapon_frame_times,
            h.dom_mark_bounds,
            h.target_speakers,
            h.parsed_lifts,
            h.parsed_rotators,
            h.rotator_triggers,
            h.effect_triggers,
            h.trigger_relays,
            h.breakables,
        )
    } else {
        let declared_material_sounds = scripts
            .map(parse_declared_material_sounds)
            .unwrap_or_default();
        let (surface_materials, surface_material_sounds, surface_flags, sky_texture_infos) =
            load_surface_materials_and_flags(geometry, scripts, &declared_material_sounds);
        let parsed_lifts = parse_lifts(&metadata.objects, &metadata.submodels);
        let parsed_rotators = parse_rotating_brushes(&metadata.objects, &metadata.submodels);
        let rotator_triggers =
            parse_rotator_triggers(&metadata.objects, &metadata.submodels, &parsed_rotators);
        let effect_triggers = parse_effect_triggers(&entities, &metadata.submodels, &parsed_lifts);
        let trigger_relays = parse_trigger_relays(&entities);
        let breakables = parse_breakables(&entities, &metadata.submodels);
        let target_speakers = parse_target_speakers(&entities);
        let (pickups, pickup_bounds) = load_pickups_headless(metadata, layers);
        let view_weapon_frame_times = parse_weapon_frame_times_headless(layers);
        let dom_mark_bounds = parse_dom_mark_bounds_headless(layers);
        (
            sky_texture_infos,
            surface_materials,
            surface_material_sounds,
            surface_flags,
            pickups,
            pickup_bounds,
            view_weapon_frame_times,
            dom_mark_bounds,
            target_speakers,
            parsed_lifts,
            parsed_rotators,
            rotator_triggers,
            effect_triggers,
            trigger_relays,
            breakables,
        )
    };

    let mut min_pt = [f32::INFINITY; 3];
    let mut max_pt = [f32::NEG_INFINITY; 3];
    for v in &geometry.vertices {
        for axis in 0..3 {
            min_pt[axis] = min_pt[axis].min(v.position[axis]);
            max_pt[axis] = max_pt[axis].max(v.position[axis]);
        }
    }
    let fallback_pos = if min_pt[0].is_finite() {
        [
            (min_pt[0] + max_pt[0]) * 0.5,
            (min_pt[1] + max_pt[1]) * 0.5,
            (min_pt[2] + max_pt[2]) * 0.5,
        ]
    } else {
        [0.0, 64.0, 0.0]
    };
    let (raw_spawn, spawn_yaw) = parse_spawn_point(&metadata.objects).unwrap_or((fallback_pos, 0.0));
    let bot_spawns = entities
        .iter()
        .filter_map(|ent| {
            let classname = ent.get("classname")?;
            if !classname.eq_ignore_ascii_case("info_player_deathmatch")
                && !classname.eq_ignore_ascii_case("info_player_start")
            {
                return None;
            }
            let position = ent.get("origin").and_then(parse_vec3)?;
            let angle = ent
                .get("angle")
                .and_then(|a| a.parse::<f32>().ok())
                .filter(|a| a.is_finite())
                .unwrap_or(0.0);
            Some((position, angle))
        })
        .collect();
    let team_spawns: [Vec<([f32; 3], f32)>; 2] = std::array::from_fn(|team| {
        let wanted = format!("info_player_team{}", team + 1);
        entities
            .iter()
            .filter_map(|ent| {
                if !ent.get("classname")?.eq_ignore_ascii_case(&wanted) {
                    return None;
                }
                let position = ent.get("origin").and_then(parse_vec3)?;
                let yaw = ent
                    .get("angle")
                    .and_then(|a| a.parse::<f32>().ok())
                    .filter(|a| a.is_finite())
                    .unwrap_or(0.0);
                Some((position, yaw))
            })
            .collect()
    });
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
    let flag_ent = |name: &str| {
        entities.iter().find_map(|ent| {
            if !ent.get("classname")?.eq_ignore_ascii_case(name) {
                return None;
            }
            let origin = ent.get("origin").and_then(parse_vec3)?;
            let spawnflags = ent.get("spawnflags").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            Some((origin, spawnflags))
        })
    };
    let blue_flag_ent = flag_ent("team_CTF_blueflag");
    let red_flag_ent = flag_ent("team_CTF_redflag");
    let ctf_bases = blue_flag_ent.zip(red_flag_ent).map(|((b, _), (r, _))| [b, r]);
    let ctf_base_spawnflags = blue_flag_ent.zip(red_flag_ent).map(|((_, bs), (_, rs))| [bs, rs]);
    let dom_points: Vec<DominationPoint> = entities
        .iter()
        .filter_map(|ent| {
            if !ent.get("classname")?.eq_ignore_ascii_case("team_cpoint") {
                return None;
            }
            let origin = ent.get("origin").and_then(parse_vec3)?;
            Some(DominationPoint { origin, owner_team: 0 })
        })
        .collect();
    let (jumppads, teleports, hurts) = parse_map_triggers(&metadata.objects, &metadata.submodels);
    let gravity_triggers = parse_gravity_triggers(&metadata.objects, &metadata.submodels);
    let gravity_controls =
        parse_gravity_controls(&metadata.objects, &metadata.submodels, &gravity_triggers);
    let patch_collision = world_patch_collision(geometry, &collision, first_node, &metadata.submodels);

    let mut area_portals = AreaPortalGraph::from_leaves(&collision.leaves);
    for (_, lift) in &mut parsed_lifts {
        if lift.waypoints.is_empty() {
            let bmin = [lift.bounds_min[0] - 1.0, lift.bounds_min[1] - 1.0, lift.bounds_min[2] - 1.0];
            let bmax = [lift.bounds_max[0] + 1.0, lift.bounds_max[1] + 1.0, lift.bounds_max[2] + 1.0];
            lift.portal_areas = super::collect_box_areas(&collision, first_node, bmin, bmax);
            if lift.portal_open && let Some((a1, a2)) = lift.portal_areas {
                area_portals.set_portal(a1, a2, true);
            }
        }
    }
    for (_, rot) in &mut parsed_rotators {
        if rot.door_target_angle.is_some() {
            let bmin = [rot.bounds_min[0] - 1.0, rot.bounds_min[1] - 1.0, rot.bounds_min[2] - 1.0];
            let bmax = [rot.bounds_max[0] + 1.0, rot.bounds_max[1] + 1.0, rot.bounds_max[2] + 1.0];
            rot.portal_areas = super::collect_box_areas(&collision, first_node, bmin, bmax);
            if rot.portal_open && let Some((a1, a2)) = rot.portal_areas {
                area_portals.set_portal(a1, a2, true);
            }
        }
    }

    let mut world = MapWorld {
        name: display_name,
        gravity: worldspawn_gravity(&entities),
        movement: MovementSettings::from_worldspawn(&entities),
        item_respawn: ItemRespawnSettings::default(),
        door_sound_defaults: DoorSoundDefaults::default(),
        bodyque_time: 10.0,
        weapons_stay: false,
        allow_powerups: true,
        team_game_pickups: false,
        mark_time: 200.0,
        collision,
        patch_collision,
        first_node,
        brush_radii: metadata.submodels.iter().map(|m| m.radius).collect(),
        area_portals,
        sky_texture_infos,
        surface_materials,
        surface_material_sounds,
        surface_flags,
        view_weapon_frame_times,
        dom_mark_bounds,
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
        bot_entity_ids: Default::default(),
        bots: Vec::new(),
        jumppads,
        teleports: Vec::new(),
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
        breakables,
        target_speakers,
        last_break_sound: None,
        powerup_respawned: false,
        pickups,
        entity_slots: Default::default(),
        player_corpses: Vec::new(),
        player_corpse_cursor: 0,
        last_time: std::cell::Cell::new(0.0),
        pending_blood_splatters: Vec::new(),
        pending_bleed_marks: Vec::new(),
        pending_triggered_targets: Vec::new(),
        pending_breakable_debris: Vec::new(),
    };

    for i in 0..world.pickups.len() {
        let (origin, kind, model_index, drop_to_floor) = {
            let pickup = &world.pickups[i];
            (pickup.origin, pickup.kind, pickup.model_index, pickup.drop_to_floor)
        };
        let (mut min, mut max) = pickup_bounds[model_index];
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
            if matches!(kind, PickupKind::Ammo { .. }) {
                max[2] = 16.0;
            }
        }
        world.pickups[i].mins = min;
        world.pickups[i].maxs = max;
        if drop_to_floor {
            world.pickups[i].origin = if is_unregistered_item {
                world.drop_unregistered_item_to_floor(origin, min, max)
            } else {
                world.drop_pickup_to_world_and_objects(origin, min, max)
            };
        }
    }
    if let (Some(mut bases), Some(flags)) = (world.ctf_bases, ctf_base_spawnflags) {
        for i in 0..2 {
            if (flags[i] & 0x1000) == 0
                && let Ok(hit) = world.trace_world_box(
                    bases[i],
                    [bases[i][0], bases[i][1], bases[i][2] - 2000.0],
                    [-16.0; 3],
                    [16.0; 3],
                )
                && !hit.start_solid
                && hit.fraction < 1.0
            {
                bases[i][2] -= 2000.0 * hit.fraction;
            }
        }
        world.ctf_bases = Some(bases);
    }
    world.spawn_pos = world.resolve_spawn_feet(raw_spawn);
    world.bot_spawns = world
        .bot_spawns
        .iter()
        .map(|&(p, yaw)| (world.resolve_spawn_feet(p), yaw))
        .collect();
    world.team_spawns = std::array::from_fn(|team| {
        world.team_spawns[team]
            .iter()
            .map(|&(p, yaw)| (world.resolve_spawn_feet(p), yaw))
            .collect()
    });
    world.teleports = teleports
        .into_iter()
        .map(|mut tp| {
            tp.dest_origin = world.resolve_spawn_feet(tp.dest_origin);
            tp
        })
        .collect();
    world
}

/// Loads a map's gameplay world without OpenGL, lightmaps, textures, or GPU uploads.
pub fn load_headless_map(
    map_name: &str,
    maps_dir: &Path,
    data_dir: Option<&Path>,
) -> Result<MapWorld, String> {
    let path = find_map_file_ci(maps_dir, map_name)
        .ok_or_else(|| format!("map '{map_name}' not found in {}", maps_dir.display()))?;
    let layers = data_dir.map(|d| DataLayers::single(d.to_path_buf()));
    load_headless_map_with_layers(&path, layers.as_ref())
}

/// Loads a specific `.slv` file into a GPU-free [`MapWorld`] using an ordered `DataLayers` stack.
pub fn load_headless_map_with_layers(
    path: &Path,
    layers: Option<&DataLayers>,
) -> Result<MapWorld, String> {
    let display_name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let metadata = SlvMetadata::parse(&bytes).map_err(|e| format!("SLV metadata error: {e:?}"))?;
    let collision =
        CollisionData::parse(&bytes).map_err(|e| format!("SLV collision error: {e:?}"))?;
    let geometry = Geometry::parse(&bytes).map_err(|e| format!("SLV geometry error: {e:?}"))?;
    let scripts = layers.and_then(|l| EffectorScriptIndex::scan_directories(&l.roots).ok());
    let mut world = build_map_world(
        display_name,
        &metadata,
        collision,
        &geometry,
        layers,
        scripts.as_ref(),
        None,
    );
    if let Some(l) = layers {
        world.reload_bot_navigation_layered(l);
    }
    Ok(world)
}
