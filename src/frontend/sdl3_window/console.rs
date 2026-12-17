use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::engine::runtime::{
    EngineFrameState, InputEventQueue, MainLoopState, QueuedInputEvent, load_bot_definitions,
    run_main_loop,
};
use crate::engine::startup::Config;
use crate::renderer::fire::DeskFire;
use crate::renderer::formats::font::{FontGlyph32, FontMetrics};
use crate::renderer::formats::resource::load_named_texture_source;
use crate::renderer::formats::smd::SmdModelData;

use super::ffi::*;
#[cfg(target_os = "windows")]
use super::ffi::win_sdl3::*;
use super::settings::*;
use super::gl_textures::*;
use super::audio::*;
use super::session::*;
use super::*;

impl Sdl3Window {
    pub(super) fn save_render_cvars_to_shine_ini(&self) -> std::io::Result<PathBuf> {
        let path = PathBuf::from("Shine.ini");
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let entries: [(&str, String); 13] = [
            ("NoDraw", i32::from(self.no_draw).to_string()),
            ("DrawWorld", i32::from(self.draw_world).to_string()),
            ("NoCull", i32::from(self.no_cull).to_string()),
            ("LockPVS", i32::from(self.lock_pvs).to_string()),
            ("ShowLines", i32::from(self.show_lines).to_string()),
            ("ShowNormals", i32::from(self.show_normals).to_string()),
            ("FullBright", i32::from(self.full_bright).to_string()),
            ("NoBindTextures", i32::from(self.no_bind_textures).to_string()),
            ("NoMeshModel", i32::from(self.no_mesh_model).to_string()),
            ("PortalsRecursive", i32::from(self.portals_recursive).to_string()),
            ("TwoPartFog", i32::from(self.two_part_fog).to_string()),
            ("SmoothDlights", i32::from(self.smooth_dlights).to_string()),
            ("SkyAlways", i32::from(self.sky_always).to_string()),
        ];
        let mut out = existing;
        if !out.contains("[Render]") {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("[Render]\n");
        }
        for (k, v) in entries {
            let line = format!("{k}={v}");
            if let Some(pos) = out.find(&format!("{k}=")) {
                let end = out[pos..].find('\n').map_or(out.len(), |i| pos + i);
                out.replace_range(pos..end, &line);
            } else {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&line);
                out.push('\n');
            }
        }
        std::fs::write(&path, out)?;
        Ok(path)
    }

    pub(super) fn query_renderer_cvar(&self, name: &str) -> Option<String> {
        Some(match name {
            "r_nodraw" => i32::from(self.no_draw).to_string(),
            "r_drawworld" => i32::from(self.draw_world).to_string(),
            "r_nocull" => i32::from(self.no_cull).to_string(),
            "r_lockpvs" => i32::from(self.lock_pvs).to_string(),
            "r_showlines" => i32::from(self.show_lines).to_string(),
            "r_shownormals" => i32::from(self.show_normals).to_string(),
            "r_fullbright" => i32::from(self.full_bright).to_string(),
            "r_nobindtextures" => i32::from(self.no_bind_textures).to_string(),
            "r_nomeshmodel" => i32::from(self.no_mesh_model).to_string(),
            "r_portalsrecursive" => i32::from(self.portals_recursive).to_string(),
            "r_twopartfog" => i32::from(self.two_part_fog).to_string(),
            "r_smoothdlights" => i32::from(self.smooth_dlights).to_string(),
            "r_skyalways" => i32::from(self.sky_always).to_string(),
            "r_ambientlightscale" => format!("{:.3}", self.ambient_light_scale),
            "r_directlightscale" => format!("{:.3}", self.direct_light_scale),
            "r_wavescale" => format!("{:.3}", self.wave_scale),
            "r_znear" => format!("{:.3}", self.z_near),
            "r_zfar" => format!("{:.1}", self.z_far),
            "r_coronafade" => format!("{:.3}", self.corona_fade),
            "r_meshmodellodbias" => format!("{:.1}", self.mesh_model_lod_bias),
            "r_detaildistance" => format!("{:.1}", self.detail_distance),
            "r_detailscale" => format!("{:.3}", self.detail_scale),
            _ => return None,
        })
    }

    pub(super) fn push_console_line(&mut self, line: String) {
        self.console_lines.push(line);
        if self.console_lines.len() > 64 {
            let drain = self.console_lines.len() - 64;
            self.console_lines.drain(..drain);
        }
    }

    pub(super) fn drop_weapon_command(&mut self, arg: Option<&str>) -> String {
        let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) else {
            return "Not in a map.".to_string();
        };
        if sess.health <= 0 {
            return "Cannot drop weapon while dead.".to_string();
        }
        if let Some(name) = arg {
            let needle = name.trim().to_ascii_lowercase();
            let Some(idx) = crate::frontend::map_view::WEAPONS.iter().position(|w| {
                w.name.to_ascii_lowercase().contains(&needle) || w.hand_smd.to_ascii_lowercase().contains(&needle)
            }) else {
                return format!("Unknown weapon: {name}");
            };
            if idx == sess.active_weapon && sess.owned_weapons[idx] {
                return "Can't drop - Weapon is in use".to_string();
            }
            if idx == 0 || !sess.owned_weapons[idx] || sess.ammo[idx] <= 0 {
                return format!("Cannot drop {}", crate::frontend::map_view::WEAPONS[idx].name);
            }
            map.drop_weapon_at(sess.feet_pos, idx, sess.ammo[idx]);
            sess.owned_weapons[idx] = false;
            sess.ammo[idx] = 0;
            return format!("Dropped {}", crate::frontend::map_view::WEAPONS[idx].name);
        }
        let idx = sess.active_weapon;
        if idx == 0 || !sess.owned_weapons[idx] || sess.ammo[idx] <= 0 {
            return "Can't drop - Weapon is in use".to_string();
        }
        map.drop_weapon_at(sess.feet_pos, idx, sess.ammo[idx]);
        sess.owned_weapons[idx] = false;
        sess.ammo[idx] = 0;
        let next = (1..9).rev().find(|&i| sess.owned_weapons[i]).unwrap_or(0);
        sess.active_weapon = next;
        sess.weapon_fire_animation = None;
        sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
        sess.weapon_bar_highlight_timer = 1.5;
        format!("Dropped {}", crate::frontend::map_view::WEAPONS[idx].name)
    }

    pub(super) fn execute_console_line(
        &mut self,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        let cmd = self.console_input.trim().to_string();
        self.console_input.clear();
        if cmd.is_empty() {
            return;
        }
        self.push_console_line(format!("> {cmd}"));
        let lower = cmd.to_ascii_lowercase();
        if lower == "clear" {
            self.console_lines.clear();
        } else if let Some(arg) = lower.strip_prefix("hand ") {
            if let Ok(h) = arg.trim().parse::<u8>() && h <= 2 {
                if let Some(ref mut sess) = self.game_session {
                    sess.weapon_hand = h;
                }
                self.push_console_line(format!("weapon hand = {h}"));
            }
        } else if let Some((axis, arg)) = lower
            .strip_prefix("v_gun_x ").map(|a| (0usize, a))
            .or_else(|| lower.strip_prefix("v_gun_y ").map(|a| (1usize, a)))
            .or_else(|| lower.strip_prefix("v_gun_z ").map(|a| (2usize, a)))
        {
            if let Ok(val) = arg.trim().parse::<f32>() && val.is_finite() {
                if let Some(ref mut sess) = self.game_session {
                    sess.v_gun_offset[axis] = val;
                }
                let name = ["v_Gun_X", "v_Gun_Y", "v_Gun_Z"][axis];
                self.push_console_line(format!("{name} = {val}"));
            }
        } else if lower == "usemedipack" {
            if let Some(ref mut sess) = self.game_session {
                if sess.medipacks > 0 && sess.health > 0 {
                    sess.medipacks -= 1;
                    crate::frontend::map_view::apply_medipack_tactical_healing(
                        &mut sess.health,
                        100,
                        &mut sess.tactical_organ_damage,
                        &mut sess.tactical_bleed,
                        &sess.weapon_rules,
                    );
                    self.sfx.play("items/m_use.wav");
                    self.push_console_line("Used Medipack.".to_string());
                } else {
                    self.push_console_line("No medipack available.".to_string());
                }
            }
        } else if lower == "help" {
            self.push_console_line("Commands: help, clear, status, version, echo <t>, map <slv>, playdemo <path>, quit".to_string());
        } else if lower == "version" {
            self.push_console_line("Hired Team OS v1.0g (ShineNative SDL3/OpenGL)".to_string());
        } else if lower == "status" {
            self.push_console_line(format!(
                "res={}x{} fullscreen={} profile={} maps={}",
                self.width,
                self.height,
                self.sub_menu.fullscreen,
                self.sub_menu.active_profile,
                self.sub_menu.maps.len()
            ));
        } else if lower == "quit" || lower == "exit" {
            loop_state.quit_requested = true;
        } else if let Some(rest) = cmd.strip_prefix("echo ") {
            self.push_console_line(rest.to_string());
        } else if lower.starts_with("playdemo ") {
            self.start_demo(Path::new(cmd[9..].trim()));
        } else if lower.starts_with("map ") {
            let map_name = cmd[4..].trim().to_string();
            if map_name.is_empty() {
                self.push_console_line("Usage: map <name>".to_string());
            } else {
                self.load_map(&map_name, None, engine_state);
            }
        } else if lower == "disconnect" {
            self.exit_to_menu();
            engine_state.server_active = false;
            self.push_console_line("Disconnected from map.".to_string());
        } else if lower == "noclip" {
            let toggled = if let Some(ref mut sess) = self.game_session {
                sess.noclip = !sess.noclip;
                sess.velocity = [0.0; 3];
                Some(sess.noclip)
            } else {
                None
            };
            if let Some(on) = toggled {
                self.push_console_line(format!("noclip {}", if on { "ON" } else { "OFF" }));
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower == "give all" {
            if let Some(ref mut sess) = self.game_session {
                sess.owned_weapons = [true; 9];
                sess.ammo = [999, 200, 50, 50, 50, 50, 200, 100, 50];
                sess.health = 100;
                sess.armor = 100;
                self.push_console_line("Granted all weapons, ammo, health, and armor.".to_string());
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower.starts_with("name ") {
            let new_name = cmd[5..].trim();
            if !new_name.is_empty() {
                self.player_setup.name = new_name.to_string();
                let _ = native_player_setup_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                self.push_console_line(format!("Player name set to {}", self.player_setup.name));
            }
        } else if lower.starts_with("cl_color ") {
            if let Ok(val) = cmd[9..].trim().parse::<i32>() {
                self.player_setup.color = val;
                let _ = native_player_setup_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                self.push_console_line(format!("cl_color set to {val}"));
            } else {
                self.push_console_line("Usage: cl_color <int>".to_string());
            }
        } else if lower.starts_with("cl_crosshairetype ") {
            if let Ok(val) = cmd[18..].trim().parse::<u8>() {
                self.player_setup.crosshair_type = val.min(12);
                let _ = native_player_setup_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
                self.push_console_line(format!("cl_crosshairetype set to {}", self.player_setup.crosshair_type));
            } else {
                self.push_console_line("Usage: cl_crosshairetype <0..12>".to_string());
            }
        } else if lower.starts_with("model ") {
            let model = normalize_player_model_name(Some(cmd[6..].as_bytes()));
            self.preferred_player_model = model.clone();
            self.player_setup.model = model.clone();
            let _ = native_player_setup_path()
                .ok_or_else(|| std::io::Error::other("no user data directory"))
                .and_then(|path| save_player_setup_settings(&path, &self.player_setup));
            let model_str = String::from_utf8_lossy(&model).into_owned();
            if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
                sess.player_model = model.clone();
                let team_game = is_team_game(&sess.task_type);
                let data_dir = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf));
                let tex_dir = self.textures_dir.clone();
                if let Some(data) = data_dir.as_deref() {
                    map.load_local_player_model(
                        data,
                        &model,
                        team_game,
                        team_game.then_some(b"1"),
                        |tex_name| tex_dir.as_deref().and_then(|d| upload_rgba_texture(d, tex_name, true)).map(|t| t.id),
                    );
                }
            }
            self.push_console_line(format!("Player model set to {model_str}"));
        } else if lower == "stop" {
            self.demo_recording_info = None;
            if let Some((rec, _)) = self.demo_recorder.take() {
                match rec.finish() {
                    Ok(()) => {
                        self.sub_menu.demos = scan_extension(find_data_subdir("Demos"), ".sdm");
                        self.push_console_line("Completed demo".to_string());
                    }
                    Err(e) => self.push_console_line(format!("Error closing demo: {e}")),
                }
            } else {
                self.push_console_line("Not recording a demo.".to_string());
            }
        } else if lower.starts_with("record ") {
            if self.demo_recorder.is_some() {
                self.push_console_line("Already recording".to_string());
            } else {
                let parts: Vec<&str> = cmd.split_whitespace().collect();
                if parts.len() < 2 {
                    self.push_console_line("Usage: record <demoname> [map]".to_string());
                } else {
                    let demo_arg = parts[1];
                    if parts.len() >= 3 {
                        self.load_map(parts[2], None, engine_state);
                    }
                    if let Some(map_name) = self.active_map.as_ref().map(|m| m.name.clone()) {
                        let demos_dir = find_data_subdir("Demos")
                            .or_else(|| find_data_subdir("Maps").and_then(|p| p.parent().map(|d| d.join("Demos"))));
                        if let Some(dir) = demos_dir {
                            let mut path = dir.join(demo_arg);
                            if path.extension().is_none() {
                                path.set_extension("sdm");
                            }
                            match crate::engine::demo::DemoRecorder::create(&path, &map_name) {
                                Ok(rec) => {
                                    let disp_name = path.file_name().and_then(|n| n.to_str()).unwrap_or(demo_arg).to_string();
                                    self.demo_recorder = Some((rec, Instant::now()));
                                    self.demo_recording_info = Some((disp_name, path.clone()));
                                    self.push_console_line(format!("Recording to '{}'", path.display()));
                                }
                                Err(e) => self.push_console_line(format!("ERROR: Couldn't open for writing: {e}")),
                            }
                        } else {
                            self.push_console_line("Data/Demos directory not found.".to_string());
                        }
                    } else {
                        self.push_console_line("Not in a map. Usage: record <demoname> <map>".to_string());
                    }
                }
            }
        } else if lower.starts_with("play ") || lower.starts_with("timedemo ") {
            let is_timedemo = lower.starts_with("timedemo ");
            let arg = cmd.split_once(' ').map(|(_, r)| r.trim()).unwrap_or("");
            if arg.is_empty() {
                self.push_console_line(if is_timedemo { "Usage: timedemo <demoname>" } else { "Usage: play <demoname>" }.to_string());
            } else if let Some(demos_dir) = find_data_subdir("Demos") {
                let mut path = demos_dir.join(arg);
                if !path.is_file() && path.extension().is_none() {
                    path.set_extension("sdm");
                }
                self.start_demo(&path);
                if is_timedemo && self.demo_player.is_some() {
                    self.demo_timedemo = Some((Instant::now(), 0));
                }
            } else {
                self.push_console_line("Data/Demos directory not found.".to_string());
            }
        } else if let Some((cvar, val_str)) = lower.split_once(' ')
            && matches!(cvar, "scr_drawfps" | "scr_graphframetime" | "scr_graphvelocity" | "scr_printspeed" | "scr_centertime")
        {
            if cvar == "scr_centertime" {
                if let Ok(v) = val_str.trim().parse::<f32>() {
                    self.scr_centertime = v.clamp(0.5, 30.0);
                    self.push_console_line(format!("scr_centertime set to {:.1}", self.scr_centertime));
                } else {
                    self.push_console_line("Usage: scr_centertime <seconds>".to_string());
                }
            } else if let Ok(v) = val_str.trim().parse::<i32>() {
                let on = v != 0;
                match cvar {
                    "scr_drawfps" => self.scr_drawfps = on,
                    "scr_graphframetime" => self.scr_graph_frametime = on,
                    "scr_graphvelocity" => self.scr_graph_velocity = on,
                    "scr_printspeed" => self.scr_printspeed = on,
                    _ => {}
                }
                self.push_console_line(format!("{cvar} set to {v}"));
            } else {
                self.push_console_line(format!("Usage: {cvar} <0|1>"));
            }
        } else if let Some((cvar, val_str)) = lower.split_once(' ')
            && matches!(
                cvar,
                "r_nodraw"
                    | "r_drawworld"
                    | "r_nocull"
                    | "r_lockpvs"
                    | "r_showlines"
                    | "r_shownormals"
                    | "r_fullbright"
                    | "r_nobindtextures"
                    | "r_nomeshmodel"
                    | "r_portalsrecursive"
                    | "r_twopartfog"
                    | "r_smoothdlights"
                    | "r_skyalways"
                    | "r_ambientlightscale"
                    | "r_directlightscale"
                    | "r_wavescale"
                    | "r_znear"
                    | "r_zfar"
                    | "r_coronafade"
                    | "r_meshmodellodbias"
                    | "r_detaildistance"
                    | "r_detailscale"
            )
        {
            let trimmed = val_str.trim();
            match cvar {
                "r_ambientlightscale" | "r_directlightscale" | "r_wavescale" | "r_znear"
                | "r_zfar" | "r_coronafade" | "r_meshmodellodbias" | "r_detaildistance"
                | "r_detailscale" => {
                    if let Some(v) = trimmed.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        match cvar {
                            "r_ambientlightscale" => self.ambient_light_scale = v.clamp(0.0, 4.0),
                            "r_directlightscale" => self.direct_light_scale = v.clamp(0.0, 4.0),
                            "r_wavescale" => self.wave_scale = v.max(0.0),
                            "r_znear" => self.z_near = v.max(0.1).min(self.z_far - 1.0),
                            "r_zfar" => self.z_far = v.max(self.z_near + 1.0),
                            "r_coronafade" => self.corona_fade = v.max(0.0),
                            "r_meshmodellodbias" => self.mesh_model_lod_bias = v.max(1.0),
                            "r_detaildistance" => self.detail_distance = v.max(1.0),
                            "r_detailscale" => self.detail_scale = v.max(0.1),
                            _ => {}
                        }
                        self.push_console_line(format!("{cvar} set to {v}"));
                    } else {
                        self.push_console_line(format!("Usage: {cvar} <float>"));
                    }
                }
                _ => {
                    if let Ok(v) = trimmed.parse::<i32>() {
                        let on = v != 0;
                        match cvar {
                            "r_nodraw" => self.no_draw = on,
                            "r_drawworld" => self.draw_world = on,
                            "r_nocull" => self.no_cull = on,
                            "r_lockpvs" => self.lock_pvs = on,
                            "r_showlines" => self.show_lines = on,
                            "r_shownormals" => self.show_normals = on,
                            "r_fullbright" => self.full_bright = on,
                            "r_nobindtextures" => self.no_bind_textures = on,
                            "r_nomeshmodel" => self.no_mesh_model = on,
                            "r_portalsrecursive" => self.portals_recursive = on,
                            "r_twopartfog" => self.two_part_fog = on,
                            "r_smoothdlights" => self.smooth_dlights = on,
                            "r_skyalways" => self.sky_always = on,
                            _ => {}
                        }
                        self.push_console_line(format!("{cvar} set to {}", i32::from(on)));
                    } else {
                        self.push_console_line(format!("Usage: {cvar} <0|1>"));
                    }
                }
            }
        } else if let Some((cvar, val_str)) = lower.split_once(' ')
            && matches!(cvar, "cg_nomarks" | "cg_noshadows" | "cg_nosplash" | "cg_smoketrail" | "cl_autoswitch" | "cl_identitytarget" | "cg_brasstrail")
        {
            if let Ok(v) = val_str.trim().parse::<i32>() {
                let on = v != 0;
                match cvar {
                    "cg_nomarks" => self.game_options.bullet_marks = !on,
                    "cg_noshadows" => self.game_options.show_shadows = !on,
                    "cg_nosplash" => self.game_options.water_splashes = !on,
                    "cg_smoketrail" => self.game_options.smoke_trails = on,
                    "cl_autoswitch" => self.game_options.auto_switch_weapon = on,
                    "cl_identitytarget" => self.game_options.target_id = on,
                    _ => {}
                }
                let _ = native_game_options_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_game_options_settings(&path, self.game_options));
                self.push_console_line(format!("{cvar} set to {v}"));
            } else {
                self.push_console_line(format!("Usage: {cvar} <0|1>"));
            }
        } else if lower == "drop" || lower.starts_with("drop ") {
            let arg = cmd.get(4..).map(str::trim).filter(|s| !s.is_empty());
            let msg = self.drop_weapon_command(arg);
            self.push_console_line(msg);
        } else if lower == "respawn" || lower == "spawn" {
            if let (Some(map), Some(sess)) = (&self.active_map, &mut self.game_session) {
                let team_game = is_team_game(&sess.task_type);
                let (feet, yaw) = map.select_player_respawn(team_game);
                sess.feet_pos = feet;
                sess.velocity = [0.0; 3];
                sess.on_ground = false;
                sess.bob_cycle = 0.0;
                sess.bob_xy_speed = 0.0;
                sess.view_origin_spring.reset();
                sess.view_origin_spring_offset = [0.0; 3];
                self.cam_pos = [
                    sess.feet_pos[0],
                    sess.feet_pos[1],
                    sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                ];
                self.cam_yaw = yaw - 90.0;
                self.cam_pitch = 0.0;
                self.push_console_line("Respawned.".to_string());
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower == "cd stop" {
            self.music.stop();
            self.push_console_line("CD audio stopped.".to_string());
        } else if lower == "cd pause" {
            self.music.pause();
            self.push_console_line("CD audio paused.".to_string());
        } else if lower == "cd resume" {
            self.music.resume();
            self.push_console_line("CD audio resumed.".to_string());
        } else if let Some(arg) = lower.strip_prefix("cd play ").or_else(|| lower.strip_prefix("cd loop ")) {
            let looping = lower.starts_with("cd loop ");
            match arg.trim().parse::<u8>() {
                Ok(track) if (crate::engine::music::FIRST_TRACK..=crate::engine::music::LAST_TRACK).contains(&track) => {
                    self.music.play(track, looping);
                    self.push_console_line(format!("Playing track {track:02} (loop={looping})."));
                }
                _ => self.push_console_line(format!(
                    "Usage: cd play <{}-{}>",
                    crate::engine::music::FIRST_TRACK,
                    crate::engine::music::LAST_TRACK
                )),
            }
        } else if let Some(arg) = lower.strip_prefix("cd volume ") {
            if let Ok(vol) = arg.trim().parse::<f32>() {
                let vol = if vol.is_finite() { vol.clamp(0.0, 1.0) } else { 0.0 };
                self.audio_settings.music = (vol * 100.0).round() as u8;
                self.music.set_volume(self.audio_settings.effective_music());
                let saved = native_audio_settings_path()
                    .ok_or_else(|| std::io::Error::other("no user data directory"))
                    .and_then(|path| save_audio_settings(&path, self.audio_settings));
                self.push_console_line(format!("CD volume set to {:.2}.{}", vol,
                    if saved.is_err() { " Could not save audio settings." } else { "" }));
            } else {
                self.push_console_line("Usage: cd volume <0.0-1.0>".to_string());
            }
        } else if lower == "writeconfig" {
            let saved = self.save_render_cvars_to_shine_ini();
            self.push_console_line(match saved {
                Ok(path) => format!("Wrote renderer config to '{}'.", path.display()),
                Err(e) => format!("writeconfig failed: {e}"),
            });
        } else if let Some(val) = self.query_renderer_cvar(&lower) {
            self.push_console_line(format!("\"{lower}\" is \"{val}\""));
        } else {
            engine_state.command_buffer.extend_from_slice(cmd.as_bytes());
            engine_state.command_buffer.push(b'\n');
            self.push_console_line(format!("Queued: {cmd}"));
        }
    }


    pub(super) unsafe fn draw_console_overlay(&self, w: f32) {
        if !self.console_open {
            return;
        }
        draw_solid_rect(0.0, 0.0, w, 240.0, 0.03, 0.05, 0.09, 0.92);
        draw_solid_rect(0.0, 238.0, w, 2.0, 0.22, 0.42, 0.68, 0.96);
        if let Some(font) = &self.font {
            let max_lines = 10usize;
            let start = self.console_lines.len().saturating_sub(max_lines);
            for (row, line) in self.console_lines[start..].iter().enumerate() {
                draw_bitmap_text(font, line.as_bytes(), 12.0, 10.0 + row as f32 * 20.0, 1.0, 1.0);
            }
            let prompt = format!("> {}_", self.console_input);
            draw_bitmap_text(font, prompt.as_bytes(), 12.0, 214.0, 1.0, 1.0);
        }
    }

}
