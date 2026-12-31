//! Portable `CServer.sve` (version 2) savegame metadata parser/serializer
//! matching `CServer::ServerWriteSaveGameFiles` (`0x10058410`) and
//! `CServer::ServerLoadSaveGameFiles` (`0x10058730`) in `ShineEng.dll`.

use std::fmt::Write as _;

/// Savegame format version checked by `ServerLoadSaveGameFiles` (`0x10058730`).
pub const SAVEGAME_VERSION: i32 = 2;

/// Native `ShineNative` full-state save format version.
pub const NATIVE_SAVE_VERSION: u32 = 1;

/// Filename inside each native save slot directory (`<Save>/<user>/<slot>/ShineNative.sav`).
pub const NATIVE_SAVE_FILENAME: &str = "ShineNative.sav";

/// Normalizes a native save/load slot name:
/// - Digits only (e.g. `"1"`) -> `"slot1"`
/// - Case-insensitive `"slot<digits>"` (e.g. `"SLOT12"`) -> `"slot12"`
/// - Safe named slot (`[A-Za-z0-9_-]{1,64}`) -> preserved as-is
/// Rejects path traversal (`/`, `\`, `:`, `.`) and invalid characters.
pub fn normalize_native_slot_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim_matches('"').trim();
    if trimmed.is_empty() {
        return Err("Save slot name cannot be empty.".to_string());
    }
    if trimmed.len() > 64 {
        return Err(format!("Save slot name '{trimmed}' is too long (max 64 chars)."));
    }
    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(format!("slot{trimmed}"));
    }
    if trimmed.len() > 4
        && trimmed[..4].eq_ignore_ascii_case("slot")
        && trimmed[4..].bytes().all(|b| b.is_ascii_digit())
    {
        return Ok(format!("slot{}", &trimmed[4..]));
    }
    if trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Ok(trimmed.to_string());
    }
    Err(format!("Invalid save slot name '{trimmed}'."))
}

/// Validates a native save user directory name.
fn validate_native_user_name(raw: &str) -> Result<String, String> {
    let clean = raw.trim_matches('"').trim();
    if clean.is_empty()
        || clean.len() > 64
        || !clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b' ')
    {
        return Err(format!("Invalid save user name '{clean}'."));
    }
    Ok(clean.to_string())
}

/// Parses native `save`/`savegame` and `load`/`loadgame` arguments.
/// Accepts `s=<slot>`, bare `<slot>` (digits, `slot<digits>`, or named slot),
/// and `u=<user>`. Rejects path traversal and unsafe characters.
pub fn parse_native_save_args(args: &str) -> Result<(Option<String>, Option<String>), String> {
    let mut slot = None;
    let mut user = None;
    for tok in args.split_whitespace() {
        if let Some(rest) = tok.strip_prefix("s=").or_else(|| tok.strip_prefix("S=")) {
            slot = Some(normalize_native_slot_name(rest)?);
        } else if let Some(rest) = tok.strip_prefix("u=").or_else(|| tok.strip_prefix("U=")) {
            user = Some(validate_native_user_name(rest)?);
        } else if slot.is_none() {
            slot = Some(normalize_native_slot_name(tok)?);
        } else {
            return Err(format!("Unexpected argument '{tok}'."));
        }
    }
    Ok((slot, user))
}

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

/// Parsed contents of a `slot<N>/EventHeap.sve` file
/// (`CWorldEventHeap::SaveEventHeapFile` `0x100fb070` / `LoadEventHeapSaveFile` `0x100fb140`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventHeapMeta {
    pub total_allocated: i32,
    pub max_used_index: i32,
    pub pool_capacity: i32,
    pub free_stack_top: i32,
}

impl EventHeapMeta {
    pub fn serialize(self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n",
            self.total_allocated, self.max_used_index, self.pool_capacity, self.free_stack_top
        )
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        fn next_i32(ls: &mut std::str::Lines<'_>, field: &str) -> Result<i32, String> {
            ls.next()
                .map(str::trim)
                .ok_or_else(|| format!("missing {field}"))?
                .parse::<i32>()
                .map_err(|e| format!("invalid {field}: {e}"))
        }
        Ok(Self {
            total_allocated: next_i32(&mut lines, "total_allocated")?,
            max_used_index: next_i32(&mut lines, "max_used_index")?,
            pool_capacity: next_i32(&mut lines, "pool_capacity")?,
            free_stack_top: next_i32(&mut lines, "free_stack_top")?,
        })
    }
}

/// Key/value entity or event block matching `CSObjects.map` / `Events.map`
/// (`CSObjectParser::ParseCSObjectKeyValueBlock` `0x1011e5a0`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectBlock {
    pub pairs: Vec<(String, String)>,
}

impl ObjectBlock {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    pub fn classname(&self) -> Option<&str> {
        self.get("classname")
    }

    pub fn serialize(&self) -> String {
        let mut out = String::from("{\n");
        for (k, v) in &self.pairs {
            let esc = v.replace('\\', "\\\\").replace('"', "\\\"");
            let _ = writeln!(out, "\"{k}\" \"{esc}\"");
        }
        out.push_str("}\n");
        out
    }
}

/// Serializes a list of `ObjectBlock` records in `CSObjects.map` / `Events.map` format.
pub fn serialize_object_blocks(blocks: &[ObjectBlock]) -> String {
    let mut out = String::new();
    for block in blocks {
        out.push_str(&block.serialize());
    }
    out
}

fn next_token(bytes: &[u8], cursor: &mut usize) -> Option<String> {
    let len = bytes.len();
    loop {
        while *cursor < len && bytes[*cursor].is_ascii_whitespace() {
            *cursor += 1;
        }
        if *cursor + 1 < len && bytes[*cursor] == b'/' && bytes[*cursor + 1] == b'/' {
            *cursor += 2;
            while *cursor < len && bytes[*cursor] != b'\n' {
                *cursor += 1;
            }
            continue;
        }
        break;
    }
    if *cursor >= len {
        return None;
    }
    if bytes[*cursor] == b'"' {
        *cursor += 1;
        let mut buf = Vec::new();
        while *cursor < len && bytes[*cursor] != b'"' {
            if bytes[*cursor] == b'\\' && *cursor + 1 < len {
                *cursor += 1;
            }
            buf.push(bytes[*cursor]);
            *cursor += 1;
        }
        if *cursor < len && bytes[*cursor] == b'"' {
            *cursor += 1;
        }
        return Some(String::from_utf8_lossy(&buf).into_owned());
    }
    let start = *cursor;
    while *cursor < len && !bytes[*cursor].is_ascii_whitespace() {
        *cursor += 1;
    }
    Some(String::from_utf8_lossy(&bytes[start..*cursor]).into_owned())
}

/// Parses `CSObjects.map` / `Events.map` `{ key value ... }` blocks,
/// skipping keys starting with `_` just like `ParseCSObjectKeyValueBlock` (`0x1011e5a0`).
pub fn parse_object_blocks(text: &str) -> Result<Vec<ObjectBlock>, String> {
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    let mut blocks = Vec::new();
    while let Some(tok) = next_token(bytes, &mut cursor) {
        if tok != "{" {
            return Err(format!("expected '{{' in object stream, found '{tok}'"));
        }
        let mut pairs = Vec::new();
        loop {
            let key = next_token(bytes, &mut cursor)
                .ok_or_else(|| "EOF without closing '}' in object block".to_string())?;
            if key == "}" {
                break;
            }
            let val = next_token(bytes, &mut cursor)
                .ok_or_else(|| "EOF without value in object block".to_string())?;
            if val == "}" {
                return Err("unexpected closing '}' where value expected".to_string());
            }
            if !key.starts_with('_') {
                pairs.push((key, val));
            }
        }
        blocks.push(ObjectBlock { pairs });
    }
    Ok(blocks)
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

    #[test]
    fn native_save_args_normalize_slots_and_reject_traversal() {
        assert_eq!(parse_native_save_args(""), Ok((None, None)));
        assert_eq!(parse_native_save_args("1"), Ok((Some("slot1".into()), None)));
        assert_eq!(parse_native_save_args("slot1"), Ok((Some("slot1".into()), None)));
        assert_eq!(parse_native_save_args("SLOT12"), Ok((Some("slot12".into()), None)));
        assert_eq!(
            parse_native_save_args("s=4 u=Alice"),
            Ok((Some("slot4".into()), Some("Alice".into())))
        );
        assert_eq!(
            parse_native_save_args("quicksave"),
            Ok((Some("quicksave".into()), None))
        );
        assert_eq!(
            parse_native_save_args("enter-mid_2"),
            Ok((Some("enter-mid_2".into()), None))
        );
        assert!(parse_native_save_args("s=2 u=../evil").is_err());
        assert!(parse_native_save_args("../escape").is_err());
        assert!(parse_native_save_args("a/b").is_err());
        assert!(parse_native_save_args("slot1 extra").is_err());
    }

    #[test]
    fn event_heap_meta_and_object_blocks_round_trip() {
        let heap = EventHeapMeta {
            total_allocated: 12,
            max_used_index: 5,
            pool_capacity: 64,
            free_stack_top: 3,
        };
        assert_eq!(EventHeapMeta::parse(&heap.serialize()).unwrap(), heap);

        let blocks = vec![ObjectBlock {
            pairs: vec![
                ("classname".into(), "info_player_start".into()),
                ("ObjectType".into(), "1".into()),
                ("ObjectSubType".into(), "0".into()),
                ("origin".into(), "10 20 30".into()),
            ],
        }];
        let text = serialize_object_blocks(&blocks);
        let parsed = parse_object_blocks(&text).unwrap();
        assert_eq!(parsed, blocks);
        assert_eq!(parsed[0].classname(), Some("info_player_start"));

        // Underscore-prefixed keys are skipped by OG ParseCSObjectKeyValueBlock.
        let with_private = "{\n\"_editor\" \"ignored\"\n\"classname\" \"worldspawn\"\n}\n";
        let parsed_priv = parse_object_blocks(with_private).unwrap();
        assert_eq!(parsed_priv.len(), 1);
        assert_eq!(parsed_priv[0].pairs.len(), 1);
    }
}
