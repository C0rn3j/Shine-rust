//! Player model loading, bot spawning/appending, and navigation graph reload.

use std::path::Path;
#[cfg(feature = "frontend")]
use crate::renderer::formats::effector::EffectorScriptIndex;
use super::super::types::*;
use super::super::*;

#[cfg(feature = "frontend")]
fn player_effective_nomipmaps(
    default_effector: &[u8],
    team_game: bool,
    team: Option<&[u8]>,
    scripts: Option<&EffectorScriptIndex>,
) -> bool {
    let color = match (team_game, team) {
        (true, Some(b"1")) => Some("blue"),
        (true, Some(b"2")) => Some("red"),
        _ => None,
    };
    if let Some(color) = color
        && let Ok(default) = std::str::from_utf8(default_effector)
        && let Some((model, _)) = default.rsplit_once('_')
    {
        let candidate = format!("{model}_{color}0");
        if scripts.and_then(|s| s.get(&candidate)).is_some() {
            return effector_has_nomipmaps(candidate.as_bytes(), scripts);
        }
    }
    effector_has_nomipmaps(default_effector, scripts)
}

#[cfg(feature = "frontend")]
pub(in crate::frontend::map_view) fn load_player_model_for_team_layered<F>(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
    team_game: bool,
    team: Option<&[u8]>,
    scripts: Option<&EffectorScriptIndex>,
    upload_texture: &mut F,
) -> Option<(LoadedBotModel, u32)>
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    let safe_name = !model.is_empty() && model.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if !safe_name {
        return None;
    }
    let filename = format!("{}.smd", String::from_utf8_lossy(model));
    let smd_path = layers.find_relative_file_ci(&["models", "players", &filename])?;
    let meta = std::fs::metadata(&smd_path).ok()?;
    let cache_key = (
        smd_path.clone(),
        meta.len(),
        meta.modified().ok(),
        layers.roots.clone(),
    );
    type ModelTemplate = (
        crate::renderer::formats::smd::SmdModelData,
        Vec<crate::renderer::formats::sma::Action>,
        Option<f32>,
        Option<usize>,
        Vec<Option<usize>>,
        bool,
    );
    type ModelCache = std::collections::HashMap<
        (std::path::PathBuf, u64, Option<std::time::SystemTime>, Vec<std::path::PathBuf>),
        std::sync::Arc<ModelTemplate>,
    >;
    static MODEL_CACHE: std::sync::OnceLock<std::sync::Mutex<ModelCache>> =
        std::sync::OnceLock::new();
    let cache = MODEL_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let template = if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(&cache_key)
    {
        std::sync::Arc::clone(hit)
    } else {
        let bytes = std::fs::read(&smd_path).ok()?;
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&bytes).ok()?;
        mesh.prepare_rigid_player_preview();
        let weapon_bone = mesh.skeleton.as_ref()
            .and_then(|s| player_weapon_bone_layered(layers, model, &s.bone_names));
        let mut vertex_group = vec![None; mesh.vertices.len()];
        if let Some(skel) = mesh.skeleton.as_ref() {
            let bone_groups = player_alias_groups_layered(layers, model, &skel.bone_names);
            let vg_len = vertex_group.len();
            for (bone_idx, &(start, count)) in skel.vertex_ranges.iter().enumerate() {
                let group = bone_groups.get(bone_idx).copied().flatten();
                if group.is_some() {
                    let start = start.min(vg_len);
                    let end = start.saturating_add(count).min(vg_len);
                    for slot in &mut vertex_group[start..end] {
                        *slot = group;
                    }
                }
            }
        }
        let is_robotic = is_robotic_player_model(model);
        let (mut actions, anim_scale) = player_animation_actions_and_scale_layered(layers, model);
        // OG `ApplySmdActionTracks` (`0x2001fbe0`) indexes tracks by the bone
        // ordinal resolved against `pOwner_model` (`baster.smd`), not by name.
        // Shipped player models without a `.sma` (`fatman`, `paul`, `kc_301f`,
        // `RD_600M`, `Rock_Ray`) swap `R_thumb1..3` and `R_finger1..3` names at
        // ordinals `27..32`.
        if anim_scale.is_some()
            && let Some(sk) = mesh.skeleton.as_ref()
        {
            for action in &mut actions {
                if action.tracks.len() + 1 == sk.bone_names.len() {
                    for (track, name) in action.tracks.iter_mut().zip(&sk.bone_names) {
                        track.bone_name.clone_from(name);
                    }
                }
            }
        }
        let arc = std::sync::Arc::new((mesh, actions, anim_scale, weapon_bone, vertex_group, is_robotic));
        if let Ok(mut guard) = cache.lock() {
            guard.insert(cache_key, std::sync::Arc::clone(&arc));
        }
        arc
    };
    let (mesh, actions, anim_scale, weapon_bone, vertex_group, is_robotic) = (*template).clone();
    let cull_mode = scripts.and_then(|index| index.get(std::str::from_utf8(&mesh.default_effector).ok()?))
        .and_then(|tokens| super::super::loader_materials::effector_cull_mode(tokens)).unwrap_or(2);
    let texture_id = player_team_texture_name(&mesh.default_effector, team_game, team, scripts)
        .and_then(|name| upload_texture(&name))
        .filter(|&id| id != 0)
        .or_else(|| resolve_smd_texture_name(&mesh.default_effector, scripts)
            .and_then(|name| upload_texture(&name)))
        .unwrap_or(0);
    Some((
        LoadedBotModel {
            lods: Vec::new(),
            model: LoadedPickupModel { mesh, texture_id, lighting_diffuse: true, cull_mode },
            actions,
            anim_scale,
            weapon_bone,
            vertex_group,
            is_robotic,
        },
        texture_id,
    ))
}

enum BotSpawnSelection {
    Lab,
    PreviewFurthestFromPlayer,
    OgRules { use_team_spawns: bool },
}


impl MapWorld {
    pub(crate) fn reload_bot_navigation_layered(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
    ) -> usize {
        self.reload_navigation(layers, true)
    }

    pub fn spawn_bots_og_rules_headless(
        &mut self,
        data: &Path,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        use_team_spawns: bool,
    ) -> Vec<String> {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.spawn_bots_og_rules_headless_with_layers(&layers, roster, team_game, use_team_spawns)
    }

    pub fn spawn_bots_og_rules_headless_with_layers(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        use_team_spawns: bool,
    ) -> Vec<String> {
        self.bots.clear();
        self.bot_patrol_graph.clear();
        self.bot_refpoint_clusters.clear();
        self.reload_navigation(layers, true);
        self.spawn_bots_with_selection_headless(
            layers,
            roster,
            team_game,
            BotSpawnSelection::OgRules { use_team_spawns },
        )
    }

    pub fn spawn_bots_headless(
        &mut self,
        data: &Path,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
    ) -> Vec<String> {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.spawn_bots_headless_with_layers(&layers, roster, team_game)
    }

    pub fn spawn_bots_headless_with_layers(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
    ) -> Vec<String> {
        self.bots.clear();
        self.bot_patrol_graph.clear();
        self.bot_refpoint_clusters.clear();
        self.reload_navigation(layers, true);
        self.spawn_bots_with_selection_headless(
            layers,
            roster,
            team_game,
            BotSpawnSelection::PreviewFurthestFromPlayer,
        )
    }

    fn spawn_bots_with_selection_headless(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        selection: BotSpawnSelection,
    ) -> Vec<String> {
        let mut spawns = self.bot_spawns.clone();
        if team_game {
            spawns.extend(self.team_spawns.iter().flatten().copied());
        }
        spawns.retain(|(p, _)| (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>() > 32.0 * 32.0);
        spawns.sort_by(|a, b| {
            let distance = |p: [f32; 3]| (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>();
            distance(b.0).total_cmp(&distance(a.0))
        });
        let mut distinct: Vec<([f32; 3], f32)> = Vec::new();
        for spawn in spawns {
            if distinct.iter().all(|other| (0..3).map(|i| (spawn.0[i] - other.0[i]).powi(2)).sum::<f32>() > 32.0 * 32.0) {
                distinct.push(spawn);
            }
        }
        let mut team_used_counts: [Vec<u32>; 2] = [
            vec![0; self.og_team_spawns[0].len()],
            vec![0; self.og_team_spawns[1].len()],
        ];
        let mut spawn_rng: u32 = self.rotator_time.to_bits() ^ 0x1011_46c0;
        let occupied_og = |p: [f32; 3], used: &[[f32; 3]]| {
            used.iter().any(|other| {
                (p[0] - other[0]).abs() < 31.0
                    && (p[1] - other[1]).abs() < 31.0
                    && p[2] < other[2] + 64.0
                    && p[2] + 64.0 > other[2]
            })
        };
        let mut warnings = Vec::new();
        let mut used: Vec<_> = self.bots.iter().map(|b| b.feet).collect();
        for entry in roster {
            let index = used.len();
            let spawn: Option<([f32; 3], f32)> = match selection {
                BotSpawnSelection::Lab => Some((self.spawn_pos, 270.0)),
                BotSpawnSelection::PreviewFurthestFromPlayer => {
                    let preferred = if team_game {
                        match entry.option(b"t") { Some(b"1") => Some(0), Some(b"2") => Some(1), _ => None }
                    } else { None };
                    let available = |p: &[f32; 3]| used.iter().all(|other: &[f32; 3]|
                        (0..3).map(|i| (p[i] - other[i]).powi(2)).sum::<f32>() > 32.0 * 32.0);
                    preferred.and_then(|team| self.team_spawns[team].iter()
                        .find(|(p, _)| available(p) && (0..3).map(|i| (p[i] - self.spawn_pos[i]).powi(2)).sum::<f32>() > 32.0 * 32.0))
                        .or_else(|| distinct.iter().find(|(p, _)| available(p)))
                        .copied()
                }
                BotSpawnSelection::OgRules { use_team_spawns } => {
                    let team_choice = if use_team_spawns {
                        let ti = match entry.option(b"t") {
                            Some(b"1") => Some(0),
                            Some(b"2") => Some(1),
                            _ => None,
                        };
                        ti.filter(|&t| !self.og_team_spawns[t].is_empty()).map(|t| {
                            let list = &self.og_team_spawns[t];
                            let counts = &mut team_used_counts[t];
                            let pick = counts
                                .iter()
                                .position(|&c| c == 0)
                                .or_else(|| {
                                    list.iter()
                                        .enumerate()
                                        .filter(|(_, (p, _))| !occupied_og(*p, &used))
                                        .min_by_key(|(i, _)| counts[*i])
                                        .map(|(i, _)| i)
                                })
                                .unwrap_or(0);
                            counts[pick] = counts[pick].saturating_add(1);
                            list[pick]
                        })
                    } else {
                        None
                    };
                    team_choice.or_else(|| {
                        if !self.og_dm_spawns.is_empty() {
                            let cands1: Vec<([f32; 3], f32)> = self
                                .og_dm_spawns
                                .iter()
                                .copied()
                                .filter(|&(p, _)| !occupied_og(p, &used))
                                .take(128)
                                .collect();
                            let first = if !cands1.is_empty() {
                                let pick = (super::super::types::lcg_rand_i32(&mut spawn_rng) as usize) % cands1.len();
                                cands1[pick]
                            } else {
                                self.og_dm_spawns[0]
                            };
                            let cands2: Vec<([f32; 3], f32)> = self
                                .og_dm_spawns
                                .iter()
                                .copied()
                                .filter(|&(p, _)| {
                                    !occupied_og(p, &used)
                                        && !occupied_og(p, std::slice::from_ref(&first.0))
                                })
                                .take(128)
                                .collect();
                            if !cands2.is_empty() {
                                let pick = (super::super::types::lcg_rand_i32(&mut spawn_rng) as usize) % cands2.len();
                                Some(cands2[pick])
                            } else {
                                Some(first)
                            }
                        } else {
                            self.bot_spawns.first().copied().or(Some((self.spawn_pos, self.spawn_yaw)))
                        }
                    })
                }
            };
            let Some((feet, yaw)) = spawn else {
                warnings.push(format!("No distinct spawn for bot {}", String::from_utf8_lossy(&entry.logic)));
                continue;
            };
            let safe_name = |v: &[u8]| !v.is_empty() && v.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
            if !safe_name(&entry.logic) {
                warnings.push("Invalid bot logic name".to_string());
                continue;
            }
            let logic_stem = String::from_utf8_lossy(&entry.logic);
            let logic_name = format!("{logic_stem}.map");
            let ini_name = format!("{logic_stem}.ini");
            let Some((script_path, script_len, script_mtime, script_bytes)) =
                read_map_or_7z_ci_layered_arc(layers, "Scripts", &logic_stem)
            else {
                warnings.push(format!("Cannot load bot logic {logic_name}"));
                continue;
            };
            let ini_sig = layers
                .roots
                .iter()
                .find_map(|root| find_relative_file_ci(root, &["Scripts", &ini_name]))
                .and_then(|p| {
                    let meta = std::fs::metadata(&p).ok()?;
                    Some((p, meta.len(), meta.modified().ok()))
                });
            type ScriptCacheVal = (
                Vec<crate::engine::bot_logic::LogicEntity>,
                crate::engine::bot_logic::BotIdealProfile,
                crate::engine::bot_logic::BotSayBank,
            );
            type ScriptCacheKey = (
                std::path::PathBuf,
                u64,
                Option<std::time::SystemTime>,
                Option<(std::path::PathBuf, u64, Option<std::time::SystemTime>)>,
            );
            static SCRIPT_CACHE: std::sync::OnceLock<
                std::sync::Mutex<std::collections::HashMap<ScriptCacheKey, std::sync::Arc<ScriptCacheVal>>>,
            > = std::sync::OnceLock::new();
            let s_key = (script_path, script_len, script_mtime, ini_sig.clone());
            let s_cache = SCRIPT_CACHE
                .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
            let script_data = if let Ok(guard) = s_cache.lock()
                && let Some(hit) = guard.get(&s_key)
            {
                std::sync::Arc::clone(hit)
            } else {
                let Ok(logic) = crate::engine::bot_logic::parse(&script_bytes) else {
                    warnings.push(format!("Cannot load bot logic {logic_name}"));
                    continue;
                };
                let ideal_profile = crate::engine::bot_logic::BotIdealProfile::from_entities(&logic);
                let say_bank = ini_sig
                    .as_ref()
                    .and_then(|(p, _, _)| std::fs::read(p).ok())
                    .map(|bytes| crate::engine::bot_logic::BotSayBank::parse_ini(&bytes))
                    .unwrap_or_default();
                let arc = std::sync::Arc::new((logic, ideal_profile, say_bank));
                if let Ok(mut guard) = s_cache.lock() {
                    guard.insert(s_key, std::sync::Arc::clone(&arc));
                }
                arc
            };
            let (logic, ideal_profile, say_bank) = (*script_data).clone();
            let spawn_time = self.rotator_time;
            let bname = String::from_utf8_lossy(entry.option(b"n").unwrap_or(&entry.logic));
            let blogic = String::from_utf8_lossy(&entry.logic);
            let bteam = entry.option(b"t").and_then(|v| std::str::from_utf8(v).ok()).unwrap_or("0");
            let bskill = entry.option(b"s").and_then(|v| std::str::from_utf8(v).ok()).unwrap_or("0");
            crate::frontend::log_line(&format!(
                "[AI_SPAWN] bot={} name={bname} logic={blogic} team={bteam} skill={bskill} pos=({:.0},{:.0},{:.0})",
                self.bots.len(), feet[0], feet[1], feet[2]
            ));
            let entity_id = self.bot_entity_ids.allocate();
            self.bots.push(BotActor { entity_id, roster: entry.clone(), logic, ideal_profile, feet, yaw, health: 100, armor: 0,
                knockback_time: 0.,
                landing_time: 0.,
                owned_weapons: [true, false, false, false, false, false, false, false, false],
                ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0], frags: 0, deaths: 0,
                respawn_timer: 0.0, velocity: [0.0; 3], on_ground: false, partial_ground: false, fire_cooldown: 0.5, fire_burst_elapsed: 0.0, fire_pause_remaining: 0.0, fire_animation_remaining: 0.0, aiming: false, aim_pitch: 0.0, switch_animation_remaining: 0.0, reload_sound_timer: None, hyperblaster_stop_timer: None,
                active_weapon: 0, crouching: false, pain_animation_remaining: 0.0, anim: PlayerAnimState::new(0, yaw), death_variant: 0, death_raw_health: 0,
                pending_voice: None, gibbed_now: false, gibbed: false, drop_weapon_pending: false,
                water_level: 0, air_timer: 20.0, drown_tick_timer: 0.0, underwater_sound_timer: 0.0,
                step_sound_cooldown: 0.0, bob_cycle: 0.0, pain_voice_cooldown: 0.0, client_pain_sound_cooldown: 0.0,
                patrol_index: index, stuck_time: 0.0,
                patrol_target: None, patrol_previous: None, patrol_turn: index,
                dom_recent_points: [None; 3], dom_recent_cursor: 0, dom_active_point: None,
                dom_last_failed_point: None,
                dom_stuck_count: 0,
                last_enemy_pos: None, last_enemy_lost_time: 0.0,
                ctf_defend_returning: false, ctf_defend_timer: 0.0,
                ctf_carrier_defend_target: None,
                item_states: std::collections::HashMap::new(),
                visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
                active_pickup_target: None,
                find_item_think_timer: 0.0,
                active_nav_path: Vec::new(),
                nav_path_cursor: 0,
                nav_path_target: None,
                walk_recent_clusters: Vec::new(),
                walk_timeout: 0.0,
                combat_target: None,
                combat_target_elapsed: 2.0,
                fighting_pros_target: None,
                ai: BotAiRuntimeState { say_bank, spawn_time, ..Default::default() },
                strafe_side: (index & 1) != 0, deviation: Default::default(),
                teleport_cooldown: 0.0, jumppad_cooldown: 0.0, hurt_cooldown: 0.0,
                respawn_button_state: 0,
                hit_location_damage: [0; 4],
                hit_location_bleed: [0; 4],
                bleed_drop_timer: 0.0,
                bleed_accum: 0.0,
                body_group_damage: [0.0; 8],
                body_group_levels: [0; 8],
                boomer_timer: 0.0,
                protector_timer: 0.0,
                protector_regen_timer: 0.0,
                fatality_timer: 0.0,
                medipacks: 0 });
            used.push(feet);
        }
        warnings
    }
}

#[cfg(feature = "frontend")]
impl LoadedMap {
    /// Load the local player's selected model (`baster`, `lr300`, etc.) and team skin
    /// for third-person rendering (`ClientInitPlayerAppearanceAndTeamSkin` `0x100ed090`).
    pub fn load_local_player_model<F>(
        &mut self,
        data: &Path,
        model: &[u8],
        team_game: bool,
        team: Option<&[u8]>,
        upload_texture: F,
    ) -> bool
    where
        F: FnMut(&[u8]) -> Option<u32>,
    {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.load_local_player_model_with_layers(&layers, model, team_game, team, upload_texture)
    }

    pub fn load_local_player_model_with_layers<F>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        model: &[u8],
        team_game: bool,
        team: Option<&[u8]>,
        mut upload_texture: F,
    ) -> bool
    where
        F: FnMut(&[u8]) -> Option<u32>,
    {
        let scripts = EffectorScriptIndex::scan_directories(&layers.roots).ok();
        let Some((mut loaded_model, texture_id)) = load_player_model_for_team_layered(
            layers,
            model,
            team_game,
            team,
            scripts.as_ref(),
            &mut upload_texture,
        ) else {
            self.local_player_model = None;
            return false;
        };
        if texture_id != 0 {
            self.owned_textures.push(texture_id);
            if player_effective_nomipmaps(&loaded_model.model.mesh.default_effector, team_game, team, scripts.as_ref())
                && !self.no_mipmaps_textures.contains(&texture_id)
            {
                self.no_mipmaps_textures.push(texture_id);
            }
        }
        // SelectSmdLodAndQueueModel (2001b260) chooses a mesh per view.
        // The animation uses base-model bind components and the selected
        // scale. Joint weights and bind matrices belong to the selected mesh.
        for level in 1..=2 {
            let filename = format!("{}_{level}.smd", String::from_utf8_lossy(model));
            let Some(mut mesh) = layers.find_relative_file_ci(&["models", "players", &filename])
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse_view_weapon(&bytes).ok())
            else { break; };
            if !mesh.prepare_rigid_player_preview() { break; }
            let Some(base) = &loaded_model.model.mesh.skeleton else { break; };
            let Some(sk) = &mut mesh.skeleton else { break; };
            if sk.bone_names != base.bone_names || base.pose_bones.is_none() { break; }
            let skin = sk.clone();
            sk.pose_bones.clone_from(&base.pose_bones);
            let mut actions = loaded_model.actions.clone();
            // Full player actions are indexed by ordinal. Some files list
            // right thumb and finger tracks in the opposite name order.
            for action in &mut actions {
                if action.tracks.len() + 1 == sk.bone_names.len() {
                    for (track, name) in action.tracks.iter_mut().zip(&sk.bone_names) {
                        track.bone_name.clone_from(name);
                    }
                }
            }
            loaded_model.lods.push((LoadedBotModel {
                model: LoadedPickupModel { mesh, texture_id, lighting_diffuse: true, cull_mode: loaded_model.model.cull_mode },
                actions, anim_scale: loaded_model.anim_scale, weapon_bone: loaded_model.weapon_bone, vertex_group: Vec::new(),
                is_robotic: loaded_model.is_robotic, lods: Vec::new(),
            }, skin));
        }
        self.local_player_model = Some(loaded_model);
        true
    }

    /// Load roster-selected models and logic. Behavior is approximate and does
    /// not implement the original bot instruction interpreter.
    pub fn spawn_bot_previews<F>(
        &mut self,
        data: &Path,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.spawn_bot_previews_with_layers(&layers, roster, team_game, upload_texture)
    }

    pub fn spawn_bot_previews_with_layers<F>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        mut upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        self.bots.clear();
        self.bot_models.clear();
        self.bot_patrol_graph.clear();
        self.bot_refpoint_clusters.clear();
        self.reload_navigation(layers, true);
        self.append_bots(layers, roster, team_game, &mut upload_texture)
    }

    pub fn spawn_bots_og_rules<F>(
        &mut self,
        data: &Path,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        use_team_spawns: bool,
        upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        let layers = crate::engine::custom_maps::DataLayers::single(data.to_path_buf());
        self.spawn_bots_og_rules_with_layers(&layers, roster, team_game, use_team_spawns, upload_texture)
    }

    pub fn spawn_bots_og_rules_with_layers<F>(
        &mut self,
        layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry],
        team_game: bool,
        use_team_spawns: bool,
        mut upload_texture: F,
    ) -> Vec<String>
    where F: FnMut(&[u8]) -> Option<u32> {
        self.bots.clear();
        self.bot_models.clear();
        self.bot_patrol_graph.clear();
        self.bot_refpoint_clusters.clear();
        self.reload_navigation(layers, true);
        self.append_bots_with_selection(
            layers,
            roster,
            team_game,
            BotSpawnSelection::OgRules { use_team_spawns },
            &mut upload_texture,
        )
    }

    pub(crate) fn reload_navigation(&mut self, layers: &crate::engine::custom_maps::DataLayers, frames: bool) -> usize {
        self.world.reload_navigation(layers, frames)
    }
}

impl MapWorld {
    pub(crate) fn reload_navigation(&mut self, layers: &crate::engine::custom_maps::DataLayers, frames: bool) -> usize {
        let nav_stem = format!("{}_rmp", self.name);
        let Some((nav_path, nav_len, nav_mtime, nav_bytes)) =
            read_map_or_7z_ci_layered_arc(layers, "BotMaps", &nav_stem)
        else {
            return 0;
        };
        type NavCacheVal = (
            Vec<crate::engine::bot_logic::PatrolPoint>,
            Vec<crate::engine::bot_logic::RefPointCluster>,
        );
        type NavCacheMap = std::collections::HashMap<
            (std::path::PathBuf, u64, Option<std::time::SystemTime>, bool),
            std::sync::Arc<NavCacheVal>,
        >;
        static NAV_CACHE: std::sync::OnceLock<std::sync::Mutex<NavCacheMap>> =
            std::sync::OnceLock::new();
        let key = (nav_path, nav_len, nav_mtime, frames);
        let cache = NAV_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        let parsed = if let Ok(guard) = cache.lock()
            && let Some(hit) = guard.get(&key)
        {
            std::sync::Arc::clone(hit)
        } else {
            let Some((graph, clusters)) =
                crate::engine::bot_logic::patrol_graph_and_clusters_with_frames(&nav_bytes, frames)
                    .filter(|(g, _)| !g.is_empty())
            else {
                return 0;
            };
            let arc = std::sync::Arc::new((graph, clusters));
            if let Ok(mut guard) = cache.lock() {
                guard.insert(key, std::sync::Arc::clone(&arc));
            }
            arc
        };
        self.bot_patrol_graph = parsed.0.clone();
        self.bot_refpoint_clusters = parsed.1.clone();
        for bot in &mut self.bots {
            bot.patrol_index = 0;
            bot.patrol_target = None;
            bot.patrol_previous = None;
        }
        self.refresh_navigation();
        self.bot_patrol_graph.len()
    }

    pub(crate) fn refresh_navigation(&mut self) {
        // Wire live teleport triggers directly as directed waypoint edges so bots deliberately
        // route through teleporters, and cross-check active trigger_hurt volumes.
        if !self.bot_patrol_graph.is_empty() {
            let graph = &mut self.bot_patrol_graph;
            let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
            };
            for tp in &self.teleports {
                let Some(dest_idx) = graph
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist_sq(a.origin, tp.dest_origin).total_cmp(&dist_sq(b.origin, tp.dest_origin)))
                    .map(|(i, _)| i)
                else {
                    continue;
                };
                let margin = 48.0;
                for i in 0..graph.len() {
                    let p = graph[i].origin;
                    let in_tp = (0..3).all(|axis| {
                        p[axis] >= tp.bounds_min[axis] - margin && p[axis] <= tp.bounds_max[axis] + margin
                    });
                    if in_tp && i != dest_idx && !graph[i].neighbors.contains(&dest_idx) {
                        graph[i].has_teleport = true;
                        graph[i].neighbors.push(dest_idx);
                    }
                }
            }
            for jp in &self.jumppads {
                if jp.continuous_push {
                    continue;
                }
                let center = [
                    (jp.bounds_min[0] + jp.bounds_max[0]) * 0.5,
                    (jp.bounds_min[1] + jp.bounds_max[1]) * 0.5,
                    (jp.bounds_min[2] + jp.bounds_max[2]) * 0.5,
                ];
                let g = self.gravity.max(100.0);
                // Sample ballistic landing estimate after the ascending leg (`t = max(0.5, 1.5 * vz / g)`).
                let t = (1.5 * jp.velocity[2].max(0.0) / g).max(0.5);
                let land = [
                    center[0] + jp.velocity[0] * t,
                    center[1] + jp.velocity[1] * t,
                    center[2] + jp.velocity[2] * t - 0.5 * g * t * t,
                ];
                let Some(dest_idx) = graph
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist_sq(a.origin, land).total_cmp(&dist_sq(b.origin, land)))
                    .map(|(i, _)| i)
                else {
                    continue;
                };
                let margin = 48.0;
                for i in 0..graph.len() {
                    let p = graph[i].origin;
                    let in_jp = (0..3).all(|axis| {
                        p[axis] >= jp.bounds_min[axis] - margin && p[axis] <= jp.bounds_max[axis] + margin
                    });
                    if in_jp && i != dest_idx && !graph[i].neighbors.contains(&dest_idx) {
                        graph[i].has_jumppad = true;
                        graph[i].neighbors.push(dest_idx);
                    }
                }
            }
            for pt in graph.iter_mut() {
                if !pt.has_trigger_hurt {
                    pt.has_trigger_hurt = self.hurts.iter().any(|h| {
                        h.active && h.damage > 0 && (0..3).all(|a| {
                            pt.origin[a] >= h.bounds_min[a] && pt.origin[a] <= h.bounds_max[a]
                        })
                    });
                }
            }
        }
    }

}

#[cfg(feature = "frontend")]
impl LoadedMap {
    pub(crate) fn remove_local_bot(&mut self, index: usize) {
        self.bots.remove(index);
        self.bot_models.remove(index);
        for corpse in &mut self.player_corpses {
            corpse.bot_model_index = corpse.bot_model_index.and_then(|i|
                if i == index { None } else { Some(i - usize::from(i > index)) });
        }
    }

    pub(crate) fn load_lab_actor(&mut self, layers: &crate::engine::custom_maps::DataLayers,
        entry: &crate::engine::bot_logic::BotRosterEntry,
        mut upload: impl FnMut(&[u8]) -> Option<u32>) -> Option<super::super::LabActor> {
        let count = self.bots.len();
        for warning in self.append_bots_with_selection(layers, std::slice::from_ref(entry),
            false, BotSpawnSelection::Lab, &mut upload) {
            eprintln!("EffectLab: {warning}");
        }
        (self.bots.len() > count).then(|| self.detach_lab_actor())
    }

    pub(crate) fn append_bots(&mut self, layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry], team_game: bool,
        mut upload_texture: impl FnMut(&[u8]) -> Option<u32>) -> Vec<String> {
        self.append_bots_with_selection(
            layers,
            roster,
            team_game,
            BotSpawnSelection::PreviewFurthestFromPlayer,
            &mut upload_texture,
        )
    }

    fn append_bots_with_selection(&mut self, layers: &crate::engine::custom_maps::DataLayers,
        roster: &[crate::engine::bot_logic::BotRosterEntry], team_game: bool,
        selection: BotSpawnSelection,
        mut upload_texture: impl FnMut(&[u8]) -> Option<u32>) -> Vec<String> {
        let scripts = EffectorScriptIndex::scan_directories(&layers.roots).ok();
        let old_len = self.world.bots.len();
        let mut warnings = self
            .world
            .spawn_bots_with_selection_headless(layers, roster, team_game, selection);
        let mut keep_indices = Vec::new();
        for idx in old_len..self.world.bots.len() {
            let entry = &self.world.bots[idx].roster;
            let model = entry.option(b"m").unwrap_or(&entry.logic);
            let loaded = load_player_model_for_team_layered(
                layers,
                model,
                team_game,
                entry.option(b"t"),
                scripts.as_ref(),
                &mut upload_texture,
            )
            .or_else(|| {
                load_player_model_for_team_layered(
                    layers,
                    b"soldier",
                    team_game,
                    entry.option(b"t"),
                    scripts.as_ref(),
                    &mut upload_texture,
                )
            });
            let Some((loaded_model, texture_id)) = loaded else {
                warnings.push(format!("Cannot load bot model {}", String::from_utf8_lossy(model)));
                continue;
            };
            if texture_id != 0 && !self.owned_textures.contains(&texture_id) {
                self.owned_textures.push(texture_id);
            }
            if texture_id != 0
                && player_effective_nomipmaps(
                    &loaded_model.model.mesh.default_effector,
                    team_game,
                    entry.option(b"t"),
                    scripts.as_ref(),
                )
                && !self.no_mipmaps_textures.contains(&texture_id)
            {
                self.no_mipmaps_textures.push(texture_id);
            }
            self.bot_models.push(Some(loaded_model));
            keep_indices.push(idx);
        }
        if keep_indices.len() != self.world.bots.len() - old_len {
            let mut next = self.world.bots.split_off(old_len);
            let keep_set: std::collections::HashSet<usize> = keep_indices.into_iter().collect();
            for (offset, bot) in next.drain(..).enumerate() {
                if keep_set.contains(&(old_len + offset)) {
                    self.world.bots.push(bot);
                }
            }
        }
        warnings
    }
}
