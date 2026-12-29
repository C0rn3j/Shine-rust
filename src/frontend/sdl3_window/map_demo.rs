//! Map loading, active texture reload, demo playback, and demo impact replay.

use std::path::Path;
use crate::engine::runtime::EngineFrameState;
use super::*;

impl Sdl3Window {
    pub(super) fn load_custom_map(&mut self, index: usize, engine_state: &mut EngineFrameState) {
        let Some(pack) = self.sub_menu.custom_maps.get(index).cloned() else {
            return;
        };
        let Some(base_data) = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf)) else {
            let msg = "Data directory not found".to_string();
            self.sub_menu.status_line = msg.clone();
            self.push_console_line(msg);
            return;
        };
        let layers = pack.data_layers(&base_data);
        self.load_map_from_layers(
            &pack.slv_path,
            &pack.map_name,
            layers,
            None,
            Some(&pack),
            None,
            engine_state,
        );
    }

    pub(super) fn load_map(&mut self, map_name: &str, mission_index: Option<usize>, engine_state: &mut EngineFrameState) {
        self.load_level(map_name, mission_index, None, engine_state);
    }

    pub(super) fn load_level(&mut self, map_name: &str, mission_index: Option<usize>, level: Option<&rotation::Level>, engine_state: &mut EngineFrameState) {
        let Some(maps_dir) = find_data_subdir("Maps") else {
            let msg = "Data/Maps directory not found".to_string();
            self.sub_menu.status_line = msg.clone();
            self.push_console_line(msg);
            return;
        };
        let Some(base_data) = maps_dir.parent().map(Path::to_path_buf) else {
            let msg = "Data directory not found".to_string();
            self.sub_menu.status_line = msg.clone();
            self.push_console_line(msg);
            return;
        };
        if let Some(og_path) = crate::frontend::map_view::find_map_file_ci(&maps_dir, map_name) {
            let layers = crate::engine::custom_maps::DataLayers::single(base_data);
            self.load_map_from_layers(&og_path, map_name, layers, mission_index, None, level, engine_state);
            return;
        }
        if mission_index.is_none()
            && let Some(pack) = self
                .sub_menu
                .custom_maps
                .iter()
                .find(|p| p.matches_query(map_name))
                .cloned()
        {
            let layers = pack.data_layers(&base_data);
            self.load_map_from_layers(
                &pack.slv_path,
                &pack.map_name,
                layers,
                None,
                Some(&pack),
                level,
                engine_state,
            );
            return;
        }
        let msg = format!("Map load failed: map '{map_name}' not found in {}", maps_dir.display());
        self.sub_menu.status_line = msg.clone();
        self.push_console_line(msg);
    }

    pub(super) fn load_map_from_layers(
        &mut self,
        slv_path: &Path,
        map_name: &str,
        layers: crate::engine::custom_maps::DataLayers,
        mission_index: Option<usize>,
        custom_pack: Option<&crate::engine::custom_maps::CustomMapPack>,
        level: Option<&rotation::Level>,
        engine_state: &mut EngineFrameState,
    ) {
        let tex_dirs = {
            let found = layers.find_relative_dirs_ci(&["Textures"]);
            if found.is_empty() {
                self.textures_dir.iter().cloned().collect()
            } else {
                found
            }
        };
        let overlay_sounds = layers.find_overlay_dirs_ci(&["Sounds"]);
        self.sfx.set_overlay_sounds_dirs(overlay_sounds);
        let world_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.texture_quality_high,
            generate_mipmaps: true,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let sky_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.sky_quality_high,
            generate_mipmaps: false,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let uploaded_textures = std::cell::RefCell::new(Vec::<(u32, Vec<u8>, bool)>::new());
        match crate::frontend::map_view::load_slv_map_with_fog_detail(
            slv_path,
            Some(&layers),
            |tex_name| {
                let tex = upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, world_tex_opts)?;
                uploaded_textures.borrow_mut().push((tex.id, tex_name.to_vec(), false));
                Some(tex.id)
            },
            Some(|tex_name: &[u8]| {
                match try_upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, sky_tex_opts) {
                    Ok(t) => {
                        uploaded_textures.borrow_mut().push((t.id, tex_name.to_vec(), true));
                        Some(t.id)
                    }
                    Err(err) => {
                        let is_optional_up = tex_name.len() >= 3
                            && tex_name[tex_name.len() - 3..].eq_ignore_ascii_case(b"_up")
                            && err.starts_with("texture entry missing:");
                        if !is_optional_up {
                            crate::frontend::log_line(&format!("Shine: texture '{}' load failed: {err}", String::from_utf8_lossy(tex_name)));
                        }
                        None
                    }
                }
            }),
            self.advanced_graphics.world_detail,
            self.lightmap_shift,
            self.advanced_graphics.show_fog && self.advanced_graphics.fog_quality_high,
        ) {
            Ok(mut loaded) => {
                // Console loads of the campaign Domination maps inherit their
                // limits, but keep the empty roster and no campaign progress.
                let matched_mission = if custom_pack.is_some() {
                    None
                } else {
                    mission_index.and_then(|i| self.sub_menu.missions.get(i)).or_else(|| {
                        if mission_index.is_some() || loaded.dom_points.is_empty() { return None; }
                        self.sub_menu.missions.iter().find(|m| m.task_type.eq_ignore_ascii_case(b"Domination")
                            && m.map.eq_ignore_ascii_case(map_name.as_bytes()))
                    })
                };
                let skill = self.sub_menu.bot_skill.min(3);
                let (mission_title, task_type, score_limit, time_limit_secs, mission_mod_game, bots, briefing_text) = if let Some(level) = level {
                    (loaded.name.clone(), level.mode.clone(), level.limit, level.seconds,
                        level.profile.clone(), level.bots.clone(), None)
                } else if let Some(m) = matched_mission {
                    let title = if m.desc_map.is_empty() {
                        loaded.name.clone()
                    } else {
                        String::from_utf8_lossy(&m.desc_map).into_owned()
                    };
                    let task = String::from_utf8_lossy(&m.task_type).into_owned();
                    let bot_list: Vec<String> = if mission_index.is_none() {
                        Vec::new()
                    } else {
                        mission_bot_roster(m, skill).iter()
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                            .collect()
                    };
                    let briefing = if mission_index.is_some() && !m.description.is_empty() {
                        Some(m.description.clone())
                    } else {
                        None
                    };
                    let tlim = m.time_limit_minutes.map(|mins| mins as f32 * 60.0);
                    (title, task, m.score_limit, tlim, m.mod_game.clone(), bot_list, briefing)
                } else if let Some(pack) = custom_pack {
                    let task = pack.task_type.clone();
                    let team_mode = is_team_game(&task);
                    let skill_num = match skill {
                        0 => 0,
                        1 => 3,
                        2 => 6,
                        _ => 9,
                    };
                    let (bots, slim, tlim) = if pack.has_botmap {
                        let pool = ["Baster", "LR300", "Cat"];
                        let list = if team_mode {
                            vec![
                                format!("{} t=1 s={skill_num} n={}", pool[0], pool[0]),
                                format!("{} t=2 s={skill_num} n={}", pool[1], pool[1]),
                                format!("{} t=2 s={skill_num} n={}", pool[2], pool[2]),
                            ]
                        } else {
                            pool.iter()
                                .map(|b| format!("{b} s={skill_num} n={b}"))
                                .collect()
                        };
                        let limit = match pack.short_mode() {
                            "CTF" => Some(5),
                            "DOM" => Some(100),
                            "TDM" => Some(30),
                            _ => Some(20),
                        };
                        (list, limit, Some(15.0 * 60.0))
                    } else {
                        (Vec::new(), None, None)
                    };
                    (pack.title.clone(), task, slim, tlim, Vec::new(), bots, None)
                } else {
                    (loaded.name.clone(), "Deathmatch".to_string(), None, None, Vec::new(), Vec::new(), None)
                };
                let roster: Vec<_> = bots.iter().filter_map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s.as_bytes())).collect();
                if roster.len() != bots.len() {
                    self.push_console_line("Some mission bot entries could not be parsed".to_string());
                }
                let player_model = self.preferred_player_model.clone();
                let team_game = is_team_game(&task_type);
                if team_game { loaded.select_blue_team_spawn(); }
                loaded.load_local_player_model_with_layers(
                    &layers,
                    &player_model,
                    team_game,
                    team_game.then_some(b"1"),
                    |tex_name| {
                        let tex = upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, world_tex_opts)?;
                        uploaded_textures.borrow_mut().push((tex.id, tex_name.to_vec(), false));
                        Some(tex.id)
                    },
                );
                let warnings = loaded.spawn_bot_previews_with_layers(&layers, &roster, team_game, |tex_name| {
                    let tex = upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, world_tex_opts)?;
                    uploaded_textures.borrow_mut().push((tex.id, tex_name.to_vec(), false));
                    Some(tex.id)
                });
                for warning in warnings { self.push_console_line(warning); }
                let rules_name = if mission_index.is_some() || task_type == "SinglePlayer" {
                    "SingleRules.scr"
                } else if task_type.eq_ignore_ascii_case("CTF") || task_type.eq_ignore_ascii_case("Domination") {
                    "CTFRules.scr"
                } else if is_tdm_task_type(&task_type) {
                    "TeamRules.scr"
                } else {
                    "DMRules.scr"
                };
                let mod_game = if !mission_mod_game.is_empty() {
                    if mission_mod_game.eq_ignore_ascii_case(b"Tactical") {
                        "Tactical"
                    } else {
                        "Arcade"
                    }
                } else if self.sub_menu.active_profile.eq_ignore_ascii_case("Tactical") {
                    "Tactical"
                } else {
                    "Arcade"
                };
                let weapon_rules = layers
                    .find_relative_file_ci(&["Scripts", rules_name])
                    .or_else(|| layers.find_relative_file_ci(&["Scripts", "DMRules.scr"]))
                    .and_then(|p| std::fs::read(p).ok())
                    .map(|bytes| crate::frontend::map_view::parse_weapon_rules_from_script(&bytes, mod_game))
                    .unwrap_or_default();
                let live_gallery = self.demo_player.is_none() && map_name.eq_ignore_ascii_case("EffectLab");
                // The gallery shows Arcade health and the Tactical medipack together.
                if !live_gallery {
                    loaded.apply_mode_pickup_rules(&weapon_rules);
                }
                let info = format!(
                    "Loaded '{}' [{}] ({} surfaces, {} tris, {} approximate bots, skill {})",
                    mission_title, task_type, loaded.surface_count, loaded.triangle_count, loaded.bots.len(), skill
                );
                let ctf = if task_type.eq_ignore_ascii_case("CTF") || task_type.eq_ignore_ascii_case("Assault") {
                    if let Some([blue, red]) = loaded.ctf_bases {
                        Some(if task_type.eq_ignore_ascii_case("Assault") {
                            crate::engine::ctf::CtfMatch::new_assault(blue, red)
                        } else {
                            crate::engine::ctf::CtfMatch::new(blue, red)
                        })
                    } else {
                        self.push_console_line("Flag bases missing; flag objective mode unavailable".to_string());
                        None
                    }
                } else { None };
                let feet = loaded.spawn_pos;
                self.cam_pos = [
                    feet[0],
                    feet[1],
                    feet[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                ];
                self.cam_yaw = loaded.spawn_yaw - 90.0;
                self.cam_pitch = 0.0;
                self.keys_held.clear();
                self.input_accumulator.clear();
                self.mouse_look_dragging = false;
                self.mouse_left_held = false;
                self.selected_button = None;
                self.welcome_open = false;
                self.console_open = false;
                self.sub_menu.status_line.clear();
                self.push_console_line(info);
                engine_state.server_active = true;
                self.game_session = Some(ActiveGameSession {
                    mission_title,
                    task_type,
                    score_limit,
                    time_limit_secs,
                    mission_index,
                    briefing_text: briefing_text.clone(),
                    match_result: None,
                    match_end_reason: None,
                    announcement_remaining: 0.0,
                    ctf,
                    team_score_audio: Default::default(),
                    deathmatch_score_audio: Default::default(),
                    bot_skill: skill,
                    feet_pos: feet,
                    velocity: [0.0; 3],
                    on_ground: false,
                    knockback_time: 0.,
                    landing_time: 0.,
                    noclip: false,
                    god: false,
                    notarget: false,
                    fly: false,
                    health: 100,
                    deaths: 0,
                    frags: 0,
                    armor: 0,
                    active_weapon: 0,
                    owned_weapons: [true, false, false, false, false, false, false, false, false],
                    ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0],
                    fire_cooldown: 0.0,
                    recoil_kick: 0.0,
                    weapon_fire_animation: None,
                    elektra_release_elapsed: None,
                    machinegun_release_elapsed: None,
                    hyperblaster_release_elapsed: None,
                    hyperblaster_events: None,
                    machinegun_events: None,
                    elektra_events: None,
                    muzzle_flash_timer: 0.0,
                    last_hud_shot: None,
                    projectiles: Vec::new(),
                    impacts: Vec::new(),
                    weapon_rules,
                    sonic_clouds: Vec::new(),
                    weapon_switch: (self.demo_player.is_none() && briefing_text.is_none())
                        .then_some(WeaponSwitchState::Draw { elapsed: 0.0 }),
                    pending_weapon_switch: None,
                    weapon_hand: 0,
                    v_gun_offset: [0.0; 3],
                    tactical_bleed: [0; 4],
                    tactical_bleed_accum: 0.0,
                    body_group_damage: [0.0; 8],
                    body_group_levels: [0; 8],
                    tactical_bleed_drop_timer: 0.0,
                    tactical_organ_damage: [0; 4],
                    view_weapon_spring: ViewWeaponSpring::default(),
                    medipacks: 0,
                    boomer_timer: 0.0,
                    protector_timer: 0.0,
                    protector_regen_timer: 0.0,
                    fatality_timer: 0.0,
                    target_player_hint: None,
                    damage_view_kick: (0.0, 0.0, 0.0),
                    damage_indicator: None,
                    weapon_bar_highlight_timer: 0.0,
                    pickup_hud: Default::default(),
                    zoom: session::ViewZoom::default(),
                    match_elapsed: 0.0,
                    third_person: false,
                    bob_cycle: 0.0,
                    bob_xy_speed: 0.0,
                    previous_view: Default::default(),
                    view_origin_spring: ViewOriginSpring::default(),
                    view_origin_spring_offset: [0.0; 3],
                    death_cam: None,
                    respawn_input_locked: false,
                    death_gibbed: false,
                    death_raw_health: 0,
                    spread_rng: 0x9e37_79b9,
                    hurt_cooldown: 0.0,
                    teleport_cooldown: 0.0,
                    jumppad_cooldown: 0.0,
                    player_model,
                    water_level: 0,
                    underwater_sound_timer: 0.0,
                    air_deadline: 20.0,
                    liquid_pain_until: 0.0,
                    drown_damage: 2,
                    step_sound_cooldown: 0.0,
                    pain_sound_cooldown: 0.0,
                    brass_sound_timer: None,
                });
                if world_tex_opts.half_resolution {
                    // The upload callback only receives a name. Once materials
                    // are resolved, restore alpha-tested textures before filtering.
                    let cutouts = loaded.cutout_texture_ids();
                    let full = TextureUploadOptions { half_resolution: false, ..world_tex_opts };
                    for &(id, ref name, sky) in uploaded_textures.borrow().iter() {
                        if !sky && cutouts.contains(&id)
                            && let Err(err) = reupload_rgba_texture_from_dirs(id, &tex_dirs, name, true, full)
                        {
                            crate::frontend::log_line(&format!("Shine: cutout texture reload failed: {err}"));
                        }
                    }
                }
                loaded.set_texture_filter_options(
                    self.display_settings.linear_filter,
                    self.advanced_graphics.mip_mapping,
                    self.advanced_graphics.trilinear_filter,
                    self.advanced_graphics.anisotropic_filtering,
                );
                self.gallery = live_gallery
                    .then(|| lab_scenario::Gallery::load(&mut loaded, &layers, |name| {
                        let tex = upload_rgba_texture_from_dirs(&tex_dirs, name, true, world_tex_opts)?;
                        uploaded_textures.borrow_mut().push((tex.id, name.to_vec(), false));
                        Some(tex.id)
                    }));
                self.active_map_textures = uploaded_textures.into_inner();
                // Briefings defer the spawn until dismissal. Demo snapshots
                // supply their own spawn events, including the initial one.
                if self.demo_player.is_none() && briefing_text.is_none() {
                    loaded.spawn_player_burst(feet);
                }
                self.restart_source = self.demo_player.is_none().then(|| RestartSource {
                    level: level.cloned(),
                    path: slv_path.to_owned(),
                    name: map_name.to_owned(),
                    pack: custom_pack.cloned(),
                });
                loaded.sv_game_type = self.sv_game_type.clone();
                loaded.developer_cvar = self.developer_cvar;
                self.active_data_layers = Some(layers);
                self.active_map = Some(loaded);
                self.sfx.play("misc/spawn.wav");
                if briefing_text.is_none() {
                    self.sfx.play_variant(&["coment/fight.wav", "coment/start.wav", "coment/gamebegin.wav"]);
                }
                self.set_relative_mouse(true);
                if find_data_subdir("Music").is_some_and(|d| crate::engine::music::track_path_in_dir(&d, 3).is_some_and(|p| p.is_file())) {
                    self.play_cd_track(3, true);
                }
            }
            Err(err) => {
                let msg = format!("Map load failed: {err}");
                self.sub_menu.status_line = msg.clone();
                self.push_console_line(msg);
            }
        }
    }

    pub(super) fn reload_active_map_textures(&mut self, world: bool, sky: bool) {
        let tex_dirs = self.active_texture_dirs();
        if tex_dirs.is_empty() || self.active_map.is_none() || self.active_map_textures.is_empty() {
            return;
        }
        let world_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.texture_quality_high,
            generate_mipmaps: true,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let sky_tex_opts = TextureUploadOptions {
            half_resolution: !self.advanced_graphics.sky_quality_high,
            generate_mipmaps: false,
            simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
            compressed: self.advanced_graphics.compressed_textures,
        };
        let cutouts = self.active_map.as_ref().map(|map| map.cutout_texture_ids()).unwrap_or_default();
        for &(id, ref name, is_sky) in &self.active_map_textures {
            if (is_sky && !sky) || (!is_sky && !world) {
                continue;
            }
            let mut opts = if is_sky { sky_tex_opts } else { world_tex_opts };
            if !is_sky && cutouts.contains(&id) {
                opts.half_resolution = false;
            }
            if let Err(err) = reupload_rgba_texture_from_dirs(id, &tex_dirs, name, true, opts) {
                crate::frontend::log_line(&format!(
                    "Shine: texture '{}' reload failed: {err}",
                    String::from_utf8_lossy(name)
                ));
            }
        }
        if let Some(map) = &self.active_map {
            map.set_texture_filter_options(
                self.display_settings.linear_filter,
                self.advanced_graphics.mip_mapping,
                self.advanced_graphics.trilinear_filter,
                self.advanced_graphics.anisotropic_filtering,
            );
        }
    }

    pub(super) fn start_demo(&mut self, path: &Path) -> bool {
        let result = std::fs::File::open(path)
            .and_then(|file| crate::engine::demo::DemoPlayer::new(std::io::BufReader::new(file)));
        match result {
            Ok(player) => {
                self.exit_to_menu();
                self.demo_player = Some(player);
                self.demo_playing_name = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_string());
                self.console_open = false;
                self.push_console_line(format!("Playing demo: {}", path.display()));
                true
            }
            Err(error) => {
                let message = format!("Cannot play demo: {error}");
                self.sub_menu.status_line = message.clone();
                self.push_console_line(message);
                false
            }
        }
    }

    pub(super) fn demo_standings(&self) -> Vec<&DemoScore> {
        let mut rows: Vec<_> = self.demo_scores.values().filter(|r| !r.name.is_empty()).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.score));
        rows
    }

    fn apply_demo_impacts(&mut self, snap: &crate::engine::demo::snapshot::Snapshot) {
        use crate::engine::demo::impact::{Kind, impacts};
        use crate::frontend::map_view::{ImpactEffect, SurfaceMarkKind as Mark, WorldEffectKind};
        let (Some(map), Some(player)) = (&self.active_map, &self.demo_player) else { return };
        let time = f64::from(snap.server_time);
        if self.demo_last_snapshot.is_none() {
            self.demo_impact_time = time;
            // ClientInstallInitialSnapshot -> ClientResetLocalPlayerSnapshotObject
            // -> ClientResetObjectAnimationAndEffects (1000e060/1000fc30/1000fc60).
            let origin = snap.player.pose().origin;
            if snap.player.fields[1] == 2 {
                map.advance_effect_rng(2);
            } else if origin.iter().all(|v| v.is_finite()) {
                map.demo_local_burst(origin, WorldEffectKind::PlayerSpawn);
            }
        }
        let now = player.presentation_time(snap);
        if let Some(old) = &self.demo_last_snapshot {
            let f = &snap.player.fields;
            let seq = f[17] as u16;
            // ClientTransitionToNextSnapshot: RF_TELEPORT_BIT toggles
            // in either direction. A sound object alone is not a teleport.
            if snap.player.teleported_from(&old.player) {
                map.advance_effect_rng(1);
                map.demo_local_burst(snap.player.pose().origin, WorldEffectKind::TeleOut);
            }
            for n in (1..=seq.wrapping_sub(old.player.fields[17] as u16).min(2)).rev() {
                let slot = (seq.wrapping_sub(n) & 1) as usize;
                // Jump and hard landing player-model sounds (10008bd4).
                if f[18 + slot] == 68 || (f[18 + slot] == 53 &&
                    crate::frontend::map_view::calculate_fall_damage_from_speed(f[20 + slot] as f32 * 10., true) > 7.) {
                    map.advance_effect_rng(1);
                }
            }
        }
        let age = (now - time).max(0.0) as f32;
        let spawn = (player.scene_time(snap) - age).max(0.0);
        if age < 0.35 {
            for pos in crate::engine::demo::impact::player_spawns(self.demo_last_snapshot.as_ref(), snap) {
                if pos == snap.player.pose().origin {
                    map.demo_local_burst(pos, WorldEffectKind::PlayerSpawn);
                } else {
                    map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::PlayerSpawn, pos, None, spawn);
                }
            }
        }
        let oil = |i| player.model_name(i).is_some_and(|name|
            name.get(..13).is_some_and(|prefix| prefix.eq_ignore_ascii_case("players/lr300")));
        for hit in impacts(self.demo_last_snapshot.as_ref(), snap, oil) {
            let mut smoke_variant = None;
            let mut pos = hit.origin;
            let (mark, radius, weapon) = match hit.kind {
                Kind::TeleOut => {
                    map.advance_effect_rng(1);
                    if age < 0.35 {
                        if hit.origin == snap.player.pose().origin {
                            map.demo_local_burst(hit.origin, WorldEffectKind::TeleOut);
                        } else {
                            map.spawn_world_effect(WorldEffectKind::TeleOut, hit.origin, None, spawn);
                        }
                    }
                    continue;
                }
                Kind::Bullet => {
                    let (origin, smoke) = map.bullet_impact(hit.incident, hit.origin, hit.normal,
                        spawn, self.game_options.bullet_marks, age < 0.1);
                    smoke_variant = Some(smoke);
                    pos = origin;
                    (None, 6., Some(0))
                }
                Kind::Grenade => (Some(Mark::Burn), 30.0, Some(3)),
                Kind::Rocket => (Some(Mark::Burn), 50.0, Some(5)),
                Kind::Blaster => (Some(Mark::HyperBlaster), 16.0, Some(6)),
                Kind::SonicCloud => {
                    map.spawn_sonic_cloud(hit.origin, 3.0 - age);
                    continue;
                }
                Kind::SonicBurst => {
                    if age < 1.0 {
                        map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::ShockWave,
                            hit.origin, None, spawn);
                    }
                    continue;
                }
                Kind::Gibs { oil } if self.game_options.show_blood && self.game_options.gibs => {
                    if age < 0.15 {
                        map.spawn_player_gibs_ex(hit.origin, oil);
                    }
                    continue;
                }
                Kind::Flow { oil } if self.game_options.show_blood => {
                    (Some(if oil { Mark::OilFlow } else { Mark::BloodFlow }), 4.0, None)
                }
                Kind::Splatter { oil } if self.game_options.show_blood => {
                    let size = 10 + (snap.sequence ^ hit.origin[0].to_bits()) % 20;
                    (Some(if oil { Mark::Oil } else { Mark::Blood }), size as f32, None)
                }
                Kind::Spray { .. } if self.game_options.show_blood => (None, 20.0, None),
                _ => continue,
            };
            if self.game_options.bullet_marks && let Some(kind) = mark {
                map.project_surface_mark_at(hit.origin, hit.normal, radius, kind, [1.0; 4], spawn);
            }
            if weapon.is_none() && mark.is_some() { continue; }
            let duration = if weapon.is_some() && smoke_variant.is_none() { 0.45 } else { 1.0 };
            if age >= duration || self.demo_impacts.len() >= 128 { continue; }
            self.demo_impacts.push(ImpactEffect {
                smoke_variant,
                sprite: Default::default(),
                pos, beam_start: None, color: [0.988235; 3],
                // update_demo ages the entire batch from the previous presentation.
                ttl: duration + (time - self.demo_impact_time) as f32,
                size: radius, weapon_idx: weapon,
                oil: matches!(hit.kind, Kind::Spray { oil: true }),
                blood: matches!(hit.kind, Kind::Spray { oil: false }),
            });
        }
        let weapon = snap.player.active_weapon();
        if matches!(weapon, 0 | 1 | 2 | 4) && snap.player.external_event() & 255 == 72
            && self.demo_last_snapshot.as_ref().is_none_or(|s| s.player.external_event() != snap.player.external_event())
        {
            // ClientPlayWeaponFireEffects (10015fb0) selects a fire sound variant (1 draw),
            // then calls ClientEjectBulletShellCasing (10016810, 11 draws) for 0|1|4 or
            // ClientEjectShotgunShellCasing (100163d0, 8 draws) for 2 when cg_cartridgeCaseTime > 0.
            if weapon == 1 {
                self.demo_view.mg_pending_attack = true;
            }
            map.advance_effect_rng(1);
            if self.cartridge_case_time > 0.0 && self.game_options.shell_ejection {
                let pose = snap.player.pose();
                map.spawn_demo_shell_casing(
                    pose.origin,
                    pose.view_angles,
                    spawn,
                    self.cartridge_case_time,
                    weapon == 2,
                    true,
                );
            }
        }
        let local_ent = snap.player.client_entity_index();
        let frame = player.frame(snap);
        for (&num, obj) in &snap.objects {
            if num == local_ent || obj.entity_type() != 2 || obj.is_dead() {
                continue;
            }
            let actor_weapon = i16::from(obj.weapon());
            if !matches!(actor_weapon, 0 | 1 | 2 | 4) {
                continue;
            }
            let ev = obj.event_id() as u16;
            let prev_ev = self.demo_last_snapshot.as_ref()
                .and_then(|s| s.objects.get(&num))
                .filter(|o| o.entity_type() == 2 && o.model_index() == obj.model_index() && o.spawn_count() == obj.spawn_count())
                .map(|o| o.event_id() as u16);
            if ev & 0xff == 72 && prev_ev != Some(ev) {
                map.advance_effect_rng(1);
                if self.cartridge_case_time > 0.0 && self.game_options.shell_ejection {
                    let (origin, yaw) = frame.entity_pose(obj);
                    if origin.iter().all(|v| v.is_finite()) && yaw.is_finite() {
                        map.spawn_demo_shell_casing(
                            origin,
                            [0.0, yaw, 0.0],
                            spawn,
                            self.cartridge_case_time,
                            actor_weapon == 2,
                            true,
                        );
                    }
                }
            }
        }
    }

    pub(super) fn update_demo(&mut self, dt: f32, engine_state: &mut EngineFrameState) {
        use crate::engine::demo::PlaybackEvent;
        let Some(player) = self.demo_player.as_mut() else { return };
        #[cfg(test)]
        let capture_time = demo_capture::TIME.get();
        #[cfg(test)]
        if let Some(time) = capture_time { player.set_capture_time(time); }
        let result = match self.demo_timedemo {
            #[cfg(test)]
            _ if capture_time.is_some() => player.advance(0.0),
            Some((_, frames)) => player.advance_timedemo(frames),
            None => player.advance(dt as f64),
        };
        let (events, finished) = match result {
            Ok(result) => result,
            Err(error) => {
                self.exit_to_menu();
                engine_state.server_active = false;
                let message = format!("Demo playback failed: {error}");
                self.sub_menu.status_line = message.clone();
                self.push_console_line(message);
                return;
            }
        };
        let mut received_snapshot = false;
        if let Some(old) = &self.demo_last_snapshot
            && let Some(latest) = events.iter().rev().find_map(|e| match e {
                PlaybackEvent::Snapshot(s) => Some(s.sequence),
                _ => None,
            })
            && latest.saturating_sub(old.sequence) > 1000
        {
            // Console notifications share rows with the snapshot backlog warning.
            self.demo_view.pickup_hud.snapshot_warning(latest.wrapping_add(1), old.sequence.wrapping_add(1));
        }
        for event in events {
            match event {
                PlaybackEvent::Map(name) => {
                    self.demo_last_snapshot = None;
                    self.demo_view = Default::default();
                    self.crosshair_scale = 0.5;
                    self.demo_center_print = None;
                    self.demo_impacts.clear();
                    self.demo_scores.clear();
                    self.demo_match_flags = 0;
                    received_snapshot = false;
                    // Recorded paths are never used as filesystem paths.
                    let name = name.rsplit(['/', '\\']).next().unwrap_or("");
                    self.load_map(name, None, engine_state);
                    if let Some(map) = self.active_map.as_mut() {
                        // Hide static map previews; recorded entities come from snapshots.
                        map.bots.clear();
                        map.pickups.clear();
                        map.begin_demo_procedures();
                        if self.demo_player.as_ref().is_some_and(|p| p.has_effect_table()) {
                            map.prepare_demo_sprays();
                        }
                    }
                    self.game_session = None;
                    self.set_relative_mouse(false);
                    engine_state.server_active = false;
                    // Asset loading time is not recorded playback time.
                    self.last_frame_time = Instant::now();
                    if self.active_map.is_none() {
                        self.demo_player = None;
                        self.demo_playing_name = None;
                        if let Some((rec, _)) = self.demo_recorder.take() {
                            let _ = rec.finish();
                            self.sub_menu.demos = scan_extension(find_data_subdir("Demos"), ".sdm");
                        }
                        self.demo_recording_info = None;
                        self.demo_timedemo = None;
                        return;
                    }
                }
                PlaybackEvent::Snapshot(snapshot) => {
                    received_snapshot = true;
                    self.demo_view.transition(self.demo_last_snapshot.as_ref(), &snapshot);
                    self.apply_demo_impacts(&snapshot);
                    self.demo_last_snapshot = Some(snapshot);
                }
                PlaybackEvent::Sound { name, volume } => {
                    if let Some(path) = demo_sound_path(&name) {
                        self.sfx.play_with_gain(&path, f32::from(volume) / 255.0);
                    }
                }
                PlaybackEvent::PlayerName { index, name } => {
                    if name.is_empty() || name.eq_ignore_ascii_case(b"unconnected") {
                        self.demo_scores.remove(&index);
                    } else {
                        self.demo_scores.entry(index).or_default().name = name;
                    }
                }
                PlaybackEvent::PlayerTime { index, time } => {
                    if time.is_finite() {
                        self.demo_scores.entry(index).or_default().start_time = time;
                    }
                }
                PlaybackEvent::Hud(_) => {}
                PlaybackEvent::MatchFlags(flags) => self.demo_match_flags = flags,
                PlaybackEvent::PlayerScore { index, score, ping, client } => {
                    let row = self.demo_scores.entry(index).or_default();
                    row.client = Some(client);
                    row.score = score;
                    row.ping_ms = (ping * 1000.0) as i32;
                }
                PlaybackEvent::PlayerTeam { index, team, client } => {
                    let row = self.demo_scores.entry(index).or_default();
                    row.team = team;
                    row.client = Some(client);
                }
                PlaybackEvent::Text(text) => {
                    let expanded = self.sub_menu.localization.demo_text(&text);
                    for line in expanded.split(|&b| b == b'\n') {
                        if !line.trim_ascii().is_empty() {
                            self.push_console_line(line.trim_ascii().to_vec());
                        }
                    }
                }
                PlaybackEvent::CenterPrint { text, duration } => {
                    let duration = duration.unwrap_or(self.scr_centertime);
                    let start = self.demo_last_snapshot.as_ref().map_or_else(
                        || self.demo_player.as_ref().and_then(|p| p.clock()).unwrap_or_default(),
                        |s| f64::from(s.server_time),
                    );
                    self.demo_center_print = (!text.is_empty() && duration.is_finite() && duration > 0.0)
                        .then_some((text, start + f64::from(duration)));
                }
            }
        }
        // A stop record can arrive with the last snapshot, even in a one-frame demo.
        // Leave that pose visible for clear_and_swap before returning to the menu.
        if finished && !received_snapshot {
            let timedemo_stats = self.demo_timedemo.take();
            let next = self.demo_next;
            self.exit_to_menu();
            engine_state.server_active = false;
            if let Some((start, frames)) = timedemo_stats {
                let secs = start.elapsed().as_secs_f32().max(0.001);
                let fps = frames as f32 / secs;
                let msg = format!("Timedemo: {frames} frames, {secs:.2}s, {fps:.1} fps");
                self.sub_menu.status_line = msg.clone();
                self.push_console_line(msg);
            } else {
                self.sub_menu.status_line = "Demo finished".into();
                if let Some(index) = next {
                    self.play_list_entry(index);
                }
            }
            return;
        }
        if let (Some(player), Some(last)) = (self.demo_player.as_ref(), self.demo_last_snapshot.as_ref()) {
            let now = player.presentation_time(last);
            if self.demo_center_print.as_ref().is_some_and(|(_, until)| now >= *until) {
                self.demo_center_print = None;
            }
            let elapsed = (now - self.demo_impact_time).max(0.0) as f32;
            self.demo_impact_time = now;
            self.demo_impacts.retain_mut(|impact| {
                impact.ttl -= elapsed;
                impact.ttl > 0.0
            });
            if let Some((start, frames)) = self.demo_timedemo.as_mut() {
                if *frames == 0 {
                    *start = Instant::now();
                }
                *frames += 1;
            }
            let frame = player.frame(last);
            if let Some(map) = self.active_map.as_ref() {
                let eye = frame.camera().0;
                let mut feet = eye;
                feet[2] -= last.player.pose().view_height as f32;
                let scene_now = player.scene_time(last);
                map.step_demo_casings(scene_now, elapsed, self.brass_trail, self.game_options.smoke_trails);
                for pos in map.take_brass_sounds() {
                    self.sfx.play_at("weapon/brass.wav", pos, 0.7);
                }
                map.move_demo_burst(feet);
                map.update_demo_sprays(last.objects.values().filter_map(|obj| {
                    // ClientUpdateAndQueueSnapshotObject (1000ec40) skips RF_NODRAW.
                    if obj.entity_type() != 9 || obj.render_fx() & 0x80000 != 0 { return None; }
                    let index = obj.effector_index();
                    let name = player.effect_name(index)?;
                    let (origin, yaw) = frame.entity_pose(obj);
                    Some((obj.number, obj.spawn_count(), index, name, origin, yaw))
                }));
            }
            let (origin, view_angles) = self.demo_view.present(&frame, last, now as f32);
            let active_weapon = last.player.active_weapon().max(0) as usize;
            let mg_ft = self.active_map.as_ref().map_or(0.033, |m| m.view_weapon_frame_time(1));
            let mg_ammo = if last.player.is_dead() { 0 } else { i32::from(last.player.weapon_ammo(1)) };
            self.demo_view.step_machinegun(
                if last.player.is_dead() { usize::MAX } else { active_weapon },
                mg_ammo,
                self.demo_view.frame_delta,
                mg_ft,
            );
            if origin.iter().chain(view_angles.iter()).all(|v| v.is_finite()) {
                self.cam_pos = origin;
                self.cam_yaw = view_angles[1] - 90.0;
                self.cam_pitch = view_angles[0];
            }
            let tex_dirs = self.active_texture_dirs();
            let layers = self.active_data_layers.clone().or_else(|| {
                find_data_subdir("Textures")
                    .as_deref()
                    .and_then(|d| d.parent())
                    .map(|p| crate::engine::custom_maps::DataLayers::single(p.to_path_buf()))
            });
            if let Some(map) = self.active_map.as_mut() {
                let tex_opts = TextureUploadOptions {
                    half_resolution: !self.advanced_graphics.texture_quality_high,
                    generate_mipmaps: true,
                    simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
                    compressed: self.advanced_graphics.compressed_textures,
                };
                let local_ent = last.player.client_entity_index();
                let mut previous = std::mem::take(&mut map.demo_entities);
                let time = player.presentation_time(last) as f32;
                map.demo_entities.reserve(previous.len());
                map.reset_demo_brush_visibility();
                map.demo_brush_models.clear();
                map.demo_mirror_model = player.model_name(last.player.model_index()).map(str::to_ascii_lowercase);
                if let Some(name) = map.demo_mirror_model.as_deref()
                    && !map.has_demo_smd_model(name)
                    && let Some(l) = layers.as_ref()
                {
                    let name = name.to_owned();
                    map.load_demo_smd_model_with_layers(l, &name, |tex_name| {
                        upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, tex_opts).map(|t| t.id)
                    });
                }
                for (&num, obj) in &last.objects {
                    if num == local_ent {
                        continue;
                    }
                    let Some(model_name) = player.model_name(obj.model_index()) else { continue };
                    if let Some(inline) = model_name.strip_prefix('*') {
                        if let Ok(model) = inline.parse::<usize>()
                            && let Some((translation, angles)) = frame.brush_pose(obj, time)
                        {
                            map.apply_demo_brush(model, translation, angles);
                            if obj.render_fx() & 0x80000 == 0 { map.demo_brush_models.push(model); }
                            if obj.render_fx() & 0x80000 == 0 && angles == [0.; 3] {
                                map.submit_demo_brush(model, translation);
                            }
                        }
                        continue;
                    }
                    let (origin, yaw) = frame.entity_pose(obj);
                    if !yaw.is_finite() || !origin.iter().all(|v| v.is_finite()) {
                        continue;
                    }
                    if model_name.is_empty()
                        || model_name.to_ascii_lowercase().ends_with(".slv")
                    {
                        continue;
                    }
                    if !map.has_demo_smd_model(model_name)
                        && let Some(l) = layers.as_ref()
                    {
                        let prev_nomip = map.no_mipmaps_textures().len();
                        map.load_demo_smd_model_with_layers(l, model_name, |tex_name| {
                            upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, tex_opts)
                                .map(|t| t.id)
                        });
                        let mag_filter = if self.display_settings.linear_filter || self.advanced_graphics.trilinear_filter {
                            GL_LINEAR
                        } else {
                            GL_NEAREST
                        };
                        for &tex_id in &map.no_mipmaps_textures()[prev_nomip..] {
                            unsafe {
                                glBindTexture(GL_TEXTURE_2D, tex_id);
                                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, mag_filter);
                            }
                        }
                    }
                    map.demo_entities.push(crate::frontend::map_view::DemoRenderEntity::from_snapshot(
                        obj, model_name, origin, yaw, time, player.actor_shot(num),
                        player.actor_death(num, time), &mut previous,
                    ));
                }
            }
        }
    }

}
