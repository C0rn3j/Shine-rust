use std::path::{Path, PathBuf};

use crate::engine::runtime::{EngineFrameState, MainLoopState};

use super::gl_textures::*;
use super::session::*;
use super::settings::*;
use super::*;

const SCRIPT_LIMIT: usize = 64 * 1024;

#[derive(Default)]
pub(super) struct ConsoleProgram {
    // Empty overrides suppress the default gameplay action after unbind.
    bindings: std::collections::BTreeMap<u32, String>,
    aliases: std::collections::BTreeMap<String, String>,
    pending: Vec<u8>,
    waiting: bool,
    expansions: usize,
}

fn console_key(name: &str) -> Option<u32> {
    use super::ffi::*;
    let lower = name.to_ascii_lowercase();
    Some(match lower.as_str() {
        "space" => SDLK_SPACE,
        "tab" => SDLK_TAB,
        "up" => SDLK_UP,
        "down" => SDLK_DOWN,
        "left" => SDLK_LEFT,
        "right" => SDLK_RIGHT,
        "enter" => SDLK_RETURN,
        key if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() => key.as_bytes()[0] as u32,
        key => SDLK_F1 + key.strip_prefix('f')?.parse::<u32>().ok().filter(|n| (2..=12).contains(n))? - 1,
    })
}

fn launch_commands(args: impl Iterator<Item = String>) -> String {
    let mut commands = Vec::<String>::new();
    let mut active = false;
    for arg in args {
        if let Some(name) = arg.strip_prefix('+') {
            active = !name.is_empty();
            if active { commands.push(name.to_owned()); }
        } else if arg.starts_with('-') {
            active = false;
        } else if active && let Some(line) = commands.last_mut() {
            line.push(' ');
            line.push_str(&arg);
        }
    }
    commands.join("\n")
}

#[test]
fn parse_command_line_selects_plus_commands() {
    let args = ["-width", "800", "+lev", "enter", "Team", "+echo", "hello", "-window", "+score"];
    assert_eq!(launch_commands(args.into_iter().map(str::to_owned)), "lev enter Team\necho hello\nscore");
}

impl ConsoleProgram {
    fn prepend(&mut self, body: &str) -> Result<(), &'static str> {
        // Keep this budget across wait boundaries, including mutually recursive scripts.
        if self.expansions >= 64 {
            return Err("Console expansion limit reached.");
        }
        if body.len() + self.pending.len() + 1 > SCRIPT_LIMIT {
            return Err("Console command buffer full.");
        }
        self.expansions += 1;
        self.pending.splice(..0, body.bytes().chain(std::iter::once(b'\n')));
        Ok(())
    }
}

fn read_console_script(name: &str) -> Result<String, String> {
    use std::io::Read;
    let path = Path::new(name);
    if path.file_name() != Some(name.as_ref()) || name.contains(['/', '\\', ':'])
        || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("cfg"))
    {
        return Err("Usage: exec <filename.cfg> (in ShineNative/Scripts)".into());
    }
    let dir = native_progress_dir().and_then(|p| p.parent().map(|d| d.join("Scripts")))
        .ok_or("No user data directory.")?;
    let path = dir.join(name);
    let error = |e| format!("Cannot exec {}: {e}", path.display());
    if !path.symlink_metadata().map_err(error)?.is_file() {
        return Err("Expected a regular script file.".into());
    }
    let mut body = String::new();
    std::fs::File::open(&path).map_err(error)?.take(SCRIPT_LIMIT as u64)
        .read_to_string(&mut body).map_err(error)?;
    if body.len() >= SCRIPT_LIMIT || body.contains('\0') {
        return Err("Invalid or oversized console script.".into());
    }
    Ok(body.trim_start_matches('\u{feff}').lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>().join("\n"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConsoleItemKind {
    Command,
    ArchiveCvar,
    ClientCvar,
}

impl ConsoleItemKind {
    pub(super) fn color(self) -> [f32; 4] {
        // GetConsoleAutocompleteItemColor (0x10145950)
        match self {
            Self::Command => [1.0, 1.0, 0.0, 1.0],
            Self::ArchiveCvar => [0.0, 1.0, 0.0, 1.0],
            Self::ClientCvar => [0.588235, 1.0, 0.392157, 1.0],
        }
    }
}

const CONSOLE_AUTOCOMPLETE_ITEMS: &[(&str, ConsoleItemKind)] = &[
    ("alias", ConsoleItemKind::Command),
    ("aviplay", ConsoleItemKind::Command),
    ("bind", ConsoleItemKind::Command),
    ("botcommand", ConsoleItemKind::Command),
    ("ai_botsdump", ConsoleItemKind::Command),
    ("bot", ConsoleItemKind::Command),
    ("bornbot", ConsoleItemKind::Command),
    ("clearcache", ConsoleItemKind::Command),
    ("clearmgmframes", ConsoleItemKind::Command),
    ("kick", ConsoleItemKind::Command),
    ("loadrmap", ConsoleItemKind::Command),
    ("recalcjumppads", ConsoleItemKind::Command),
    ("removebot", ConsoleItemKind::Command),
    ("statmem", ConsoleItemKind::Command),
    ("cd", ConsoleItemKind::Command),
    ("changelevel", ConsoleItemKind::Command),
    ("clear", ConsoleItemKind::Command),
    ("cl_color", ConsoleItemKind::ArchiveCvar),
    ("cl_crosshairetype", ConsoleItemKind::ArchiveCvar),
    ("color", ConsoleItemKind::Command),
    ("demos", ConsoleItemKind::Command),
    ("dir", ConsoleItemKind::Command),
    ("disconnect", ConsoleItemKind::Command),
    ("echo", ConsoleItemKind::Command),
    ("exec", ConsoleItemKind::Command),
    ("exit", ConsoleItemKind::Command),
    ("fly", ConsoleItemKind::Command),
    ("fraglimit", ConsoleItemKind::ClientCvar),
    ("g_forcerespawn", ConsoleItemKind::ClientCvar),
    ("give", ConsoleItemKind::Command),
    ("getscore", ConsoleItemKind::Command),
    ("god", ConsoleItemKind::Command),
    ("help", ConsoleItemKind::Command),
    ("isbinded", ConsoleItemKind::Command),
    ("kill", ConsoleItemKind::Command),
    ("lev", ConsoleItemKind::Command),
    ("load", ConsoleItemKind::Command),
    ("map", ConsoleItemKind::Command),
    ("maps", ConsoleItemKind::Command),
    ("mapsloop", ConsoleItemKind::Command),
    ("message", ConsoleItemKind::Command),
    ("model", ConsoleItemKind::ArchiveCvar),
    ("name", ConsoleItemKind::ArchiveCvar),
    ("nextmap", ConsoleItemKind::Command),
    ("noclip", ConsoleItemKind::Command),
    ("notarget", ConsoleItemKind::Command),
    ("og_inaccuracy", ConsoleItemKind::ClientCvar),
    ("parsecommandline", ConsoleItemKind::Command),
    ("path", ConsoleItemKind::Command),
    ("pause", ConsoleItemKind::Command),
    ("ping", ConsoleItemKind::Command),
    ("playdemo", ConsoleItemKind::Command),
    ("playintro", ConsoleItemKind::Command),
    ("pointsofvictory", ConsoleItemKind::ClientCvar),
    ("quit", ConsoleItemKind::Command),
    ("record", ConsoleItemKind::Command),
    ("restart", ConsoleItemKind::Command),
    ("r_ambient_light_scale", ConsoleItemKind::ClientCvar),
    ("r_detail_distance", ConsoleItemKind::ClientCvar),
    ("r_detail_nums", ConsoleItemKind::ClientCvar),
    ("r_detail_scale", ConsoleItemKind::ClientCvar),
    ("r_direct_light_scale", ConsoleItemKind::ClientCvar),
    ("r_draw_world", ConsoleItemKind::ClientCvar),
    ("r_drawworld", ConsoleItemKind::ClientCvar),
    ("r_fullbright", ConsoleItemKind::ClientCvar),
    ("r_lockpvs", ConsoleItemKind::ClientCvar),
    ("r_nobindtextures", ConsoleItemKind::ClientCvar),
    ("r_nocull", ConsoleItemKind::ClientCvar),
    ("r_nodraw", ConsoleItemKind::ClientCvar),
    ("r_nomeshmodel", ConsoleItemKind::ClientCvar),
    ("r_portalsrecursive", ConsoleItemKind::ArchiveCvar),
    ("r_showlines", ConsoleItemKind::ClientCvar),
    ("r_shownormals", ConsoleItemKind::ClientCvar),
    ("r_skyalways", ConsoleItemKind::ClientCvar),
    ("r_smoothdlights", ConsoleItemKind::ClientCvar),
    ("r_twopartfog", ConsoleItemKind::ClientCvar),
    ("r_wave_scale", ConsoleItemKind::ClientCvar),
    ("r_zfar", ConsoleItemKind::ClientCvar),
    ("r_znear", ConsoleItemKind::ClientCvar),
    ("save", ConsoleItemKind::Command),
    ("say", ConsoleItemKind::Command),
    ("say_team", ConsoleItemKind::Command),
    ("score", ConsoleItemKind::Command),
    ("screenshot", ConsoleItemKind::Command),
    ("sizedown", ConsoleItemKind::Command),
    ("sizeup", ConsoleItemKind::Command),
    ("startdemos", ConsoleItemKind::Command),
    ("stop", ConsoleItemKind::Command),
    ("stopdemo", ConsoleItemKind::Command),
    ("taunt", ConsoleItemKind::Command),
    ("teammessage", ConsoleItemKind::Command),
    ("tell", ConsoleItemKind::Command),
    ("timedemo", ConsoleItemKind::Command),
    ("timelimit", ConsoleItemKind::ClientCvar),
    ("togglemenu", ConsoleItemKind::Command),
    ("unbind", ConsoleItemKind::Command),
    ("v_zoomfov", ConsoleItemKind::ClientCvar),
    ("viewsize", ConsoleItemKind::ClientCvar),
    ("wait", ConsoleItemKind::Command),
    ("weapnext", ConsoleItemKind::Command),
    ("weapon", ConsoleItemKind::Command),
    ("weapprev", ConsoleItemKind::Command),
    ("writeconfig", ConsoleItemKind::Command),
    ("zoomoff", ConsoleItemKind::Command),
    ("zoomon", ConsoleItemKind::Command),
];

pub(super) fn console_autocomplete_matches(input: &str) -> Vec<(&'static str, ConsoleItemKind)> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains(' ') {
        return Vec::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    CONSOLE_AUTOCOMPLETE_ITEMS
        .iter()
        .copied()
        .filter(|(name, _)| name.starts_with(&lower))
        .collect()
}

type BoolRenderCvar = (
    &'static str,
    &'static str,
    fn(&Sdl3Window) -> bool,
    fn(&mut Sdl3Window) -> &mut bool,
);

pub(super) const BOOL_RENDER_CVARS: &[BoolRenderCvar] = &[
    ("r_nodraw", "NoDraw", |s| s.no_draw, |s| &mut s.no_draw),
    ("r_drawworld", "DrawWorld", |s| s.draw_world, |s| &mut s.draw_world),
    ("r_nocull", "NoCull", |s| s.no_cull, |s| &mut s.no_cull),
    ("r_lockpvs", "LockPVS", |s| s.lock_pvs, |s| &mut s.lock_pvs),
    ("r_showlines", "ShowLines", |s| s.show_lines, |s| &mut s.show_lines),
    ("r_shownormals", "ShowNormals", |s| s.show_normals, |s| &mut s.show_normals),
    ("r_fullbright", "FullBright", |s| s.full_bright, |s| &mut s.full_bright),
    ("r_nobindtextures", "NoBindTextures", |s| s.no_bind_textures, |s| &mut s.no_bind_textures),
    ("r_nomeshmodel", "NoMeshModel", |s| s.no_mesh_model, |s| &mut s.no_mesh_model),
    ("r_portalsrecursive", "PortalsRecursive", |s| s.portals_recursive, |s| &mut s.portals_recursive),
    ("r_twopartfog", "TwoPartFog", |s| s.two_part_fog, |s| &mut s.two_part_fog),
    ("r_nolightstylesflare", "NoLightStylesFlare", |s| s.no_light_styles_flare, |s| &mut s.no_light_styles_flare),
    ("r_smoothdlights", "SmoothDlights", |s| s.smooth_dlights, |s| &mut s.smooth_dlights),
    ("r_skyalways", "SkyAlways", |s| s.sky_always, |s| &mut s.sky_always),
];

impl Sdl3Window {
    fn list_map_directory(&mut self) {
        let Some(dir) = find_data_subdir("Maps") else {
            self.push_console_line("Data/Maps directory not found.");
            return;
        };
        let names = scan_extension(Some(dir.clone()), ".slv");
        self.push_console_line(format!("Maps list from directory <{}>", dir.display()));
        self.push_console_line("Name   Len   Title");
        let mut count = 0;
        for name in names {
            let path = dir.join(&name);
            let Ok(meta) = path.metadata() else { continue };
            if !meta.is_file() || name.starts_with('.') {
                continue;
            }
            let title = match crate::renderer::formats::slv::read_slv_objects_from_file(&path) {
                Ok(objects) => {
                    let stem = &name[..name.len() - 4];
                    crate::engine::custom_maps::parse_slv_metadata_from_objects(&objects, stem, stem).0
                }
                Err(_) => "[invalid or unreadable SLV]".to_owned(),
            };
            self.push_console_line(format!("{name}   {:.3}k   {title}", meta.len() as f64 / 1024.0));
            count += 1;
        }
        self.push_console_line(format!("End list ({count} maps)"));
    }

    pub(super) fn persist_player_setup(&self) {
        let _ = self.persist_config();
    }

    pub(super) fn save_render_cvars_to_shine_toml(&self) -> std::io::Result<PathBuf> {
        let path = self
            .config_path
            .clone()
            .or_else(native_shine_toml_path)
            .ok_or_else(|| std::io::Error::other("no user data directory"))?;
        save_shine_toml(&path, &self.to_shine_config())?;
        Ok(path)
    }

    pub(super) fn query_renderer_cvar(&self, name: &str) -> Option<String> {
        if let Some(&(_, _, get, _)) = BOOL_RENDER_CVARS.iter().find(|&&(c, _, _, _)| c == name) {
            return Some(i32::from(get(self)).to_string());
        }
        Some(match name {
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

    fn try_set_renderer_cvar(&mut self, cvar: &str, val_str: &str) -> bool {
        let trimmed = val_str.trim();
        if let Some(&(_, _, _, get_mut)) = BOOL_RENDER_CVARS.iter().find(|&&(c, _, _, _)| c == cvar) {
            if let Ok(v) = trimmed.parse::<i32>() {
                let on = v != 0;
                *get_mut(self) = on;
                self.push_console_line(format!("{cvar} set to {}", i32::from(on)));
            } else {
                self.push_console_line(format!("Usage: {cvar} <0|1>"));
            }
            return true;
        }
        let is_float = matches!(
            cvar,
            "r_ambientlightscale"
                | "r_directlightscale"
                | "r_wavescale"
                | "r_znear"
                | "r_zfar"
                | "r_coronafade"
                | "r_meshmodellodbias"
                | "r_detaildistance"
                | "r_detailscale"
        );
        if !is_float {
            return false;
        }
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
        true
    }

    pub(super) fn push_console_line(&mut self, line: impl Into<Vec<u8>>) {
        let line = line.into();
        if self.active_map.is_some() && !self.console_open {
            let now_sec = self.start_time.elapsed().as_secs_f32();
            self.console_notify.push((line.clone(), now_sec));
            if self.console_notify.len() > 4 {
                self.console_notify.remove(0);
            }
        }
        self.console_lines.push(line);
        if self.console_lines.len() > 256 {
            let drain = self.console_lines.len() - 256;
            self.console_lines.drain(..drain);
        }
        self.console_scroll_offset = 0;
    }

    pub(super) fn drop_weapon_command(&mut self, arg: Option<&str>) -> String {
        let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) else {
            return "Not in a map.".to_string();
        };
        if sess.health <= 0 {
            return "Cannot drop weapon while dead.".to_string();
        }
        let (idx, switch_after) = if let Some(name) = arg {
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
            (idx, false)
        } else {
            let idx = sess.active_weapon;
            if idx == 0 || !sess.owned_weapons[idx] || sess.ammo[idx] <= 0 {
                return "Can't drop - Weapon is in use".to_string();
            }
            (idx, true)
        };
        map.drop_weapon_at(sess.feet_pos, idx, sess.ammo[idx]);
        sess.owned_weapons[idx] = false;
        sess.ammo[idx] = 0;
        if switch_after {
            let next = (1..9).rev().find(|&i| sess.owned_weapons[i]).unwrap_or(0);
            sess.active_weapon = next;
            sess.weapon_fire_animation = None;
            sess.pending_weapon_switch = None;
            sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
            sess.weapon_bar_highlight_timer = 1.5;
        }
        format!("Dropped {}", crate::frontend::map_view::WEAPONS[idx].name)
    }

    pub(super) fn execute_console_line(
        &mut self,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        let cmd = self.console_input.trim().to_string();
        self.console_input.clear();
        self.console_cursor = 0;
        self.console_ac_dismissed = false;
        self.console_history_pos = None;
        self.console_scroll_offset = 0;
        if let Some(team) = self.chat_prompt.take() {
            self.console_open = false;
            self.set_relative_mouse(self.active_map.is_some() && !self.pause_menu_open && self.controls_settings.capture_mouse);
            self.local_chat(if team { "say_team" } else { "say" }, &cmd);
            return;
        }
        if cmd.is_empty() {
            return;
        }
        if self.console_history.last().map(String::as_str) != Some(cmd.as_str()) {
            self.console_history.push(cmd.clone());
            if self.console_history.len() > 64 {
                self.console_history.remove(0);
            }
        }
        self.push_console_line(format!("> {cmd}"));
        self.queue_console_text(&cmd, loop_state, engine_state);
    }

    pub(super) fn run_key_binding(&mut self, key: u32, repeat: bool, loop_state: &mut MainLoopState, engine_state: &mut EngineFrameState) -> bool {
        let Some(command) = self.console_program.bindings.get(&key) else { return false };
        if !repeat && !command.is_empty() {
            let command = command.clone();
            self.queue_console_text(&command, loop_state, engine_state);
        }
        true
    }

    fn queue_console_text(&mut self, cmd: &str, loop_state: &mut MainLoopState, engine_state: &mut EngineFrameState) {
        let program = &mut self.console_program;
        if program.pending.len() + cmd.len() + 1 > SCRIPT_LIMIT {
            self.push_console_line("Console command buffer full.");
            return;
        }
        program.pending.extend_from_slice(cmd.as_bytes());
        program.pending.push(b'\n');
        if !program.waiting {
            self.resume_console_commands(loop_state, engine_state);
        }
    }

    pub(super) fn resume_console_commands(
        &mut self,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        self.console_program.waiting = false;
        // Remove one statement before dispatch: exec and aliases can insert work at the front.
        for _ in 0..1024 {
            if self.console_program.pending.is_empty() || loop_state.quit_requested {
                self.console_program.expansions = 0;
                return;
            }
            let mut line = Vec::new();
            crate::engine::runtime::execute_pending_commands(&mut self.console_program.pending, |cmd| {
                line.extend_from_slice(cmd);
                false
            });
            let text = String::from_utf8_lossy(&line);
            let cmd = text.trim();
            if cmd.is_empty() || cmd.starts_with("//") {
                continue;
            }
            if cmd.split_ascii_whitespace().next().is_some_and(|v| v.eq_ignore_ascii_case("wait")) {
                self.console_program.waiting = true;
                return;
            }
            self.dispatch_console_command(cmd, loop_state, engine_state);
        }
        self.console_program.expansions = 0;
        if !self.console_program.pending.is_empty() {
            self.console_program.pending.clear();
            self.push_console_line("Console command limit reached.");
        }
    }

    fn dispatch_console_command(
        &mut self,
        cmd: &str,
        loop_state: &mut MainLoopState,
        engine_state: &mut EngineFrameState,
    ) {
        let lower = cmd.to_ascii_lowercase();
        let cmd_arg = |name: &str| -> Option<&str> {
            let rest = lower.strip_prefix(name)?;
            (rest.is_empty() || rest.starts_with(' ')).then(|| cmd[name.len()..].trim())
        };
        let verb = lower.split_ascii_whitespace().next().unwrap_or_default();
        if matches!(verb, "statmem" | "clearcache" | "bot" | "bornbot" | "kick" | "removebot"
            | "ai_botsdump" | "loadrmap" | "recalcjumppads" | "clearmgmframes") {
            if let Err(e) = self.diagnostic_command(verb, cmd[verb.len()..].trim()) {
                self.push_console_line(e);
            }
        } else if verb == "parsecommandline" {
            let commands = launch_commands(std::env::args_os().skip(1).map(|s| s.to_string_lossy().into_owned()));
            if let Err(message) = self.console_program.prepend(&commands) {
                self.push_console_line(message);
            }
        } else if matches!(verb, "sizeup" | "sizedown" | "viewsize") {
            let arg = cmd[verb.len()..].trim();
            self.view_size = match verb {
                "sizeup" => self.view_size + 10,
                "sizedown" => self.view_size - 10,
                _ if arg.is_empty() => self.view_size,
                _ => match arg.parse::<i32>() {
                    Ok(size) => size,
                    Err(_) => {
                        self.push_console_line("Usage: viewsize <30-100>");
                        return;
                    }
                },
            }.clamp(30, 100);
            self.push_console_line(format!("\"viewsize\" is \"{}\"", self.view_size));
        } else if matches!(verb, "aviplay" | "playintro") {
            let files = if verb == "playintro" {
                if self.active_map.is_some() {
                    self.push_console_line("PlayIntro requires the main menu.");
                    return;
                }
                vec!["intronmg.avi", "introhtt.avi"]
            } else {
                let name = cmd.split_whitespace().nth(1).unwrap_or("").trim_matches('"');
                if name.is_empty() || name.contains(['/', '\\', ':']) {
                    self.push_console_line("Usage: aviplay <filename> [full]");
                    return;
                }
                vec![name]
            };
            for file in files {
                match self.play_avi_movie(file) {
                    Ok(true) => {}
                    Ok(false) => { loop_state.quit_requested = true; break; }
                    Err(e) => self.push_console_line(format!("Cannot play {file}: {e}")),
                }
            }
        } else if matches!(verb, "say" | "say_team" | "tell" | "message" | "teammessage") {
            self.local_chat(verb, cmd[verb.len()..].trim());
        } else if matches!(verb, "score" | "getscore" | "ping") {
            self.show_scores(verb, cmd[verb.len()..].trim());
        } else if matches!(verb, "taunt" | "botcommand" | "pause" | "togglemenu") {
            self.toggle_match_menu(verb);
        } else if matches!(verb, "bind" | "unbind" | "isbinded") {
            let args = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
            if args.len() < 2 || (verb == "bind" && args.len() < 3) || (verb != "bind" && args.len() != 2) {
                self.push_console_line("Usage: bind <key> <command> | unbind <key> | isbinded <key>");
                return;
            }
            let name = String::from_utf8_lossy(&args[1]);
            let Some(key) = console_key(&name) else {
                self.push_console_line(format!("Unknown or reserved key: {name}"));
                return;
            };
            if verb == "isbinded" {
                let action = self.console_program.bindings.get(&key).map(String::as_str)
                    .or_else(|| self.controls_settings.keys.iter().position(|&k| k == key).map(|i| BIND_NAMES[i]))
                    .or_else(|| match name.to_ascii_lowercase().as_str() {
                        "t" => Some("taunt"), "r" => Some("botcommand"), "g" => Some("drop"),
                        "tab" => Some("score"), "f3" => Some("map info"), "f6" => Some("third person"),
                        _ => None,
                    });
                self.push_console_line(match action {
                    Some(action) if !action.is_empty() => format!("\"{name}\" is bound to \"{action}\""),
                    _ => format!("\"{name}\" is not bound"),
                });
            } else {
                let action = String::from_utf8_lossy(&args[2..].join(&b' ')).into_owned();
                self.console_program.bindings.insert(key, action);
                self.keys_held.remove(&key);
            }
        } else if verb == "alias" {
            let args = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
            if args.len() < 3 || args[1].is_empty() || args[1].iter().any(u8::is_ascii_whitespace) {
                self.push_console_line("Usage: alias <name> <commands>");
                return;
            }
            let name = String::from_utf8_lossy(&args[1]).to_ascii_lowercase();
            let body = String::from_utf8_lossy(&args[2..].join(&b' ')).into_owned();
            self.console_program.aliases.insert(name, body);
        } else if verb == "exec" {
            let args = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
            if args.len() != 2 {
                self.push_console_line("Usage: exec <filename.cfg>");
                return;
            }
            let name = String::from_utf8_lossy(&args[1]);
            match read_console_script(&name) {
                Ok(body) => match self.console_program.prepend(&body) {
                    Ok(()) => self.push_console_line(format!("execing {name}")),
                    Err(msg) => self.push_console_line(msg),
                },
                Err(msg) => self.push_console_line(msg),
            }
        } else if matches!(verb, "path" | "load" | "save") {
            // All three original registrations share the empty callback at 0x100041f0.
            return;
        } else if matches!(verb, "zoomon" | "zoomoff") {
            if let Some(sess) = self.game_session.as_mut().filter(|s| s.health > 0) {
                sess.zoom.enabled = verb == "zoomon";
            }
        } else if let Some(arg) = cmd_arg("v_zoomfov") {
            if !arg.is_empty() {
                let Some(value) = arg.parse::<f32>().ok().filter(|v| v.is_finite()) else {
                    self.push_console_line("Usage: v_zoomfov <1-160>");
                    return;
                };
                self.zoom_fov = value.clamp(1.0, 160.0);
            }
            self.push_console_line(format!("\"v_zoomfov\" is \"{}\"", self.zoom_fov));
        } else if matches!(verb, "weapon" | "weapnext" | "weapprev") {
            let Some(sess) = self.game_session.as_mut() else {
                self.push_console_line("Not in a map.");
                return;
            };
            if sess.health <= 0 {
                return;
            }
            let target = if verb == "weapon" {
                let args = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
                let id = args.get(1).and_then(|arg| std::str::from_utf8(arg).ok()?.parse::<usize>().ok());
                if args.len() != 2 || !id.is_some_and(|i| i < sess.owned_weapons.len()) {
                    self.push_console_line("Usage: weapon <0-8>");
                    return;
                }
                id
            } else {
                cycle_owned_weapon_with_ammo(
                    &sess.owned_weapons, &sess.ammo, sess.active_weapon,
                    verb == "weapnext", &sess.weapon_rules,
                )
            };
            if let Some(target) = target {
                let ft = self.active_map.as_ref()
                    .map_or(0.033, |map| map.view_weapon_frame_time(sess.active_weapon));
                if request_weapon_switch(sess, target, ft) {
                    sess.weapon_bar_highlight_timer = 1.5;
                }
            }
        } else if lower == "clear" {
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
            if let (Some(map), Some(sess)) = (&self.active_map, &self.game_session) {
                self.push_console_line(format!("Map: {} ({})", map.name, sess.task_type));
                self.show_scores("score", "");
            }
            self.push_console_line(format!(
                "res={}x{} fullscreen={} profile={} maps={} custom_maps={}",
                self.width,
                self.height,
                self.sub_menu.fullscreen,
                self.sub_menu.active_profile,
                self.sub_menu.maps.len(),
                self.sub_menu.custom_maps.len()
            ));
        } else if verb == "screenshot" {
            self.screenshot_pending = true;
        } else if verb == "dir" {
            self.list_map_directory();
        } else if lower == "maps" {
            if !self.sub_menu.maps.is_empty() {
                let og_list = self.sub_menu.maps.join(", ");
                self.push_console_line(format!("OG maps ({}): {og_list}", self.sub_menu.maps.len()));
            }
            if self.sub_menu.custom_maps.is_empty() {
                self.push_console_line("Custom maps: none discovered".to_string());
            } else {
                let custom_list: Vec<String> = self
                    .sub_menu
                    .custom_maps
                    .iter()
                    .map(|p| format!("{} [{}]", p.id, p.short_mode()))
                    .collect();
                self.push_console_line(format!(
                    "Custom maps ({}): {}",
                    custom_list.len(),
                    custom_list.join(", ")
                ));
            }
        } else if lower == "quit" || lower == "exit" {
            loop_state.quit_requested = true;
        } else if verb == "echo" {
            let args = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
            self.push_console_line(args[1..].join(&b' '));
        } else if lower.starts_with("playdemo ") {
            self.start_demo(Path::new(cmd[9..].trim()));
        } else if matches!(verb, "lev" | "changelevel" | "mapsloop" | "nextmap") {
            if let Err(message) = self.level_command(verb, cmd, engine_state) {
                self.push_console_line(message);
            }
        } else if lower.starts_with("map ") {
            let map_name = cmd[4..].trim().to_string();
            if map_name.is_empty() {
                self.push_console_line("Usage: map <name>".to_string());
            } else {
                self.load_map(&map_name, None, engine_state);
            }
        } else if verb == "restart" {
            if let (Some(source), Some(layers), Some(session)) = (
                self.restart_source.clone(), self.active_data_layers.clone(), self.game_session.as_ref(),
            ) {
                self.load_map_from_layers(
                    &source.path, &source.name, layers, session.mission_index,
                    source.pack.as_ref(), source.level.as_ref(), engine_state,
                );
            } else {
                self.push_console_line("No active game to restart.");
            }
        } else if verb == "startdemos" || verb == "demos" {
            if verb == "startdemos" {
                let args = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
                if args.len() < 2 {
                    self.push_console_line("Usage: startdemos <name> [name ...]");
                    return;
                }
                let Some(dir) = find_data_subdir("Demos") else {
                    self.push_console_line("Data/Demos directory not found.");
                    return;
                };
                let mut paths = Vec::new();
                for arg in &args[1..] {
                    let name = String::from_utf8_lossy(arg);
                    let mut file = PathBuf::from(name.as_ref());
                    if file.extension().is_none() { file.set_extension("sdm"); }
                    let Some(path) = file.to_str().filter(|n| !n.contains(['/', '\\', ':']))
                        .and_then(|n| crate::engine::custom_maps::find_relative_file_ci(&dir, &[n])) else {
                        self.push_console_line(format!("Demo not found: {name}"));
                        return;
                    };
                    paths.push(path);
                }
                self.demo_list = paths;
            }
            self.play_list_entry(0);
        } else if verb == "stopdemo" {
            if self.demo_player.is_some() {
                self.exit_to_menu();
                engine_state.server_active = false;
            }
        } else if lower == "disconnect" {
            self.exit_to_menu();
            engine_state.server_active = false;
            self.push_console_line("Disconnected from map.".to_string());
        } else if matches!(verb, "god" | "notarget" | "fly" | "noclip") {
            let toggled = if let Some(ref mut sess) = self.game_session {
                let flag = match verb {
                    "god" => &mut sess.god,
                    "notarget" => &mut sess.notarget,
                    "fly" => {
                        sess.noclip = false;
                        sess.velocity = [0.0; 3];
                        &mut sess.fly
                    }
                    _ => {
                        sess.fly = false;
                        sess.velocity = [0.0; 3];
                        &mut sess.noclip
                    }
                };
                *flag = !*flag;
                Some(*flag)
            } else {
                None
            };
            if let Some(on) = toggled {
                self.push_console_line(format!("{verb} {}", if on { "ON" } else { "OFF" }));
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower == "kill" {
            if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session)
                && sess.health > 0 && sess.briefing_text.is_none() && sess.match_result.is_none()
            {
                sess.frags = sess.frags.saturating_sub(1);
                sess.health = 0;
                player_loop::begin_player_death(map, sess, &mut self.sfx, &self.game_options, self.cam_yaw, false);
            }
        } else if verb == "give" && lower != "give all" {
            use crate::frontend::map_view::{PickupKind::*, PowerupKind, pickup_spec_for_classname};
            let Some(s) = self.game_session.as_mut().filter(|s| s.health > 0) else {
                self.push_console_line("Requires a living player.");
                return;
            };
            let name = lower[4..].trim();
            let Some((_, item)) = pickup_spec_for_classname(name) else {
                self.push_console_line("Usage: give all|<pickup classname>");
                return;
            };
            match item {
                Health { amount, overheal } => {
                    s.health = s.health.max((s.health + amount).min(if overheal { 200 } else { 100 }));
                }
                Armor { amount, max_armor } => s.armor = (s.armor + amount).min(max_armor),
                Weapon { weapon_idx, ammo_amount: amount } | Ammo { weapon_idx, amount } => {
                    let weapon = matches!(item, Weapon { .. });
                    s.owned_weapons[weapon_idx] |= weapon;
                    let slot = weapon_ammo_slot(weapon_idx);
                    let grant = if weapon && weapon_idx == 8 { s.weapon_rules.sonic_shot_size } else { amount };
                    let cap = crate::frontend::map_view::PickupKind::max_ammo_for_weapon(weapon_idx);
                    s.ammo[slot] = s.ammo[slot].max((s.ammo[slot] + grant).min(cap));
                }
                Powerup(PowerupKind::Fatality) => s.fatality_timer = 20.0,
                Powerup(PowerupKind::Boomer) => s.boomer_timer = 20.0,
                Powerup(PowerupKind::Protector) => {
                    s.protector_timer = 20.0;
                    s.protector_regen_timer = 0.0;
                }
                Powerup(PowerupKind::Pack) | Medipack => s.medipacks = s.medipacks.saturating_add(1),
            }
            s.last_pickup_hud = Some((item.simple_icon_name(), 0.0));
            self.push_console_line(format!("Granted {name}."));
        } else if lower == "give all" {
            if let Some(ref mut sess) = self.game_session {
                if sess.death_cam.is_some() {
                    self.push_console_line("Cannot give items while dead.".to_string());
                    return;
                }
                sess.owned_weapons = [true; 9];
                sess.ammo = [999, 200, 50, 50, 50, 50, 200, 100, 50];
                sess.health = sess.health.max(200);
                sess.armor = sess.armor.max(200);
                sess.medipacks = sess.medipacks.max(1);
                sess.tactical_organ_damage = [0; 4];
                sess.tactical_bleed = [0; 4];
                sess.tactical_bleed_accum = 0.0;
                self.push_console_line("Granted all weapons, ammo, health, and armor.".to_string());
            } else {
                self.push_console_line("Not in a map.".to_string());
            }
        } else if lower == "name" {
            self.push_console_line(format!("\"name\" is \"{}\"", self.player_setup.name));
        } else if lower.starts_with("name ") {
            let new_name = cmd[5..].trim().trim_matches('"');
            if !new_name.is_empty() {
                self.player_setup.name = new_name.to_string();
                self.persist_player_setup();
                self.push_console_line(format!("Player name set to {}", self.player_setup.name));
            }
        } else if let Some(arg) = cmd_arg("fraglimit").or_else(|| cmd_arg("pointsofvictory")) {
            let points = cmd_arg("pointsofvictory").is_some();
            let name = if points { "pointsofvictory" } else { "fraglimit" };
            let point_mode = self.game_session.as_ref().is_some_and(|s|
                s.task_type.eq_ignore_ascii_case("Domination") || s.task_type.eq_ignore_ascii_case("Assault"));
            if points != point_mode {
                self.push_console_line(format!("{name} does not apply to the current mode"));
                return;
            }
            if arg.is_empty() {
                let cur = self.game_session.as_ref().and_then(|s| s.score_limit).unwrap_or(0);
                self.push_console_line(format!("{name} is {cur}"));
            } else if let Ok(v) = arg.parse::<i32>() {
                if let Some(sess) = self.game_session.as_mut() {
                    sess.score_limit = (v > 0).then_some(v);
                }
                self.push_console_line(format!("{name} set to {}", v.max(0)));
            } else {
                self.push_console_line(format!("Usage: {name} <int>"));
            }
        } else if let Some(arg) = cmd_arg("timelimit") {
            if arg.is_empty() {
                let cur = self
                    .game_session
                    .as_ref()
                    .and_then(|s| s.time_limit_secs)
                    .map_or(0.0, |s| s / 60.0);
                self.push_console_line(format!("timelimit is {cur:.1} min"));
            } else if let Ok(v) = arg.parse::<f32>() {
                if let Some(sess) = self.game_session.as_mut() {
                    sess.time_limit_secs = (v.is_finite() && v > 0.0).then_some(v * 60.0);
                }
                self.push_console_line(format!("timelimit set to {} min", v.max(0.0)));
            } else {
                self.push_console_line("Usage: timelimit <minutes>".to_string());
            }
        } else if let Some(arg) = cmd_arg("og_inaccuracy") {
            if arg.is_empty() {
                let cur = self.game_session.as_ref().is_none_or(|s| s.weapon_rules.og_inaccuracy);
                self.push_console_line(format!("og_inaccuracy is {}", u8::from(cur)));
            } else if let Ok(v) = arg.parse::<i32>() {
                let on = v != 0;
                if let Some(sess) = self.game_session.as_mut() {
                    sess.weapon_rules.og_inaccuracy = on;
                }
                self.push_console_line(format!("og_inaccuracy set to {}", u8::from(on)));
            } else {
                self.push_console_line("Usage: og_inaccuracy <0|1>".to_string());
            }
        } else if let Some(arg) = cmd_arg("color").or_else(|| cmd_arg("cl_color")) {
            if arg.is_empty() {
                self.push_console_line(format!("\"{verb}\" is \"{}\"", self.player_setup.color));
            } else if let Ok(mut val) = arg.parse::<i32>() {
                if verb == "color" && !matches!(val, 1 | 2)
                    && self.game_session.as_ref().is_some_and(|s| is_team_game(&s.task_type))
                {
                    val = 1;
                }
                self.apply_player_skin(self.player_setup.model.clone(), val);
                self.push_console_line(format!("{verb} set to {val}"));
            } else {
                self.push_console_line(format!("Usage: {verb} <int>"));
            }
        } else if let Some(arg) = lower.strip_prefix("cl_crosshairetype ") {
            if let Ok(val) = arg.trim().parse::<u8>() {
                self.player_setup.crosshair_type = val.min(12);
                self.persist_player_setup();
                self.push_console_line(format!("cl_crosshairetype set to {}", self.player_setup.crosshair_type));
            } else {
                self.push_console_line("Usage: cl_crosshairetype <0..12>".to_string());
            }
        } else if lower.starts_with("model ") {
            let model = normalize_player_model_name(Some(&cmd.as_bytes()[6..]));
            self.preferred_player_model = model.clone();
            self.player_setup.model = model.clone();
            self.persist_player_setup();
            let model_str = String::from_utf8_lossy(&model).into_owned();
            let tex_dirs = self.active_texture_dirs();
            let layers = self.active_data_layers.clone().or_else(|| {
                find_data_subdir("Maps")
                    .and_then(|p| p.parent().map(Path::to_path_buf))
                    .map(crate::engine::custom_maps::DataLayers::single)
            });
            if let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) {
                sess.player_model = model.clone();
                let team_game = is_team_game(&sess.task_type);
                if let Some(layers) = layers.as_ref() {
                    map.load_local_player_model_with_layers(
                        layers,
                        &model,
                        team_game,
                        team_game.then_some(b"1"),
                        |tex_name| {
                            upload_rgba_texture_from_dirs(
                                &tex_dirs,
                                tex_name,
                                true,
                                TextureUploadOptions {
                                    half_resolution: false,
                                    generate_mipmaps: false,
                                    simple_mipmaps: false,
                                    compressed: false,
                                },
                            )
                            .map(|t| t.id)
                        },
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
            && self.try_set_renderer_cvar(cvar, val_str)
        {
        } else if let Some((cvar, val_str)) = lower.split_once(' ')
            && matches!(cvar, "cg_blood" | "cg_gibs" | "cg_nomarks" | "cg_noshadows" | "cg_nosplash" | "cg_smoketrail" | "cl_autoswitch" | "cl_identitytarget" | "cg_brasstrail")
        {
            if let Ok(v) = val_str.trim().parse::<i32>() {
                let on = v != 0;
                match cvar {
                    "cg_blood" => self.game_options.show_blood = on,
                    "cg_gibs" => self.game_options.gibs = on,
                    "cg_nomarks" => self.game_options.bullet_marks = !on,
                    "cg_noshadows" => self.game_options.show_shadows = !on,
                    "cg_nosplash" => self.game_options.water_splashes = !on,
                    "cg_smoketrail" => self.game_options.smoke_trails = on,
                    "cl_autoswitch" => self.game_options.auto_switch_weapon = on,
                    "cl_identitytarget" => self.game_options.target_id = on,
                    _ => {}
                }
                let _ = self.persist_config();
                self.push_console_line(format!("{cvar} set to {v}"));
            } else {
                self.push_console_line(format!("Usage: {cvar} <0|1>"));
            }
        } else if let Some(arg) = cmd_arg("sv_gametype") {
            if !arg.is_empty() {
                let val = arg.trim_matches('"').to_string();
                self.sv_game_type = val.clone();
                if let Some(map) = self.active_map.as_mut() {
                    map.sv_game_type = val;
                }
            }
            self.push_console_line(format!("\"sv_GameType\" is \"{}\"", self.sv_game_type));
        } else if let Some(arg) = cmd_arg("developer") {
            if !arg.is_empty() {
                let Some(val) = arg.parse::<f32>().ok().filter(|v| v.is_finite()) else {
                    self.push_console_line("Usage: developer <float>".to_string());
                    return;
                };
                self.developer_cvar = val;
                if let Some(map) = self.active_map.as_mut() {
                    map.developer_cvar = val;
                }
            }
            self.push_console_line(format!("\"Developer\" is \"{}\"", self.developer_cvar));
        } else if let Some(arg) = cmd_arg("g_forcerespawn") {
            if !arg.is_empty() {
                let Some(delay) = arg.parse::<f32>().ok().filter(|v| v.is_finite()) else {
                    self.push_console_line("Usage: g_forceRespawn <seconds>".to_string());
                    return;
                };
                self.force_respawn_delay = delay;
            }
            self.push_console_line(format!("g_forceRespawn = {}", self.force_respawn_delay));
        } else if let Some(arg) = cmd_arg("drop") {
            let msg = self.drop_weapon_command((!arg.is_empty()).then_some(arg));
            self.push_console_line(msg);
        } else if lower == "respawn" || lower == "spawn" {
            if self.game_session.as_ref().is_some_and(|s| s.death_cam.is_some()) {
                self.push_console_line("Use attack to respawn after the cooldown.".to_string());
                return;
            }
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
        } else if lower == "cd" {
            self.push_console_line("cd on|off|reset|remap [tracks...]|close|eject|info|play <track>|loop <track>|stop|pause|resume|volume <0-1>");
        } else if matches!(lower.as_str(), "cd on" | "cd off" | "cd eject" | "cd close" | "cd reset") {
            match lower.as_str() {
                "cd on" => self.cd_disabled = false,
                "cd off" => { self.cd_disabled = true; self.music.stop(); }
                "cd eject" => { self.cd_ejected = true; self.music.stop(); }
                "cd close" => self.cd_ejected = false,
                _ => {
                    self.music.stop();
                    self.cd_disabled = false;
                    self.cd_ejected = false;
                    self.cd_remap = std::array::from_fn(|i| i as u8);
                }
            }
        } else if lower == "cd info" {
            let state = if !self.music.enabled || self.cd_disabled { "disabled" }
                else if self.cd_ejected { "ejected" } else if self.music.paused { "paused" }
                else if self.music.current_track.is_none() { "stopped" }
                else if self.music.looping { "looping" } else { "playing" };
            self.push_console_line(format!("CD {state}, track {}, volume {}%",
                self.music.current_track.unwrap_or(0), self.audio_settings.music));
        } else if let Some(args) = cmd_arg("cd remap") {
            if args.is_empty() {
                let mappings: Vec<_> = self.cd_remap.iter().enumerate()
                    .filter(|(i, v)| *i != **v as usize)
                    .map(|(i, v)| format!("{i} -> {v}")).collect();
                self.push_console_line(format!("CD remap: {}", mappings.join(", ")));
            } else {
                let mut next = self.cd_remap;
                for (index, value) in args.split_whitespace().enumerate() {
                    let (Some(slot), Ok(track)) = (next.get_mut(index + 1), value.parse::<u8>()) else {
                        self.push_console_line("Usage: cd remap <up to 99 track numbers>");
                        return;
                    };
                    *slot = track;
                }
                self.cd_remap = next;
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
                Ok(track) if self.cd_remap.get(track as usize).is_some_and(|id|
                    (crate::engine::music::FIRST_TRACK..=crate::engine::music::LAST_TRACK).contains(id)) => {
                    if self.cd_disabled || self.cd_ejected || !self.music.enabled {
                        self.push_console_line("CD unavailable. Check cd info.");
                    } else {
                        self.play_cd_track(track, looping);
                        self.push_console_line(format!("Requested track {:02} (loop={looping}).", self.cd_remap[track as usize]));
                    }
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
                let saved = self.persist_config();
                self.push_console_line(format!("CD volume set to {:.2}.{}", vol,
                    if saved.is_err() { " Could not save audio settings." } else { "" }));
            } else {
                self.push_console_line("Usage: cd volume <0.0-1.0>".to_string());
            }
        } else if lower == "writeconfig" {
            let saved = self.save_render_cvars_to_shine_toml();
            self.push_console_line(match saved {
                Ok(path) => format!("Wrote config to '{}'.", path.display()),
                Err(e) => format!("writeconfig failed: {e}"),
            });
        } else if let Some(val) = self.query_renderer_cvar(&lower) {
            self.push_console_line(format!("\"{lower}\" is \"{val}\""));
        } else {
            if let Some(body) = self.console_program.aliases.get(verb).cloned() {
                if let Err(msg) = self.console_program.prepend(&body) {
                    self.push_console_line(msg);
                }
                return;
            }
            let name = cmd.split_whitespace().next().unwrap_or(cmd);
            self.push_console_line(format!("Command '{name}' does not exist."));
        }
    }


    pub(super) fn play_list_entry(&mut self, index: usize) {
        let Some(path) = self.demo_list.get(index).cloned() else {
            self.push_console_line("No demos queued. Use startdemos first.");
            return;
        };
        self.demo_next = None;
        if self.start_demo(&path) {
            self.demo_next = Some((index + 1) % self.demo_list.len());
        }
    }

    pub(super) fn complete_console_input(&mut self) {
        let matches = console_autocomplete_matches(&self.console_input);
        if matches.is_empty() {
            return;
        }
        let next = match self.console_ac_index {
            Some(i) => (i + 1) % matches.len(),
            None => 0,
        };
        self.console_ac_index = Some(next);
        self.console_ac_dismissed = false;
        self.console_input = format!("{} ", matches[next].0);
        self.console_cursor = self.console_input.len();
    }

    pub(super) fn console_insert_char(&mut self, ch: char) {
        if self.console_input.len() >= 72 {
            return;
        }
        let idx = self.console_cursor.min(self.console_input.len());
        self.console_input.insert(idx, ch);
        self.console_cursor = idx + 1;
        self.console_ac_index = None;
        self.console_ac_dismissed = false;
    }

    pub(super) fn console_backspace(&mut self) {
        let idx = self.console_cursor.min(self.console_input.len());
        if idx > 0 {
            self.console_input.remove(idx - 1);
            self.console_cursor = idx - 1;
        }
        self.console_ac_index = None;
        self.console_ac_dismissed = false;
    }

    pub(super) fn console_delete(&mut self) {
        let idx = self.console_cursor.min(self.console_input.len());
        if idx < self.console_input.len() {
            self.console_input.remove(idx);
        }
        self.console_ac_index = None;
        self.console_ac_dismissed = false;
    }

    pub(super) fn console_move_cursor_left(&mut self) {
        self.console_cursor = self.console_cursor.min(self.console_input.len()).saturating_sub(1);
    }

    pub(super) fn console_move_cursor_right(&mut self) {
        self.console_cursor = (self.console_cursor + 1).min(self.console_input.len());
    }

    pub(super) fn console_move_cursor_home(&mut self) {
        self.console_cursor = 0;
    }

    pub(super) fn console_move_cursor_end(&mut self) {
        self.console_cursor = self.console_input.len();
    }

    fn step_console_autocomplete(&mut self, forward: bool) -> bool {
        let matches = console_autocomplete_matches(&self.console_input);
        let Some(cur) = self.console_ac_index.filter(|_| matches.len() > 1) else {
            return false;
        };
        let next = if forward { (cur + 1).min(matches.len() - 1) } else { cur.saturating_sub(1) };
        self.console_ac_index = Some(next);
        self.console_input = format!("{} ", matches[next].0);
        self.console_cursor = self.console_input.len();
        true
    }

    pub(super) fn console_history_prev(&mut self) {
        if self.step_console_autocomplete(false) || self.console_history.is_empty() {
            return;
        }
        let next_pos = self.console_history_pos.map_or(self.console_history.len() - 1, |p| p.saturating_sub(1));
        self.console_history_pos = Some(next_pos);
        self.console_input = self.console_history[next_pos].clone();
        self.console_cursor = self.console_input.len();
        self.console_ac_index = None;
        self.console_ac_dismissed = false;
    }

    pub(super) fn console_history_next(&mut self) {
        if self.step_console_autocomplete(true) {
            return;
        }
        let Some(pos) = self.console_history_pos else {
            return;
        };
        if pos + 1 < self.console_history.len() {
            let next_pos = pos + 1;
            self.console_history_pos = Some(next_pos);
            self.console_input = self.console_history[next_pos].clone();
        } else {
            self.console_history_pos = None;
            self.console_input.clear();
        }
        self.console_cursor = self.console_input.len();
        self.console_ac_index = None;
        self.console_ac_dismissed = false;
    }

    pub(super) fn console_scroll_up(&mut self, lines: usize) {
        let max_scroll = self.console_lines.len().saturating_sub(1);
        self.console_scroll_offset = (self.console_scroll_offset + lines).min(max_scroll);
    }

    pub(super) fn console_scroll_down(&mut self, lines: usize) {
        self.console_scroll_offset = self.console_scroll_offset.saturating_sub(lines);
    }

    pub(super) unsafe fn draw_console_overlay(&self, w: f32) { unsafe {
        if !self.console_open {
            return;
        }
        draw_solid_rect(0.0, 0.0, w, 240.0, 0.03, 0.05, 0.09, 0.92);
        if let Some(logo) = self.console_logo_tex {
            draw_tinted_textured_rect(logo, 0.0, 0.0, w, 240.0, 0.0, 0.0, 1.0, 1.0, [1.0, 1.0, 1.0, 0.25]);
        }
        draw_solid_rect(0.0, 238.0, w, 2.0, 0.22, 0.42, 0.68, 0.96);
        let font = self.fonts[0].as_ref().or(self.font.as_ref());
        if let Some(font) = font {
            let max_w = (w - 24.0).max(64.0);
            let mut wrapped = Vec::new();
            for line in &self.console_lines {
                let parts = measure_and_wrap_font_text(font, line, max_w);
                if parts.is_empty() {
                    wrapped.push(Vec::new());
                } else {
                    wrapped.extend(parts);
                }
            }
            let max_lines = 10usize;
            let max_scroll = wrapped.len().saturating_sub(max_lines);
            let scroll = self.console_scroll_offset.min(max_scroll);
            let end = wrapped.len().saturating_sub(scroll);
            let start = end.saturating_sub(max_lines);
            for (row, line) in wrapped[start..end].iter().enumerate() {
                draw_bitmap_text(font, line, 12.0, 10.0 + row as f32 * 20.0, 1.0, 1.0);
            }
            if scroll > 0 {
                let ind = format!("^^ +{scroll} ^^");
                let ind_w = measure_bitmap_text_width(font, ind.as_bytes(), 1.0);
                draw_bitmap_text_colored(
                    font,
                    ind.as_bytes(),
                    (w - ind_w - 14.0).max(12.0),
                    214.0,
                    1.0,
                    1.0,
                    [0.95, 0.80, 0.30, 1.0],
                );
            }
            let blink = (self.start_time.elapsed().as_millis() / 333).is_multiple_of(2);
            let label = match self.chat_prompt { Some(true) => "team> ", Some(false) => "say> ", None => "sh> " };
            let prompt = format!("{label}{}", self.console_input);
            draw_bitmap_text(font, prompt.as_bytes(), 12.0, 214.0, 1.0, 1.0);
            if blink {
                let cur = self.console_cursor.min(self.console_input.len());
                let prefix = format!("{label}{}", &self.console_input[..cur]);
                let cx = 12.0 + measure_bitmap_text_width(font, prefix.as_bytes(), 1.0);
                draw_bitmap_text(font, b"_", cx, 218.0, 1.0, 1.0);
            }

            // RenderConsoleAutocompletePopup (0x101459e0) & RenderConsoleOutputLines (0x10146340)
            let matches = if self.console_ac_dismissed {
                Vec::new()
            } else {
                console_autocomplete_matches(&self.console_input)
            };
            if !matches.is_empty() {
                let shown = matches.len().min(8);
                let ac_start = match self.console_ac_index {
                    Some(sel) if sel >= shown => (sel + 1 - shown).min(matches.len() - shown),
                    _ => 0,
                };
                let window = &matches[ac_start..ac_start + shown];
                let pop_w = window
                    .iter()
                    .map(|(n, _)| measure_bitmap_text_width(font, n.as_bytes(), 1.0))
                    .fold(120.0f32, f32::max)
                    + 20.0;
                let pop_h = shown as f32 * 18.0 + 8.0;
                draw_solid_rect(12.0, 242.0, pop_w, pop_h, 0.03, 0.05, 0.09, 0.94);
                for (row, &(name, kind)) in window.iter().enumerate() {
                    let ry = 246.0 + row as f32 * 18.0;
                    if self.console_ac_index == Some(ac_start + row) {
                        draw_solid_rect(14.0, ry - 1.0, pop_w - 4.0, 17.0, 0.5, 0.0, 0.0, 1.0);
                    }
                    draw_bitmap_text_colored(font, name.as_bytes(), 20.0, ry, 1.0, 1.0, kind.color());
                }
            }
        }
    }}

}
