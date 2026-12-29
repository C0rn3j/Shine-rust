//! Portable `CServer.sve` (version 2) savegame metadata parser/serializer
//! matching `CServer::ServerWriteSaveGameFiles` (`0x10058410`) and
//! `CServer::ServerLoadSaveGameFiles` (`0x10058730`) in `ShineEng.dll`.

use std::fmt::Write as _;

/// Savegame format version checked by `ServerLoadSaveGameFiles` (`0x10058730`).
pub const SAVEGAME_VERSION: i32 = 2;

/// Parsed contents of a `slot<N>/CServer.sve` file.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveGameMeta {
    pub version: i32,
    pub sv_rule_profile: String,
    pub sv_game_type: String,
    pub sv_rule_task: String,
    pub sv_rule_task_num: f32,
    pub map_name: String,
    pub area_count: usize,
    pub area_connections: Vec<i32>,
    pub match_time: f32,
    pub server_game_time: f32,
    pub interned_strings: Vec<String>,
    pub reload_waypoints: bool,
    pub cvars: Vec<(String, String)>,
}

impl SaveGameMeta {
    /// Serializes this metadata into OG `CServer.sve` v2 text format.
    pub fn serialize(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "{}", self.version);
        let _ = writeln!(out, "{}", self.sv_rule_profile);
        let _ = writeln!(out, "{}", self.sv_game_type);
        let _ = writeln!(out, "{}", self.sv_rule_task);
        let _ = writeln!(out, "{:.0}", self.sv_rule_task_num);
        let _ = writeln!(out, "{}", self.map_name);
        let _ = writeln!(out, "{}", self.area_count);
        for val in &self.area_connections {
            let _ = write!(out, "{val} ");
        }
        out.push('\n');
        let _ = writeln!(out, "{:.6}", self.match_time);
        let _ = writeln!(out, "{:.6}", self.server_game_time);
        let _ = writeln!(out, "{}", self.interned_strings.len());
        for s in &self.interned_strings {
            let _ = writeln!(out, "{s}");
        }
        let _ = writeln!(out, "{}", i32::from(self.reload_waypoints));
        for (name, value) in &self.cvars {
            let _ = writeln!(out, "{name} {value}");
        }
        out
    }

    /// Parses a `CServer.sve` text buffer, validating version == 2.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        fn next_line<'a>(ls: &mut std::str::Lines<'a>, field: &str) -> Result<&'a str, String> {
            ls.next()
                .map(str::trim)
                .ok_or_else(|| format!("missing {field}"))
        }

        let version: i32 = next_line(&mut lines, "version")?
            .parse()
            .map_err(|e| format!("invalid version: {e}"))?;
        if version != SAVEGAME_VERSION {
            return Err(format!(
                "Savegame is version {version}, not {SAVEGAME_VERSION}"
            ));
        }
        let sv_rule_profile = next_line(&mut lines, "sv_RuleProfile")?.to_string();
        let sv_game_type = next_line(&mut lines, "sv_gametype")?.to_string();
        let sv_rule_task = next_line(&mut lines, "sv_ruletask")?.to_string();
        let sv_rule_task_num: f32 = next_line(&mut lines, "sv_ruletasknum")?
            .parse()
            .map_err(|e| format!("invalid sv_ruletasknum: {e}"))?;
        let map_name = next_line(&mut lines, "map_name")?.to_string();
        let area_count: usize = next_line(&mut lines, "area_count")?
            .parse()
            .map_err(|e| format!("invalid area_count: {e}"))?;
        let expected_cells = area_count
            .checked_mul(area_count)
            .ok_or_else(|| "area_count overflow".to_string())?;
        let area_line = next_line(&mut lines, "area_connections")?;
        let mut area_connections = Vec::with_capacity(expected_cells);
        if expected_cells > 0 {
            for tok in area_line.split_whitespace() {
                area_connections.push(
                    tok.parse::<i32>()
                        .map_err(|e| format!("invalid area connection: {e}"))?,
                );
            }
            if area_connections.len() != expected_cells {
                return Err(format!(
                    "expected {expected_cells} area connections, got {}",
                    area_connections.len()
                ));
            }
        }
        let match_time: f32 = next_line(&mut lines, "match_time")?
            .parse()
            .map_err(|e| format!("invalid match_time: {e}"))?;
        let server_game_time: f32 = next_line(&mut lines, "server_game_time")?
            .parse()
            .map_err(|e| format!("invalid server_game_time: {e}"))?;
        let string_count: usize = next_line(&mut lines, "interned_strings count")?
            .parse()
            .map_err(|e| format!("invalid string count: {e}"))?;
        if string_count > 256 {
            return Err(format!("interned string count {string_count} exceeds 256"));
        }
        let mut interned_strings = Vec::with_capacity(string_count);
        for i in 0..string_count {
            let s = lines
                .next()
                .ok_or_else(|| format!("missing interned string {i}"))?;
            interned_strings.push(s.to_string());
        }
        let reload_waypoints = next_line(&mut lines, "reload_waypoints")?
            .parse::<i32>()
            .map_err(|e| format!("invalid reload_waypoints: {e}"))?
            != 0;
        let mut cvars = Vec::new();
        for raw in lines {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((name, val)) = trimmed.split_once(char::is_whitespace) else {
                continue;
            };
            cvars.push((name.to_string(), val.trim().to_string()));
        }

        Ok(Self {
            version,
            sv_rule_profile,
            sv_game_type,
            sv_rule_task,
            sv_rule_task_num,
            map_name,
            area_count,
            area_connections,
            match_time,
            server_game_time,
            interned_strings,
            reload_waypoints,
            cvars,
        })
    }
}

/// Parses `s=<slot>` (or optional bare integer slot) and `u=<user>` arguments
/// matching `HandleSaveGameCommand` (`0x101442e0`) / `HandleLoadGameCommand` (`0x101445b0`).
pub fn parse_savegame_args(args: &str, allow_bare_slot: bool) -> (Option<u32>, Option<String>) {
    let mut slot = None;
    let mut user = None;
    for tok in args.split_whitespace() {
        if let Some(rest) = tok
            .strip_prefix("s=")
            .or_else(|| tok.strip_prefix("S="))
        {
            if let Ok(n) = rest.parse::<u32>() {
                slot = Some(n);
            }
        } else if let Some(rest) = tok
            .strip_prefix("u=")
            .or_else(|| tok.strip_prefix("U="))
        {
            let clean = rest.trim_matches('"');
            if !clean.is_empty()
                && !clean.contains(['/', '\\', ':', '.'])
            {
                user = Some(clean.to_string());
            }
        } else if allow_bare_slot && slot.is_none() {
            if let Ok(n) = tok.parse::<u32>() {
                slot = Some(n);
            }
        }
    }
    (slot, user)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cserver_sve_round_trips_and_checks_version() {
        let meta = SaveGameMeta {
            version: SAVEGAME_VERSION,
            sv_rule_profile: "Custom".into(),
            sv_game_type: "DM".into(),
            sv_rule_task: "None".into(),
            sv_rule_task_num: 3.0,
            map_name: "enter".into(),
            area_count: 2,
            area_connections: vec![1, 0, 0, 1],
            match_time: 12.5,
            server_game_time: 42.25,
            interned_strings: vec!["hello".into(), String::new()],
            reload_waypoints: true,
            cvars: vec![
                ("fov".into(), "95".into()),
                ("cl_Name".into(), "Player".into()),
            ],
        };
        let text = meta.serialize();
        let parsed = SaveGameMeta::parse(&text).unwrap();
        assert_eq!(parsed, meta);

        let wrong = text.replacen("2\n", "1\n", 1);
        assert_eq!(
            SaveGameMeta::parse(&wrong).unwrap_err(),
            "Savegame is version 1, not 2"
        );
    }

    #[test]
    fn savegame_args_match_og_prefixes_and_reject_traversal() {
        assert_eq!(parse_savegame_args("s=4 u=Alice", false), (Some(4), Some("Alice".into())));
        assert_eq!(parse_savegame_args("7", true), (Some(7), None));
        assert_eq!(parse_savegame_args("7", false), (None, None));
        assert_eq!(parse_savegame_args("s=2 u=../evil", false), (Some(2), None));
    }
}
