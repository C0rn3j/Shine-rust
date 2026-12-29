use super::{Sdl3Window, settings::find_data_subdir};
use crate::engine::{custom_maps::find_relative_file_ci, runtime::EngineFrameState};

#[derive(Clone, Debug, Default)]
pub(super) struct Level {
    name: String,
    pub(super) mode: String,
    pub(super) profile: Vec<u8>,
    pub(super) bots: Vec<String>,
    pub(super) limit: Option<i32>,
    pub(super) seconds: Option<f32>,
}

fn mode(name: &str) -> Result<String, String> {
    ["SinglePlayer", "Deathmatch", "Team", "CTF", "Domination", "Assault"]
        .into_iter().find(|m| m.eq_ignore_ascii_case(name))
        .map(str::to_owned).ok_or_else(|| format!("Unknown game type: {name}"))
}

fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.contains(['/', '\\', ':', '\0']) || matches!(name, "." | "..") {
        return Err("Expected a filename without a directory.".into());
    }
    Ok(())
}

// Map blocks contain a Map field plus optional GameType, Profile, Bot and Vars.
fn parse_rotation(text: &str) -> Result<Vec<Level>, String> {
    let mut levels = Vec::new();
    let mut entry = Level::default();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let line = line.trim_matches(['(', ')', '{', '}', ';']).trim();
        let (key, value) = line.split_once(['=', ' ', '\t']).unwrap_or((line, ""));
        let value = value.trim_start_matches(['=', ' ', '\t']).trim_matches(['\'', '"']);
        match key.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "map" => {
                if !entry.name.is_empty() {
                    levels.push(std::mem::take(&mut entry));
                }
                if !value.is_empty() && !matches!(value, "(" | "{") {
                    check_name(value)?;
                    entry.name = value.to_owned();
                }
            }
            "gametype" => entry.mode = mode(value)?,
            "profile" => entry.profile = value.as_bytes().to_vec(),
            "bot" => {
                if entry.bots.len() >= 32 { return Err("Too many bots in map list.".into()); }
                check_name(value.split_whitespace().next().unwrap_or(""))?;
                entry.bots.push(value.to_owned());
            }
            "fraglimit" | "capturelimit" | "pointsofvictory" => {
                entry.limit = value.parse::<i32>().ok().filter(|v| *v > 0);
            }
            "timelimit" => {
                entry.seconds = value.parse::<f32>().ok().map(|m| m * 60.0)
                    .filter(|s| s.is_finite() && *s > 0.0);
            }
            _ => {}
        }
    }
    if !entry.name.is_empty() { levels.push(entry); }
    if levels.is_empty() { return Err("No maps in loop.".into()); }
    for entry in &mut levels {
        if entry.mode.is_empty() { entry.mode = "Deathmatch".into(); }
    }
    Ok(levels)
}

impl Sdl3Window {
    fn start_console_level(&mut self, level: &Level, engine: &mut EngineFrameState) -> Result<(), String> {
        check_name(&level.name)?;
        let previous = self.restart_source.take();
        self.load_level(&level.name, None, Some(level), engine);
        if self.restart_source.is_none() {
            self.restart_source = previous;
            return Err(format!("Could not start level '{}'.", level.name));
        }
        Ok(())
    }

    pub(super) fn level_command(&mut self, verb: &str, cmd: &str, engine: &mut EngineFrameState) -> Result<(), String> {
        if self.demo_player.is_some() { return Err("Stop demo playback first.".into()); }
        let tokens = crate::engine::runtime::tokenize_console_command(cmd.as_bytes());
        let args: Vec<_> = tokens.iter().skip(1).map(|a| std::str::from_utf8(a).unwrap_or("")).collect();
        match (verb, args.as_slice()) {
            ("lev", [name] | [name, _]) => {
                let level = Level {
                    name: name.to_string(),
                    mode: mode(args.get(1).copied().unwrap_or("SinglePlayer"))?,
                    ..Level::default()
                };
                self.start_console_level(&level, engine)?;
                self.rotation.clear();
            }
            ("changelevel", [name]) => {
                let session = self.game_session.as_ref().ok_or("No active game.")?;
                let level = Level {
                    name: name.to_string(), mode: session.match_state.task_type.clone(),
                    limit: session.match_state.score_limit, seconds: session.match_state.time_limit_secs,
                    ..Level::default()
                };
                self.start_console_level(&level, engine)?;
            }
            ("mapsloop", [name]) => {
                check_name(name)?;
                let file = std::path::Path::new(name).with_extension("txt");
                let file = file.to_str().ok_or("Invalid list name.")?;
                let path = find_data_subdir("Scripts").and_then(|d| find_relative_file_ci(&d, &[file]))
                    .ok_or_else(|| format!("Missing Data/Scripts/{file}"))?;
                if !path.is_file() || path.metadata().map_err(|e| e.to_string())?.len() > 1024 * 1024 {
                    return Err("Invalid or oversized map list.".into());
                }
                let data = std::fs::read(path).map_err(|e| e.to_string())?;
                let levels = parse_rotation(&String::from_utf8_lossy(&data))?;
                self.start_console_level(&levels[0], engine)?;
                self.rotation = levels;
                self.rotation_index = 0;
            }
            ("nextmap", []) => {
                if self.rotation.is_empty() { return Err("No maps in loop.".into()); }
                let next = (self.rotation_index + 1) % self.rotation.len();
                self.start_console_level(&self.rotation[next].clone(), engine)?;
                self.rotation_index = next;
            }
            _ => return Err(format!("Usage: {}", match verb {
                "lev" => "lev <map> [SinglePlayer|Deathmatch|Team|CTF|Domination|Assault]",
                "mapsloop" => "mapsloop <list>",
                "nextmap" => "nextmap",
                _ => "changelevel <map>",
            })),
        }
        Ok(())
    }
}

#[test]
fn rotation_parses_named_blocks_and_limits() {
    let list = parse_rotation(".Map\n(\nMap = enter\nGameType = Team\nBot = 'Cat t=2'\nVars (\nFragLimit = 12\nTimeLimit = 3\n)\n)\n.Map\n(\nMap = rng\n)").unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].bots, ["Cat t=2"]);
    assert_eq!(list[0].seconds, Some(180.0));
    assert_eq!(list[0].limit, Some(12));
    assert_eq!(list[1].mode, "Deathmatch");
    assert!(parse_rotation("Map = ../outside").is_err());
}
