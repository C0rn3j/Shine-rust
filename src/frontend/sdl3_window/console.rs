mod cvars;
mod dispatch;

use std::path::{Path, PathBuf};

use crate::engine::runtime::{EngineFrameState, MainLoopState};

use super::gl_textures::*;
use super::session::*;
use super::settings::*;
use super::*;

const SCRIPT_LIMIT: usize = 64 * 1024;
const CONSOLE_INPUT_MAX_LEN: usize = 256;

/// Sanitizes clipboard text into a single console command line: trims outer
/// newlines, converts tabs to spaces, keeps printable ASCII, and joins
/// multiple non-empty lines with `"; "`.
pub(super) fn sanitize_console_paste(text: &str) -> String {
    let trimmed = text.trim_matches(['\r', '\n']);
    let mut parts = Vec::new();
    for line in trimmed.lines() {
        let mut clean = String::new();
        for ch in line.chars() {
            let mapped = if ch == '\t' { ' ' } else { ch };
            if (' '..='~').contains(&mapped) {
                clean.push(mapped);
            }
        }
        if !clean.is_empty() {
            parts.push(clean);
        }
    }
    parts.join("; ")
}

/// Inserts sanitized clipboard text at `cursor` up to [`CONSOLE_INPUT_MAX_LEN`].
pub(super) fn console_paste_into(input: &mut String, cursor: &mut usize, text: &str) -> usize {
    let clean = sanitize_console_paste(text);
    if clean.is_empty() {
        return 0;
    }
    let idx = (*cursor).min(input.len());
    let remaining = CONSOLE_INPUT_MAX_LEN.saturating_sub(input.len());
    let take = clean.len().min(remaining);
    if take == 0 {
        return 0;
    }
    input.insert_str(idx, &clean[..take]);
    *cursor = idx + take;
    take
}

/// Picks the clipboard text source for console copy: current input unless
/// `prefer_output` is set or input is empty, falling back to the last
/// non-empty output line.
pub(super) fn console_copy_source(
    input: &str,
    lines: &[Vec<u8>],
    prefer_output: bool,
) -> Option<String> {
    if !prefer_output && !input.is_empty() {
        return Some(input.to_string());
    }
    lines.iter().rev().find_map(|line| {
        let trimmed = line.trim_ascii_end();
        (!trimmed.is_empty()).then(|| String::from_utf8_lossy(trimmed).into_owned())
    })
}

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
    ("bodyque_time", ConsoleItemKind::ClientCvar),
    ("botcommand", ConsoleItemKind::Command),
    ("capturelimit", ConsoleItemKind::ClientCvar),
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
    ("cg_blood", ConsoleItemKind::ArchiveCvar),
    ("cg_brasstrail", ConsoleItemKind::ArchiveCvar),
    ("cg_cartridgecasetime", ConsoleItemKind::ArchiveCvar),
    ("cg_gibs", ConsoleItemKind::ArchiveCvar),
    ("cg_iconitems", ConsoleItemKind::ArchiveCvar),
    ("cg_marktime", ConsoleItemKind::ClientCvar),
    ("cg_nofootsteps", ConsoleItemKind::ClientCvar),
    ("cg_nomarks", ConsoleItemKind::ArchiveCvar),
    ("cg_noshadows", ConsoleItemKind::ArchiveCvar),
    ("cg_nosound", ConsoleItemKind::ClientCvar),
    ("cg_nosplash", ConsoleItemKind::ArchiveCvar),
    ("cg_nostepsounds", ConsoleItemKind::ClientCvar),
    ("cg_showevents", ConsoleItemKind::ClientCvar),
    ("cg_showinfo", ConsoleItemKind::ClientCvar),
    ("cg_smoketrail", ConsoleItemKind::ArchiveCvar),
    ("cl_alwaysrun", ConsoleItemKind::ArchiveCvar),
    ("cl_anglespeedkey", ConsoleItemKind::ClientCvar),
    ("cl_autoswitch", ConsoleItemKind::ArchiveCvar),
    ("cl_backspeed", ConsoleItemKind::ClientCvar),
    ("cl_color", ConsoleItemKind::ArchiveCvar),
    ("cl_console", ConsoleItemKind::ClientCvar),
    ("cl_crosshairesize", ConsoleItemKind::ClientCvar),
    ("cl_crosshairetype", ConsoleItemKind::ArchiveCvar),
    ("cl_forwardspeed", ConsoleItemKind::ClientCvar),
    ("cl_identitytarget", ConsoleItemKind::ArchiveCvar),
    ("cl_menu", ConsoleItemKind::ClientCvar),
    ("cl_model", ConsoleItemKind::ArchiveCvar),
    ("cl_movespeedkey", ConsoleItemKind::ClientCvar),
    ("cl_name", ConsoleItemKind::ArchiveCvar),
    ("cl_pitchspeed", ConsoleItemKind::ClientCvar),
    ("cl_sidespeed", ConsoleItemKind::ClientCvar),
    ("cl_timenudge", ConsoleItemKind::ClientCvar),
    ("cl_timeout", ConsoleItemKind::ClientCvar),
    ("cl_upspeed", ConsoleItemKind::ClientCvar),
    ("cl_yawspeed", ConsoleItemKind::ClientCvar),
    ("color", ConsoleItemKind::Command),
    ("con_enable", ConsoleItemKind::ClientCvar),
    ("con_predict", ConsoleItemKind::ClientCvar),
    ("con_screenstatfont", ConsoleItemKind::ClientCvar),
    ("demos", ConsoleItemKind::Command),
    ("developer", ConsoleItemKind::ClientCvar),
    ("dir", ConsoleItemKind::Command),
    ("disconnect", ConsoleItemKind::Command),
    ("echo", ConsoleItemKind::Command),
    ("exec", ConsoleItemKind::Command),
    ("exit", ConsoleItemKind::Command),
    ("filtertime", ConsoleItemKind::ClientCvar),
    ("fly", ConsoleItemKind::Command),
    ("fov", ConsoleItemKind::ArchiveCvar),
    ("fraglimit", ConsoleItemKind::ClientCvar),
    ("g_allowpowerups", ConsoleItemKind::ClientCvar),
    ("g_dropableitems", ConsoleItemKind::ClientCvar),
    ("g_fallingdamage", ConsoleItemKind::ClientCvar),
    ("g_forcerespawn", ConsoleItemKind::ClientCvar),
    ("g_friendlyfire", ConsoleItemKind::ClientCvar),
    ("g_samemap", ConsoleItemKind::ClientCvar),
    ("g_weaponsstay", ConsoleItemKind::ClientCvar),
    ("give", ConsoleItemKind::Command),
    ("gl_bumpmode", ConsoleItemKind::ClientCvar),
    ("gl_bumpshadowing", ConsoleItemKind::ClientCvar),
    ("gl_clear", ConsoleItemKind::ClientCvar),
    ("gl_ext_swapcontrol", ConsoleItemKind::ClientCvar),
    ("gl_ext_texture_filter_anisotropic", ConsoleItemKind::ClientCvar),
    ("gl_finish", ConsoleItemKind::ClientCvar),
    ("gl_ignore_errors", ConsoleItemKind::ClientCvar),
    ("gl_log", ConsoleItemKind::ClientCvar),
    ("gl_maxtexturesize", ConsoleItemKind::ClientCvar),
    ("gl_nohwfog", ConsoleItemKind::ClientCvar),
    ("gl_offsetfactor", ConsoleItemKind::ClientCvar),
    ("gl_offsetunits", ConsoleItemKind::ClientCvar),
    ("gl_swapinterval", ConsoleItemKind::ClientCvar),
    ("gl_texturefilter", ConsoleItemKind::ClientCvar),
    ("getscore", ConsoleItemKind::Command),
    ("god", ConsoleItemKind::Command),
    ("help", ConsoleItemKind::Command),
    ("hostname", ConsoleItemKind::ClientCvar),
    ("in_initmouse", ConsoleItemKind::ClientCvar),
    ("intro_played", ConsoleItemKind::ClientCvar),
    ("isbinded", ConsoleItemKind::Command),
    ("kill", ConsoleItemKind::Command),
    ("lev", ConsoleItemKind::Command),
    ("load", ConsoleItemKind::Command),
    ("loadgame", ConsoleItemKind::Command),
    ("m_filter", ConsoleItemKind::ClientCvar),
    ("map", ConsoleItemKind::Command),
    ("map_noareas", ConsoleItemKind::ClientCvar),
    ("maps", ConsoleItemKind::Command),
    ("mapsloop", ConsoleItemKind::Command),
    ("maxfps", ConsoleItemKind::ClientCvar),
    ("message", ConsoleItemKind::Command),
    ("model", ConsoleItemKind::ArchiveCvar),
    ("name", ConsoleItemKind::ArchiveCvar),
    ("nextmap", ConsoleItemKind::Command),
    ("noclip", ConsoleItemKind::Command),
    ("noexit", ConsoleItemKind::ClientCvar),
    ("notarget", ConsoleItemKind::Command),
    ("og_inaccuracy", ConsoleItemKind::ClientCvar),
    ("parsecommandline", ConsoleItemKind::Command),
    ("path", ConsoleItemKind::Command),
    ("pausable", ConsoleItemKind::ClientCvar),
    ("pause", ConsoleItemKind::Command),
    ("ping", ConsoleItemKind::Command),
    ("playdemo", ConsoleItemKind::Command),
    ("playintro", ConsoleItemKind::Command),
    ("pointsofvictory", ConsoleItemKind::ClientCvar),
    ("quit", ConsoleItemKind::Command),
    ("record", ConsoleItemKind::Command),
    ("restart", ConsoleItemKind::Command),
    ("r_ambientlightscale", ConsoleItemKind::ClientCvar),
    ("r_bordertexture", ConsoleItemKind::ClientCvar),
    ("r_compresstextures", ConsoleItemKind::ClientCvar),
    ("r_coronafade", ConsoleItemKind::ClientCvar),
    ("r_coronas", ConsoleItemKind::ClientCvar),
    ("r_curvelodbias", ConsoleItemKind::ClientCvar),
    ("r_curves", ConsoleItemKind::ClientCvar),
    ("r_curvesubdivisions", ConsoleItemKind::ClientCvar),
    ("r_custom_offs_viewmodel", ConsoleItemKind::ClientCvar),
    ("r_detaildefault", ConsoleItemKind::ClientCvar),
    ("r_detaildistance", ConsoleItemKind::ClientCvar),
    ("r_detailnums", ConsoleItemKind::ClientCvar),
    ("r_detailscale", ConsoleItemKind::ClientCvar),
    ("r_detailtextures", ConsoleItemKind::ClientCvar),
    ("r_directlightscale", ConsoleItemKind::ClientCvar),
    ("r_drawobjects", ConsoleItemKind::ClientCvar),
    ("r_drawworld", ConsoleItemKind::ClientCvar),
    ("r_dynamiclights", ConsoleItemKind::ClientCvar),
    ("r_faceplanecull", ConsoleItemKind::ClientCvar),
    ("r_fognotess", ConsoleItemKind::ClientCvar),
    ("r_fullbright", ConsoleItemKind::ClientCvar),
    ("r_hand", ConsoleItemKind::ClientCvar),
    ("r_hwlights", ConsoleItemKind::ClientCvar),
    ("r_intensity", ConsoleItemKind::ClientCvar),
    ("r_lightmap", ConsoleItemKind::ClientCvar),
    ("r_lockpvs", ConsoleItemKind::ClientCvar),
    ("r_logusedtextures", ConsoleItemKind::ClientCvar),
    ("r_mapoverbrightbits", ConsoleItemKind::ClientCvar),
    ("r_meshmodellodbias", ConsoleItemKind::ClientCvar),
    ("r_motmodellodbias", ConsoleItemKind::ClientCvar),
    ("r_motmodelnodeform", ConsoleItemKind::ClientCvar),
    ("r_nobindtextures", ConsoleItemKind::ClientCvar),
    ("r_nocull", ConsoleItemKind::ClientCvar),
    ("r_nodraw", ConsoleItemKind::ClientCvar),
    ("r_nofog", ConsoleItemKind::ClientCvar),
    ("r_nolightcalc", ConsoleItemKind::ClientCvar),
    ("r_nolightstyles", ConsoleItemKind::ClientCvar),
    ("r_nolightstylesflare", ConsoleItemKind::ClientCvar),
    ("r_nomeshmodel", ConsoleItemKind::ClientCvar),
    ("r_nomotmodel", ConsoleItemKind::ClientCvar),
    ("r_noparticles", ConsoleItemKind::ClientCvar),
    ("r_noportals", ConsoleItemKind::ClientCvar),
    ("r_normalslength", ConsoleItemKind::ClientCvar),
    ("r_novis", ConsoleItemKind::ClientCvar),
    ("r_overbrightbits", ConsoleItemKind::ClientCvar),
    ("r_portalsrecursive", ConsoleItemKind::ArchiveCvar),
    ("r_shadows", ConsoleItemKind::ClientCvar),
    ("r_shininess", ConsoleItemKind::ClientCvar),
    ("r_showlightinfo", ConsoleItemKind::ClientCvar),
    ("r_showlines", ConsoleItemKind::ClientCvar),
    ("r_shownormals", ConsoleItemKind::ClientCvar),
    ("r_simplemipmaps", ConsoleItemKind::ClientCvar),
    ("r_skyalways", ConsoleItemKind::ClientCvar),
    ("r_skycolor", ConsoleItemKind::ClientCvar),
    ("r_skycull", ConsoleItemKind::ClientCvar),
    ("r_skyflat", ConsoleItemKind::ClientCvar),
    ("r_skyquality", ConsoleItemKind::ClientCvar),
    ("r_skyrendtype", ConsoleItemKind::ClientCvar),
    ("r_smoothdlights", ConsoleItemKind::ClientCvar),
    ("r_sunflares", ConsoleItemKind::ClientCvar),
    ("r_terrains", ConsoleItemKind::ClientCvar),
    ("r_texprocedures", ConsoleItemKind::ClientCvar),
    ("r_texresolution", ConsoleItemKind::ClientCvar),
    ("r_texture_filter_anisotropic", ConsoleItemKind::ClientCvar),
    ("r_trees", ConsoleItemKind::ClientCvar),
    ("r_twopartfog", ConsoleItemKind::ClientCvar),
    ("r_usebumpmap", ConsoleItemKind::ClientCvar),
    ("r_vertexlight", ConsoleItemKind::ClientCvar),
    ("r_wavescale", ConsoleItemKind::ClientCvar),
    ("r_zfar", ConsoleItemKind::ClientCvar),
    ("r_znear", ConsoleItemKind::ClientCvar),
    ("s_cdvolume", ConsoleItemKind::ClientCvar),
    ("s_musvolume", ConsoleItemKind::ClientCvar),
    ("s_nomusic", ConsoleItemKind::ClientCvar),
    ("s_nosound", ConsoleItemKind::ClientCvar),
    ("s_sfxvolume", ConsoleItemKind::ClientCvar),
    ("save", ConsoleItemKind::Command),
    ("savegame", ConsoleItemKind::Command),
    ("say", ConsoleItemKind::Command),
    ("say_team", ConsoleItemKind::Command),
    ("score", ConsoleItemKind::Command),
    ("scr_centertime", ConsoleItemKind::ClientCvar),
    ("scr_drawfps", ConsoleItemKind::ArchiveCvar),
    ("scr_drawinterface", ConsoleItemKind::ClientCvar),
    ("scr_graphframetime", ConsoleItemKind::ClientCvar),
    ("scr_graphvelocity", ConsoleItemKind::ClientCvar),
    ("scr_printrenderstatus", ConsoleItemKind::ClientCvar),
    ("scr_printspeed", ConsoleItemKind::ClientCvar),
    ("scr_showpause", ConsoleItemKind::ClientCvar),
    ("screenshot", ConsoleItemKind::Command),
    ("showactivate", ConsoleItemKind::ClientCvar),
    ("sizedown", ConsoleItemKind::Command),
    ("sizeup", ConsoleItemKind::Command),
    ("skill", ConsoleItemKind::ClientCvar),
    ("startdemos", ConsoleItemKind::Command),
    ("stop", ConsoleItemKind::Command),
    ("stopdemo", ConsoleItemKind::Command),
    ("sv_ambient_volume", ConsoleItemKind::ClientCvar),
    ("sv_dompoints", ConsoleItemKind::ClientCvar),
    ("sv_domstat", ConsoleItemKind::ClientCvar),
    ("sv_gametype", ConsoleItemKind::ClientCvar),
    ("sv_gravity", ConsoleItemKind::ClientCvar),
    ("sv_rulemodgame", ConsoleItemKind::ClientCvar),
    ("sv_ruleprofile", ConsoleItemKind::ClientCvar),
    ("sv_ruletask", ConsoleItemKind::ClientCvar),
    ("sv_ruletasknum", ConsoleItemKind::ClientCvar),
    ("sv_scoreblue", ConsoleItemKind::ClientCvar),
    ("sv_scorered", ConsoleItemKind::ClientCvar),
    ("sv_weaponstay", ConsoleItemKind::ClientCvar),
    ("taunt", ConsoleItemKind::Command),
    ("teammessage", ConsoleItemKind::Command),
    ("teamplay", ConsoleItemKind::ClientCvar),
    ("tell", ConsoleItemKind::Command),
    ("temp1", ConsoleItemKind::ClientCvar),
    ("timedemo", ConsoleItemKind::Command),
    ("timelimit", ConsoleItemKind::ClientCvar),
    ("togglemenu", ConsoleItemKind::Command),
    ("unbind", ConsoleItemKind::Command),
    ("v_bobpitch", ConsoleItemKind::ClientCvar),
    ("v_bobroll", ConsoleItemKind::ClientCvar),
    ("v_bobup", ConsoleItemKind::ClientCvar),
    ("v_drawgun", ConsoleItemKind::ArchiveCvar),
    ("v_fov", ConsoleItemKind::ClientCvar),
    ("v_gun_x", ConsoleItemKind::ClientCvar),
    ("v_gun_y", ConsoleItemKind::ClientCvar),
    ("v_gun_z", ConsoleItemKind::ClientCvar),
    ("v_mviewkolbasa_a_deccel", ConsoleItemKind::ClientCvar),
    ("v_mviewkolbasa_aconst_deccel", ConsoleItemKind::ClientCvar),
    ("v_mviewkolbasa_aphases_accel", ConsoleItemKind::ClientCvar),
    ("v_mviewkolbasa_avel_accel", ConsoleItemKind::ClientCvar),
    ("v_runpitch", ConsoleItemKind::ClientCvar),
    ("v_runroll", ConsoleItemKind::ClientCvar),
    ("v_thirdperson", ConsoleItemKind::ClientCvar),
    ("v_thirdpersonangle", ConsoleItemKind::ClientCvar),
    ("v_thirdpersonrange", ConsoleItemKind::ClientCvar),
    ("v_zoomfov", ConsoleItemKind::ClientCvar),
    ("vid_fullscreen", ConsoleItemKind::ClientCvar),
    ("vid_gamma", ConsoleItemKind::ClientCvar),
    ("vid_height", ConsoleItemKind::ClientCvar),
    ("vid_width", ConsoleItemKind::ClientCvar),
    ("vid_xpos", ConsoleItemKind::ClientCvar),
    ("vid_ypos", ConsoleItemKind::ClientCvar),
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
        .chain(
            crate::frontend::map_view::DOOR_SOUND_CVAR_NAMES
                .iter()
                .filter(|name| name.starts_with(&lower))
                .map(|&name| (name, ConsoleItemKind::ClientCvar)),
        )
        .chain(
            crate::frontend::map_view::ITEM_RESPAWN_CVAR_NAMES
                .iter()
                .filter(|name| name.starts_with(&lower))
                .map(|&name| (name, ConsoleItemKind::ClientCvar)),
        )
        .chain(
            crate::frontend::map_view::MOVEMENT_CVAR_NAMES
                .iter()
                .filter(|name| name.starts_with(&lower))
                .map(|&name| (name, ConsoleItemKind::ClientCvar)),
        )
        .chain(
            crate::frontend::map_view::WEAPON_RULE_CVAR_NAMES
                .iter()
                .filter(|name| name.starts_with(&lower))
                .map(|&name| (name, ConsoleItemKind::ClientCvar)),
        )
        .collect()
}

/// Formats a console variable query line matching OG `ConsoleVariableHandleCommand` (`0x101262c0`).
pub(super) fn format_cvar_query(name: &str, value: impl std::fmt::Display, default: &str) -> String {
    format!("\"{name}\" is \"{value}\" default is \"{default}\"")
}

type BoolRenderCvar = (
    &'static str,
    &'static str,
    &'static str,
    fn(&Sdl3Window) -> bool,
    fn(&mut Sdl3Window) -> &mut bool,
);

pub(super) const BOOL_RENDER_CVARS: &[BoolRenderCvar] = &[
    ("r_nodraw", "NoDraw", "0", |s| s.no_draw, |s| &mut s.no_draw),
    ("r_drawworld", "DrawWorld", "1", |s| s.draw_world, |s| &mut s.draw_world),
    ("r_nocull", "NoCull", "0", |s| s.no_cull, |s| &mut s.no_cull),
    ("r_lockpvs", "LockPVS", "0", |s| s.lock_pvs, |s| &mut s.lock_pvs),
    ("r_showlines", "ShowLines", "0", |s| s.show_lines, |s| &mut s.show_lines),
    ("r_shownormals", "ShowNormals", "0", |s| s.show_normals, |s| &mut s.show_normals),
    ("r_fullbright", "FullBright", "0", |s| s.full_bright, |s| &mut s.full_bright),
    ("r_nobindtextures", "NoBindTextures", "0", |s| s.no_bind_textures, |s| &mut s.no_bind_textures),
    ("r_nomeshmodel", "NoMeshModel", "0", |s| s.no_mesh_model, |s| &mut s.no_mesh_model),
    ("r_portalsrecursive", "PortalsRecursive", "0", |s| s.portals_recursive, |s| &mut s.portals_recursive),
    ("r_twopartfog", "TwoPartFog", "0", |s| s.two_part_fog, |s| &mut s.two_part_fog),
    ("r_nolightstylesflare", "NoLightStylesFlare", "0", |s| s.no_light_styles_flare, |s| &mut s.no_light_styles_flare),
    ("r_smoothdlights", "SmoothDlights", "0", |s| s.smooth_dlights, |s| &mut s.smooth_dlights),
    ("r_skyalways", "SkyAlways", "0", |s| s.sky_always, |s| &mut s.sky_always),
];

/// OG `ShineEng.dll` savegame-persisted (`CVAR_SAVEGAME = 0x1000` and `CServer.sve` header)
/// cvars not directly backed by a dedicated `Sdl3Window` field.
pub(super) const OG_SAVEGAME_CVARS: &[(&str, &str)] = &[
    ("sv_RuleProfile", "Custom"),
    ("sv_RuleTask", "None"),
    ("sv_RuleTaskNum", "0"),
    ("sv_ScoreBlue", "0"),
    ("sv_ScoreRed", "0"),
    ("sv_DomStat", "0"),
    ("sv_DomPoints", "0"),
    ("g_allowPowerups", "1"),
    ("g_dropableItems", "1"),
    ("g_fallingDamage", "1"),
    ("g_friendlyFire", "1"),
    ("g_sameMap", "0"),
    ("g_weaponsStay", "0"),
    ("map_noareas", "0"),
    ("scr_showpause", "1"),
    ("scr_drawinterface", "1"),
    ("cg_NoStepSounds", "0"),
    ("cg_ShowInfo", "0"),
    ("v_ThirdPerson", "0"),
    ("v_ThirdPersonAngle", "0"),
    ("v_ThirdPersonRange", "50"),
    ("v_mViewKolbasa_aphases_accel", "0.7"),
    ("v_mViewKolbasa_avel_accel", "4.0"),
    ("v_mViewKolbasa_aconst_deccel", "0.0002"),
    ("v_mViewKolbasa_a_deccel", "4.95"),
    ("v_RunPitch", "0.002"),
    ("v_RunRoll", "0.005"),
    ("v_BobPitch", "0.002"),
    ("v_BobRoll", "0.002"),
    ("v_BobUp", "0.005"),
    ("v_Gun_X", "0"),
    ("v_Gun_Y", "0"),
    ("v_Gun_Z", "0"),
    ("cl_upspeed", "80"),
    ("cl_forwardspeed", "80"),
    ("cl_backspeed", "80"),
    ("cl_sidespeed", "100"),
    ("cl_movespeedkey", "2.0"),
    ("cl_yawspeed", "140"),
    ("cl_pitchspeed", "150"),
    ("cl_anglespeedkey", "1.5"),
    ("cl_Menu", "0"),
    ("cl_Console", "0"),
    ("cl_TimeNudge", "0"),
    ("cl_TimeOut", "180"),
    ("cl_CrosshaireSize", "0"),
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
        if let Some(&(_, key, default, get, _)) = BOOL_RENDER_CVARS.iter().find(|&&(c, _, _, _, _)| c == name) {
            let canonical = format!("r_{key}");
            return Some(format_cvar_query(&canonical, i32::from(get(self)), default));
        }
        let (canonical, val, default) = match name {
            "r_ambientlightscale" => ("r_AmbientLightScale", format!("{:.3}", self.ambient_light_scale), "0.5"),
            "r_directlightscale" => ("r_DirectLightScale", format!("{:.3}", self.direct_light_scale), "1"),
            "r_wavescale" => ("r_WaveScale", format!("{:.3}", self.wave_scale), "1"),
            "r_znear" => ("r_ZNear", format!("{:.3}", self.z_near), "4"),
            "r_zfar" => ("r_ZFar", format!("{:.1}", self.z_far), "8192"),
            "r_coronafade" => ("r_CoronaFade", format!("{:.3}", self.corona_fade), "8"),
            "r_meshmodellodbias" => ("r_MeshModelLodBias", format!("{:.1}", self.mesh_model_lod_bias), "250"),
            "r_detaildistance" => ("r_DetailDistance", format!("{:.1}", self.detail_distance), "200"),
            "r_detailscale" => ("r_DetailScale", format!("{:.3}", self.detail_scale), "8"),
            _ => return None,
        };
        Some(format_cvar_query(canonical, val, default))
    }

    pub(super) fn try_set_renderer_cvar(&mut self, cvar: &str, val_str: &str) -> bool {
        let trimmed = val_str.trim();
        if let Some(&(_, _, _, _, get_mut)) = BOOL_RENDER_CVARS.iter().find(|&&(c, _, _, _, _)| c == cvar) {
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

    pub(super) fn try_handle_savegame_cvar(&mut self, cmd: &str) -> Option<String> {
        let trimmed = cmd.trim();
        let (name, arg) = match trimmed.split_once(char::is_whitespace) {
            Some((n, rest)) => (n, Some(rest.trim().trim_matches('"'))),
            None => (trimmed, None),
        };
        if let Some(&(canonical, default)) = OG_SAVEGAME_CVARS
            .iter()
            .find(|&&(n, _)| n.eq_ignore_ascii_case(name))
        {
            let key = canonical.to_ascii_lowercase();
            if key == "v_thirdperson" {
                if let Some(val) = arg.filter(|v| !v.is_empty()) {
                    if let Ok(parsed) = val.parse::<i32>() {
                        let on = parsed != 0;
                        let normalized = i32::from(on).to_string();
                        self.cvar_store.insert(key, normalized.clone());
                        if let Some(sess) = self.game_session.as_mut() {
                            sess.presentation.third_person = on;
                        }
                        return Some(format!("\"{canonical}\" is \"{normalized}\""));
                    }
                    return Some("Usage: v_ThirdPerson <0|1>".to_string());
                }
                let cur = self
                    .game_session
                    .as_ref()
                    .map(|sess| if sess.presentation.third_person { "1" } else { "0" })
                    .or_else(|| self.cvar_store.get(&key).map(String::as_str))
                    .unwrap_or(default);
                return Some(format_cvar_query(canonical, cur, default));
            }
            if let Some(val) = arg.filter(|v| !v.is_empty()) {
                self.cvar_store.insert(key.clone(), val.to_string());
                return Some(format!("\"{canonical}\" is \"{val}\""));
            }
            let cur = self
                .cvar_store
                .get(&key)
                .map(String::as_str)
                .unwrap_or(default);
            return Some(format_cvar_query(canonical, cur, default));
        }
        if arg.is_some() {
            return None;
        }
        let lower = name.to_ascii_lowercase();
        let b = |v: bool| i32::from(v).to_string();
        let (canonical, val, default) = match lower.as_str() {
            "cg_blood" => ("cg_Blood", b(self.game_options.show_blood), "1"),
            "cg_brasstrail" => ("cg_BrassTrail", b(self.brass_trail), "1"),
            "cg_gibs" => ("cg_Gibs", b(self.game_options.gibs), "1"),
            "cg_iconitems" => ("cg_IconItems", b(self.game_options.simple_items), "0"),
            "cg_nomarks" => ("cg_NoMarks", b(!self.game_options.bullet_marks), "0"),
            "cg_noshadows" => ("cg_NoShadows", b(!self.game_options.show_shadows), "0"),
            "cg_nosplash" => ("cg_NoSplash", b(!self.game_options.water_splashes), "0"),
            "cg_smoketrail" => ("cg_SmokeTrail", b(self.game_options.smoke_trails), "1"),
            "cl_alwaysrun" => ("cl_alwaysrun", b(self.game_options.always_run), "0"),
            "cl_autoswitch" => ("cl_AutoSwitch", b(self.game_options.auto_switch_weapon), "0"),
            "cl_identitytarget" => ("cl_IdentityTarget", b(self.game_options.target_id), "1"),
            "fov" => ("fov", self.display_settings.fov.to_string(), "90"),
            "scr_centertime" => ("scr_centertime", self.scr_centertime.to_string(), "3.5"),
            "scr_drawfps" => ("scr_drawfps", b(self.game_options.show_fps), "0"),
            "scr_graphframetime" => ("scr_GraphFrameTime", b(self.scr_graph_frametime), "0"),
            "scr_graphvelocity" => ("scr_GraphVelocity", b(self.scr_graph_velocity), "0"),
            "scr_printspeed" => ("scr_printspeed", b(self.scr_printspeed), "0"),
            "v_drawgun" => ("v_DrawGun", b(self.game_options.show_weapon), "1"),
            "v_fov" => ("v_fov", self.display_settings.fov.to_string(), "90"),
            _ => return None,
        };
        Some(format_cvar_query(canonical, val, default))
    }

    fn apply_savegame_cvar(&mut self, name: &str, val: &str) {
        let lower = name.to_ascii_lowercase();
        let as_bool = || val.parse::<i32>().ok().map(|v| v != 0);
        match lower.as_str() {
            "fov" | "v_fov" => {
                if let Ok(v) = val.parse::<f32>()
                    && v.is_finite()
                    && (FOV_MIN as f32..=FOV_MAX as f32).contains(&v)
                {
                    self.display_settings.fov = v.round() as i32;
                }
            }
            "viewsize" => {
                if let Ok(v) = val.parse::<i32>() {
                    self.view_size = v.clamp(30, 100);
                }
            }
            "scr_drawfps" => {
                if let Some(on) = as_bool() {
                    self.game_options.show_fps = on;
                }
            }
            "cg_brasstrail" => {
                if let Some(on) = as_bool() {
                    self.brass_trail = on;
                }
            }
            "cg_cartridgecasetime" => {
                if let Ok(v) = val.parse::<f32>() && v.is_finite() && v >= 0.0 {
                    self.cartridge_case_time = v;
                    self.game_options.shell_ejection = v > 0.0;
                }
            }
            "cg_iconitems" => { if let Some(on) = as_bool() { self.game_options.simple_items = on; } }
            "cg_noshadows" => { if let Some(on) = as_bool() { self.game_options.show_shadows = !on; } }
            "cg_nosplash" => { if let Some(on) = as_bool() { self.game_options.water_splashes = !on; } }
            "cg_smoketrail" => { if let Some(on) = as_bool() { self.game_options.smoke_trails = on; } }
            "cl_alwaysrun" => { if let Some(on) = as_bool() { self.game_options.always_run = on; } }
            "cl_autoswitch" => { if let Some(on) = as_bool() { self.game_options.auto_switch_weapon = on; } }
            "cl_color" => { if let Ok(v) = val.parse::<i32>() { self.player_setup.color = v; } }
            "cl_crosshairetype" => {
                if let Ok(v) = val.parse::<u8>() && (0..=12).contains(&v) {
                    self.player_setup.crosshair_type = v;
                }
            }
            "cl_identitytarget" => { if let Some(on) = as_bool() { self.game_options.target_id = on; } }
            "cl_model" if !val.trim().is_empty() => {
                self.player_setup.model = normalize_player_model_name(Some(val.trim().as_bytes()));
                self.preferred_player_model = self.player_setup.model.clone();
            }
            "cl_name" if !val.trim().is_empty() => {
                self.player_setup.name = val.trim().to_string();
            }
            "g_forcerespawn" => {
                if let Ok(v) = val.parse::<f32>() && v.is_finite() {
                    self.force_respawn_delay = v;
                }
            }
            "v_drawgun" => { if let Some(on) = as_bool() { self.game_options.show_weapon = on; } }
            "v_zoomfov" => {
                if let Ok(v) = val.parse::<f32>() && v.is_finite() {
                    self.zoom_fov = v.clamp(1.0, 160.0);
                }
            }
            _ => {
                let line = format!("{name} {val}");
                let _ = self.try_handle_savegame_cvar(&line);
            }
        }
    }

    /// Collects all OG `CVAR_SAVEGAME` (`0x1000`) cvars for `CServer.sve`.
    pub(super) fn savegame_cvar_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = Vec::with_capacity(OG_SAVEGAME_CVARS.len() + 23);
        let b = |v: bool| i32::from(v).to_string();
        for (name, val) in [
            ("fov", self.display_settings.fov.to_string()),
            ("viewsize", self.view_size.to_string()),
            ("scr_drawfps", b(self.game_options.show_fps)),
            ("cg_BrassTrail", b(self.brass_trail)),
            ("cg_cartridgeCaseTime", self.cartridge_case_time.to_string()),
            ("cg_IconItems", b(self.game_options.simple_items)),
            ("cg_NoShadows", b(!self.game_options.show_shadows)),
            ("cg_NoSplash", b(!self.game_options.water_splashes)),
            ("cg_SmokeTrail", b(self.game_options.smoke_trails)),
            ("cl_alwaysrun", b(self.game_options.always_run)),
            ("cl_AutoSwitch", b(self.game_options.auto_switch_weapon)),
            ("cl_Color", self.player_setup.color.to_string()),
            ("cl_CrosshaireType", self.player_setup.crosshair_type.to_string()),
            ("cl_IdentityTarget", b(self.game_options.target_id)),
            ("cl_Model", String::from_utf8_lossy(&self.player_setup.model).into_owned()),
            ("cl_Name", self.player_setup.name.clone()),
            ("g_forceRespawn", self.force_respawn_delay.to_string()),
            ("v_DrawGun", b(self.game_options.show_weapon)),
            ("v_fov", self.display_settings.fov.to_string()),
            ("v_zoomfov", self.zoom_fov.to_string()),
        ] {
            pairs.push((name.to_string(), val));
        }
        for &(canonical, default) in OG_SAVEGAME_CVARS {
            let key = canonical.to_ascii_lowercase();
            let val = self.cvar_store.get(&key).map(String::as_str).unwrap_or(default);
            pairs.push((canonical.to_string(), val.to_string()));
        }
        pairs
    }

    pub(super) fn savegame_user_dir(&self, user: Option<&str>) -> Result<PathBuf, String> {
        let base = native_progress_dir()
            .and_then(|p| p.parent().map(|d| d.join("Save")))
            .ok_or_else(|| "No user data directory.".to_string())?;
        let user_dir = user.unwrap_or_else(|| {
            let raw = self.player_setup.name.trim();
            if raw.is_empty() || raw.contains(['/', '\\', ':', '.']) {
                "Player"
            } else {
                raw
            }
        });
        Ok(base.join(user_dir))
    }

    pub(super) fn savegame_slot_dir(&self, slot_name: &str, user: Option<&str>) -> Result<PathBuf, String> {
        Ok(self.savegame_user_dir(user)?.join(slot_name))
    }

    pub(super) fn save_game_to_slot(&mut self, slot_name: &str, user: Option<&str>) -> Result<String, String> {
        let (Some(loaded), Some(sess)) = (self.active_map.as_ref(), self.game_session.as_ref())
        else {
            return Err("No active game to save".to_string());
        };
        let map_name = self
            .restart_source
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| loaded.world.name.clone());
        let dir = self.savegame_slot_dir(slot_name, user)?;
        let cvar_val = |name: &str, default: &str| {
            let k = name.to_ascii_lowercase();
            self.cvar_store.get(&k).map(String::as_str).unwrap_or(default).to_string()
        };
        let ms = &sess.match_state;
        let header = crate::frontend::map_view::save_state::NativeSaveHeader::from_world_and_match(
            &loaded.world,
            ms,
            map_name,
            self.sv_game_type.clone(),
            cvar_val("sv_RuleProfile", "Custom"),
            cvar_val("sv_RuleTask", "None"),
            cvar_val("sv_RuleTaskNum", "0").parse::<f32>().unwrap_or(0.0),
        );
        let cvars = self.savegame_cvar_pairs();
        let blocks = crate::frontend::map_view::save_state::export_world_and_match_blocks(
            &loaded.world,
            ms,
            sess.local_player(),
            self.cam_yaw,
            self.cam_pitch,
            &header,
            &cvars,
        );
        std::fs::create_dir_all(&dir).map_err(|e| format!("save failed: {e}"))?;
        let save_path = dir.join(crate::engine::savegame::NATIVE_SAVE_FILENAME);
        std::fs::write(
            &save_path,
            crate::engine::savegame::serialize_object_blocks(&blocks),
        )
        .map_err(|e| format!("save failed: {e}"))?;
        super::settings::sync_web_storage();
        self.last_save_slot = Some(slot_name.to_string());
        Ok(format!("Saved game to {slot_name} ({})", dir.display()))
    }

    pub(super) fn load_game_from_slot(
        &mut self,
        slot_name: &str,
        user: Option<&str>,
        engine_state: &mut EngineFrameState,
    ) -> Result<String, String> {
        let dir = self.savegame_slot_dir(slot_name, user)?;
        let native_path = dir.join(crate::engine::savegame::NATIVE_SAVE_FILENAME);
        if native_path.is_file() {
            let text = std::fs::read_to_string(&native_path)
                .map_err(|e| format!("load failed ({}): {e}", native_path.display()))?;
            let blocks = crate::engine::savegame::parse_object_blocks(&text)
                .map_err(|e| format!("load failed: {e}"))?;
            let (header, cvars) = crate::frontend::map_view::save_state::parse_native_header(&blocks)
                .map_err(|e| format!("load failed: {e}"))?;
            self.cvar_store.insert("sv_ruleprofile".into(), header.sv_rule_profile.clone());
            self.sv_game_type = header.sv_game_type.clone();
            self.cvar_store.insert("sv_ruletask".into(), header.sv_rule_task.clone());
            self.cvar_store.insert("sv_ruletasknum".into(), format!("{:.0}", header.sv_rule_task_num));
            for (name, val) in &cvars {
                self.apply_savegame_cvar(name, val);
            }
            self.load_map(&header.map_name, header.mission_index, engine_state);
            if self.active_map.is_none() || self.game_session.is_none() {
                return Err(format!("load failed: could not load map '{}'", header.map_name));
            }
            let roster = crate::frontend::map_view::save_state::extract_bot_roster(&blocks);
            let team_game = is_team_game(&header.task_type);
            let tex_dirs = self.active_texture_dirs();
            let world_tex_opts = TextureUploadOptions {
                half_resolution: !self.advanced_graphics.texture_quality_high,
                generate_mipmaps: true,
                simple_mipmaps: !self.advanced_graphics.mipmap_quality_high,
                compressed: self.advanced_graphics.compressed_textures,
            };
            let layers = self.active_data_layers.clone();
            let mut extra_textures = Vec::new();
            if let Some(loaded) = self.active_map.as_mut() {
                if roster.is_empty() {
                    loaded.clear_bots();
                } else if let Some(ref layers) = layers {
                    let warnings = loaded.spawn_bot_previews_with_layers(
                        layers,
                        &roster,
                        team_game,
                        |tex_name| {
                            let tex = upload_rgba_texture_from_dirs(&tex_dirs, tex_name, true, world_tex_opts)?;
                            extra_textures.push((tex.id, tex_name.to_vec(), false));
                            Some(tex.id)
                        },
                    );
                    for w in warnings {
                        self.push_console_line(w);
                    }
                }
            }
            self.active_map_textures.extend(extra_textures);
            let apply_res = {
                let loaded = self.active_map.as_mut().unwrap();
                let sess = self.game_session.as_mut().unwrap();
                crate::frontend::map_view::save_state::apply_world_and_match_blocks(
                    &mut loaded.world,
                    &mut sess.match_state,
                    sess.local_player_id,
                    &blocks,
                )
            };
            let cam_angles = apply_res.map_err(|e| format!("load failed: {e}"))?;
            if let Some(sess) = self.game_session.as_ref() {
                let p = sess.local_player();
                let eye_h = if p.crouching {
                    crate::frontend::map_view::PLAYER_EYE_HEIGHT * 0.6
                } else {
                    crate::frontend::map_view::PLAYER_EYE_HEIGHT
                };
                self.cam_pos = [p.feet_pos[0], p.feet_pos[1], p.feet_pos[2] + eye_h];
                if let Some((y, pt)) = cam_angles {
                    self.cam_yaw = y;
                    self.cam_pitch = pt;
                }
            }
            self.pause_menu_open = false;
            self.selected_button = None;
            self.settings_sub = None;
            self.taunt_menu_open = false;
            self.radio_menu_stage = None;
            self.hud_feed.clear();
            self.console_open = false;
            self.welcome_open = false;
            self.keys_held.clear();
            self.input_accumulator.clear();
            self.set_relative_mouse(true);
            self.last_save_slot = Some(slot_name.to_string());
            return Ok(format!("Loaded game from {slot_name} ({})", dir.display()));
        }

        // Legacy OG CServer.sve fallback if present in slot directory
        let path = dir.join("CServer.sve");
        let text = std::fs::read_to_string(&path)
            .map_err(|_| format!("load failed: save slot '{slot_name}' not found"))?;
        let meta = crate::engine::savegame::SaveGameMeta::parse(&text)?;
        self.cvar_store.insert("sv_ruleprofile".into(), meta.sv_rule_profile.clone());
        self.sv_game_type = meta.sv_game_type.clone();
        self.cvar_store.insert("sv_ruletask".into(), meta.sv_rule_task.clone());
        self.cvar_store.insert("sv_ruletasknum".into(), format!("{:.0}", meta.sv_rule_task_num));
        for (name, val) in &meta.cvars {
            self.apply_savegame_cvar(name, val);
        }
        self.push_console_line(format!("game load from the directory {}", dir.display()));
        self.load_map(&meta.map_name, None, engine_state);
        if self.active_map.is_none() || self.game_session.is_none() {
            return Err(format!("load failed: could not load map '{}'", meta.map_name));
        }
        if let Some(map) = self.active_map.as_mut() {
            map.sv_game_type = meta.sv_game_type;
        }
        if let Some(sess) = self.game_session.as_mut() {
            sess.match_state.match_elapsed = meta.match_time;
        }
        let objects_path = dir.join("CSObjects.map");
        if let Ok(obj_text) = std::fs::read_to_string(&objects_path)
            && let Ok(blocks) = crate::engine::savegame::parse_object_blocks(&obj_text)
        {
            self.apply_savegame_object_blocks(&blocks);
        }
        let heap_path = dir.join("EventHeap.sve");
        if let Ok(heap_text) = std::fs::read_to_string(&heap_path) {
            let _ = crate::engine::savegame::EventHeapMeta::parse(&heap_text);
        }
        self.pause_menu_open = false;
        self.selected_button = None;
        self.settings_sub = None;
        self.taunt_menu_open = false;
        self.radio_menu_stage = None;
        self.hud_feed.clear();
        self.console_open = false;
        self.welcome_open = false;
        self.keys_held.clear();
        self.input_accumulator.clear();
        self.set_relative_mouse(true);
        self.last_save_slot = Some(slot_name.to_string());
        Ok(format!("Loaded legacy save from {slot_name} ({})", dir.display()))
    }

    pub(super) fn delete_save_slot(&self, slot_name: &str, user: Option<&str>) -> Result<(), String> {
        let valid = crate::engine::savegame::normalize_native_slot_name(slot_name)?;
        let dir = self.savegame_slot_dir(&valid, user)?;
        if !dir.is_dir() {
            return Err(format!("Save slot '{slot_name}' not found"));
        }
        std::fs::remove_dir_all(&dir).map_err(|e| format!("Delete failed: {e}"))?;
        super::settings::sync_web_storage();
        Ok(())
    }

    pub(super) fn handle_savegame(&mut self, args: &str) {
        if self.active_map.is_none() || self.game_session.is_none() {
            self.push_console_line("The server is not active...");
            return;
        }
        let (slot_opt, user) = match crate::engine::savegame::parse_native_save_args(args) {
            Ok(parsed) => parsed,
            Err(e) => {
                self.push_console_line(format!("save failed: {e}"));
                return;
            }
        };
        let slot_name = slot_opt
            .or_else(|| self.last_save_slot.clone())
            .unwrap_or_else(|| "slot0".to_string());
        match self.save_game_to_slot(&slot_name, user.as_deref()) {
            Ok(msg) | Err(msg) => self.push_console_line(msg),
        }
    }

    pub(super) fn handle_loadgame(&mut self, args: &str, engine_state: &mut EngineFrameState) {
        let (slot_opt, user) = match crate::engine::savegame::parse_native_save_args(args) {
            Ok(parsed) => parsed,
            Err(e) => {
                self.push_console_line(format!("load failed: {e}"));
                return;
            }
        };
        let slot_name = slot_opt
            .or_else(|| self.last_save_slot.clone())
            .unwrap_or_else(|| "slot0".to_string());
        match self.load_game_from_slot(&slot_name, user.as_deref(), engine_state) {
            Ok(msg) | Err(msg) => self.push_console_line(msg),
        }
    }

    fn apply_savegame_object_blocks(&mut self, blocks: &[crate::engine::savegame::ObjectBlock]) {
        let Some(player) = blocks.iter().find(|b| b.classname() == Some("player")) else {
            return;
        };
        let Some(sess) = self.game_session.as_mut() else {
            return;
        };
        let p = sess.local_player_mut();
        let parse_vec3 = |s: &str| -> Option<[f32; 3]> {
            let mut it = s.split_whitespace();
            Some([
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
            ])
        };
        if let Some(origin) = player.get("origin").and_then(parse_vec3) {
            p.feet_pos = origin;
            self.cam_pos = [
                origin[0],
                origin[1],
                origin[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
            ];
        }
        if let Some(vel) = player.get("velocity").and_then(parse_vec3) {
            p.velocity = vel;
        }
        if let Some(angles) = player.get("angles") {
            let mut it = angles.split_whitespace();
            if let (Some(y), Some(p_ang)) = (it.next().and_then(|v| v.parse::<f32>().ok()), it.next().and_then(|v| v.parse::<f32>().ok())) {
                self.cam_yaw = y;
                self.cam_pitch = p_ang;
                p.aim_yaw_deg = y;
                p.aim_pitch_deg = p_ang;
            }
        }
        if let Some(v) = player.get("health").and_then(|s| s.parse::<i32>().ok()) { p.health = v; }
        if let Some(v) = player.get("armor").and_then(|s| s.parse::<i32>().ok()) { p.armor = v; }
        if let Some(v) = player.get("frags").and_then(|s| s.parse::<i32>().ok()) { p.frags = v; }
        if let Some(v) = player.get("deaths").and_then(|s| s.parse::<u32>().ok()) { p.deaths = v; }
        if let Some(v) = player.get("active_weapon").and_then(|s| s.parse::<usize>().ok()) {
            p.active_weapon = v.min(p.owned_weapons.len() - 1);
        }
        if let Some(mask) = player.get("owned_weapons").and_then(|s| s.parse::<u32>().ok()) {
            for (i, slot) in p.owned_weapons.iter_mut().enumerate() {
                *slot = (mask & (1 << i)) != 0;
            }
        }
        if let Some(ammo) = player.get("ammo") {
            for (i, tok) in ammo.split_whitespace().take(p.ammo.len()).enumerate() {
                if let Ok(v) = tok.parse::<i32>() {
                    p.ammo[i] = v;
                }
            }
        }
        if let Some(v) = player.get("medipacks").and_then(|s| s.parse::<i32>().ok()) { p.medipacks = v; }
        if let Some(v) = player.get("god").and_then(|s| s.parse::<i32>().ok()) { p.god = v != 0; }
        if let Some(v) = player.get("noclip").and_then(|s| s.parse::<i32>().ok()) { p.noclip = v != 0; }
        if let Some(v) = player.get("notarget").and_then(|s| s.parse::<i32>().ok()) { p.notarget = v != 0; }
        if let Some(v) = player.get("fly").and_then(|s| s.parse::<i32>().ok()) { p.fly = v != 0; }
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

    pub(super) fn cvar_bool(&self, key: &str, default: bool) -> bool {
        self.cvar_store
            .get(key)
            .and_then(|v| v.trim().parse::<i32>().ok())
            .map_or(default, |v| v != 0)
    }

    pub(super) fn cvar_f32(&self, key: &str, default: f32) -> f32 {
        self.cvar_store
            .get(key)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default)
    }

    pub(super) fn drop_weapon_command(&mut self, arg: Option<&str>) -> String {
        if !self.cvar_bool("g_dropableitems", true) {
            return "Dropping items is disabled.".to_string();
        }
        let (Some(map), Some(sess)) = (&mut self.active_map, &mut self.game_session) else {
            return "Not in a map.".to_string();
        };
        let p = sess.local_player_mut();
        if p.health <= 0 {
            return "Cannot drop weapon while dead.".to_string();
        }
        let (idx, switch_after) = if let Some(name) = arg {
            let needle = name.trim().to_ascii_lowercase();
            let Some(idx) = crate::frontend::map_view::WEAPONS.iter().position(|w| {
                w.name.to_ascii_lowercase().contains(&needle) || w.hand_smd.to_ascii_lowercase().contains(&needle)
            }) else {
                return format!("Unknown weapon: {name}");
            };
            if idx == p.active_weapon && p.owned_weapons[idx] {
                return "Can't drop - Weapon is in use".to_string();
            }
            if idx == 0 || !p.owned_weapons[idx] || p.ammo[idx] <= 0 {
                return format!("Cannot drop {}", crate::frontend::map_view::WEAPONS[idx].name);
            }
            (idx, false)
        } else {
            let idx = p.active_weapon;
            if idx == 0 || !p.owned_weapons[idx] || p.ammo[idx] <= 0 {
                return "Can't drop - Weapon is in use".to_string();
            }
            (idx, true)
        };
        map.drop_weapon_at(p.feet_pos, idx, p.ammo[idx]);
        p.owned_weapons[idx] = false;
        p.ammo[idx] = 0;
        if switch_after {
            let next = (1..9).rev().find(|&i| p.owned_weapons[i]).unwrap_or(0);
            p.active_weapon = next;
            p.weapon_fire_animation = None;
            p.pending_weapon_switch = None;
            p.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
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

    pub(super) fn has_key_binding(&self, key: u32) -> bool {
        self.console_program.bindings.contains_key(&key)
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
        if self.con_predict == 0 {
            return;
        }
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
        if self.console_input.len() >= CONSOLE_INPUT_MAX_LEN {
            return;
        }
        let idx = self.console_cursor.min(self.console_input.len());
        self.console_input.insert(idx, ch);
        self.console_cursor = idx + 1;
        self.console_ac_index = None;
        self.console_ac_dismissed = false;
    }

    pub(super) fn console_paste(&mut self) {
        let Some(text) = super::ffi::get_clipboard_text() else {
            return;
        };
        if console_paste_into(&mut self.console_input, &mut self.console_cursor, &text) > 0 {
            self.console_ac_index = None;
            self.console_ac_dismissed = false;
        }
    }

    pub(super) fn console_copy(&self, prefer_output: bool) -> bool {
        let Some(text) = console_copy_source(&self.console_input, &self.console_lines, prefer_output) else {
            return false;
        };
        super::ffi::set_clipboard_text(&text)
    }

    pub(super) fn console_cut(&mut self) -> bool {
        if self.console_input.is_empty() {
            return false;
        }
        let ok = super::ffi::set_clipboard_text(&self.console_input);
        self.console_input.clear();
        self.console_cursor = 0;
        self.console_ac_index = None;
        self.console_ac_dismissed = false;
        ok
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
        if self.con_predict == 0 {
            return false;
        }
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
            let matches = if self.console_ac_dismissed || self.con_predict < 2 {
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

#[cfg(test)]
mod savegame_cvar_tests {
    use super::*;
    use crate::engine::runtime::{CVAR_SAVEGAME, SAVEGAME_EXPLICIT_CVARS};

    #[test]
    fn cvar_savegame_flag_and_explicit_list_match_og() {
        assert_eq!(CVAR_SAVEGAME, 0x1000);
        assert_eq!(SAVEGAME_EXPLICIT_CVARS.len(), 4);
    }

    #[test]
    fn all_og_savegame_cvars_have_autocomplete_entries() {
        for &(canonical, _) in OG_SAVEGAME_CVARS {
            let lower = canonical.to_ascii_lowercase();
            assert!(
                CONSOLE_AUTOCOMPLETE_ITEMS.iter().any(|&(name, _)| name == lower),
                "missing autocomplete entry for OG savegame cvar {canonical}"
            );
        }
        // Directly backed savegame cvars + GameOptWnd toggles must also be listed.
        for name in [
            "cg_blood",
            "cg_brasstrail",
            "cg_cartridgecasetime",
            "cg_gibs",
            "cg_iconitems",
            "cg_nomarks",
            "cg_noshadows",
            "cg_nosplash",
            "cg_smoketrail",
            "cl_alwaysrun",
            "cl_autoswitch",
            "cl_color",
            "cl_crosshairetype",
            "cl_identitytarget",
            "cl_model",
            "cl_name",
            "fov",
            "g_forcerespawn",
            "scr_drawfps",
            "sv_gametype",
            "v_drawgun",
            "v_fov",
            "v_zoomfov",
            "viewsize",
        ] {
            assert!(
                CONSOLE_AUTOCOMPLETE_ITEMS.iter().any(|&(n, _)| n == name),
                "missing autocomplete entry for {name}"
            );
        }
    }

    #[test]
    fn og_savegame_cvars_have_no_duplicates() {
        let mut seen = std::collections::BTreeSet::new();
        for &(canonical, _) in OG_SAVEGAME_CVARS {
            let lower = canonical.to_ascii_lowercase();
            assert!(seen.insert(lower), "duplicate OG savegame cvar: {canonical}");
        }
        assert!(
            !seen.contains("v_fov"),
            "v_fov must be backed directly by display_settings.fov, not OG_SAVEGAME_CVARS"
        );
        assert_eq!(OG_SAVEGAME_CVARS.len(), 46);
    }

    #[test]
    fn format_cvar_query_matches_og_format() {
        assert_eq!(
            format_cvar_query("Developer", 0.0f32, "0"),
            "\"Developer\" is \"0\" default is \"0\""
        );
        assert_eq!(
            format_cvar_query("Developer", 2.0f32, "0"),
            "\"Developer\" is \"2\" default is \"0\""
        );
    }

    #[test]
    fn console_autocomplete_includes_developer() {
        assert_eq!(
            console_autocomplete_matches("dev"),
            vec![("developer", ConsoleItemKind::ClientCvar)]
        );
    }

    #[test]
    fn bool_render_cvar_defaults_match_og() {
        for &(name, _key, default, _, _) in BOOL_RENDER_CVARS {
            let expected = if name == "r_drawworld" { "1" } else { "0" };
            assert_eq!(default, expected, "unexpected OG default for {name}");
        }
    }

    #[test]
    fn autocomplete_items_have_no_duplicates_or_weapon_overlap() {
        let mut seen = std::collections::BTreeSet::new();
        for &(name, _) in CONSOLE_AUTOCOMPLETE_ITEMS {
            assert!(seen.insert(name), "duplicate autocomplete item: {name}");
        }
        for &wname in crate::frontend::map_view::WEAPON_RULE_CVAR_NAMES {
            assert!(
                !seen.contains(wname),
                "weapon rule cvar {wname} should not duplicate CONSOLE_AUTOCOMPLETE_ITEMS"
            );
        }
    }

    #[test]
    fn console_autocomplete_includes_extended_cvars() {
        for name in [
            "sv_gravity",
            "vid_gamma",
            "s_sfxvolume",
            "r_coronas",
            "w_pistol_damage",
            "tct_medipack_power",
            "capturelimit",
        ] {
            assert!(
                console_autocomplete_matches(name)
                    .iter()
                    .any(|&(n, _)| n == name),
                "missing autocomplete match for {name}"
            );
        }
    }

    #[test]
    fn gamma_brightness_round_trip() {
        for b in 50..=150 {
            assert_eq!(
                gamma_to_brightness(brightness_to_gamma(b)),
                b,
                "gamma round-trip mismatch at brightness {b}"
            );
        }
    }

    #[test]
    fn console_paste_sanitizes_newlines_tabs_non_ascii_and_respects_cursor_and_limit() {
        assert_eq!(sanitize_console_paste("developer 1\r\n"), "developer 1");
        assert_eq!(
            sanitize_console_paste("sv_gametype sex\ndeveloper 3.14159\n"),
            "sv_gametype sex; developer 3.14159"
        );
        assert_eq!(sanitize_console_paste("a\tb\u{00e9}\x07c"), "a bc");

        let mut input = "echo end".to_string();
        let mut cursor = 5;
        let inserted = console_paste_into(&mut input, &mut cursor, "hi ");
        assert_eq!(inserted, 3);
        assert_eq!(input, "echo hi end");
        assert_eq!(cursor, 8);

        let long = "x".repeat(CONSOLE_INPUT_MAX_LEN + 50);
        let mut buf = String::new();
        let mut pos = 0;
        let took = console_paste_into(&mut buf, &mut pos, &long);
        assert_eq!(took, CONSOLE_INPUT_MAX_LEN);
        assert_eq!(buf.len(), CONSOLE_INPUT_MAX_LEN);
        assert_eq!(pos, CONSOLE_INPUT_MAX_LEN);
    }

    #[test]
    fn console_copy_source_prefers_input_and_falls_back_to_last_output() {
        let lines = vec![
            b"first line".to_vec(),
            b"\"Developer\" is \"0\" default is \"0\"  ".to_vec(),
            Vec::new(),
        ];
        assert_eq!(
            console_copy_source("developer 2", &lines, false),
            Some("developer 2".to_string())
        );
        assert_eq!(
            console_copy_source("developer 2", &lines, true),
            Some("\"Developer\" is \"0\" default is \"0\"".to_string())
        );
        assert_eq!(
            console_copy_source("", &lines, false),
            Some("\"Developer\" is \"0\" default is \"0\"".to_string())
        );
        assert_eq!(console_copy_source("", &[], false), None);
    }
}
