mod dispatch;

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
    pub(super) fn list_map_directory(&mut self) {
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

    pub(super) fn try_set_renderer_cvar(&mut self, cvar: &str, val_str: &str) -> bool {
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
            #[cfg(test)]
            let now_sec = demo_capture::HUD_TIME.get().unwrap_or(now_sec);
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

    pub(super) fn queue_console_text(&mut self, cmd: &str, loop_state: &mut MainLoopState, engine_state: &mut EngineFrameState) {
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
