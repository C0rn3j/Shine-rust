//! Sub-menu data loaders, INI/script/mission parsers, and localized file lookup.

use std::path::{Path, PathBuf};
use crate::engine::runtime::load_bot_definitions;
use crate::engine::startup::Config;
use super::*;

pub(in crate::frontend::sdl3_window) fn scan_extension(dir: Option<PathBuf>, ext: &str) -> Vec<String> {
    let Some(dir) = dir else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut items: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.to_ascii_lowercase().ends_with(ext) {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    items.sort_by_key(|a| a.to_ascii_lowercase());
    items
}

pub(in crate::frontend::sdl3_window) fn load_sub_menu_data(fullscreen: bool, language: &str, custom_maps_config: Option<&str>) -> SubMenuData {
    let maps = scan_extension(find_data_subdir("Maps"), ".slv");
    let base_data = find_data_subdir("Maps").and_then(|p| p.parent().map(Path::to_path_buf));
    let custom_roots = crate::engine::custom_maps::discover_custom_map_roots(
        base_data.as_deref(),
        custom_maps_config,
    );
    let custom_maps = crate::engine::custom_maps::discover_custom_maps(&custom_roots);
    if !custom_maps.is_empty() {
        crate::frontend::log_line(&format!(
            "Shine: discovered {} custom map(s) across {} root(s)",
            custom_maps.len(),
            custom_roots.len()
        ));
    }
    let demos = scan_extension(find_data_subdir("Demos"), ".sdm");
    let bots_bytes = std::fs::read("bots.ini").ok();
    let (_, bots) = load_bot_definitions(bots_bytes.as_deref());
    let bot_names = bots
        .into_iter()
        .map(|b| String::from_utf8_lossy(&b.name).into_owned())
        .collect();

    let profiles_bytes = std::fs::read("Profiles.ini").unwrap_or_default();
    let profiles_cfg = Config::parse_text(&profiles_bytes).unwrap_or_else(|_| Config::parse_text(b"").unwrap());
    let active_profile = profiles_cfg
        .get(b"CurProfile", b"Profile")
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_else(|| "Shine".to_string());
    let mut profiles: Vec<String> = profiles_cfg
        .entries(b"Users")
        .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
        .collect();
    if profiles.is_empty() {
        profiles.push(active_profile.clone());
    }

    let mut language = if language.trim().is_empty() {
        "English".to_string()
    } else {
        language.trim().to_string()
    };
    let mut available_languages: Vec<String> = Vec::new();
    for path in ["Strings.ini", "Bin/Strings.ini", "../Bin/Strings.ini"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let t = line.trim();
                if let Some(sec) = t.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    let s = sec.trim().to_string();
                    if !s.is_empty() && !available_languages.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                        available_languages.push(s);
                    }
                }
            }
            break;
        }
    }
    if available_languages.is_empty() {
        available_languages.push("English".to_string());
    }
    if !available_languages.iter().any(|x| x.eq_ignore_ascii_case(&language)) {
        available_languages.push(language.clone());
    }
    if let Some(canon) = available_languages.iter().find(|x| x.eq_ignore_ascii_case(&language)) {
        language = canon.clone();
    }

    let scripts_dir = find_data_subdir("Scripts");
    let mut missions = parse_single_missions_for_language(scripts_dir.as_deref(), &language);
    if missions.is_empty() {
        for map_file in &maps {
            let map = map_file
                .strip_suffix(".slv")
                .or_else(|| map_file.strip_suffix(".SLV"))
                .unwrap_or(map_file)
                .as_bytes()
                .to_vec();
            missions.push(SingleMission {
                map: map.clone(),
                desc_map: map,
                task_type: b"Deathmatch".to_vec(),
                profile: Vec::new(),
                mod_game: Vec::new(),
                score_limit: None,
                time_limit_minutes: None,
                description: Vec::new(),
                bots: Default::default(),
            });
        }
    }

    let mut unlocked_missions = std::collections::HashSet::new();
    if let Some(first) = missions.first() { unlocked_missions.insert(mission_progress_key(first).to_vec()); }
    if let Some(dir) = native_progress_dir() {
        for mission in &missions {
            if mission_unlock_path(&dir, mission_progress_key(mission)).is_file() {
                unlocked_missions.insert(mission_progress_key(mission).to_vec());
            }
        }
    }

    let localization = LocalizationTable::load(&language);
    let credits = parse_credits_ini(&read_localized_bin_file("credits.ini", &language));
    SubMenuData {
        maps,
        custom_maps,
        selected_custom_map: 0,
        custom_map_scroll: 0,
        single_player_custom_tab: false,
        missions,
        selected_mission: 0,
        unlocked_missions,
        bot_skill: 0,
        bot_names,
        demos,
        selected_demo: 0,
        demo_scroll: 0,
        demo_timedemo: false,
        save_load_mode: SaveLoadMode::Load,
        save_slots: Vec::new(),
        selected_save_slot: 0,
        save_slot_scroll: 0,
        profiles,
        active_profile,
        language,
        available_languages,
        localization,
        credits,
        fullscreen,
        status_line: String::new(),
    }
}

pub(in crate::frontend::sdl3_window) fn read_script_file_ci(scripts_dir: &Path, filename: &str) -> Option<Vec<u8>> {
    let direct = scripts_dir.join(filename);
    if let Ok(bytes) = std::fs::read(&direct) {
        return Some(bytes);
    }
    let target = filename.trim();
    let Ok(entries) = std::fs::read_dir(scripts_dir) else { return None };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case(target) {
            return std::fs::read(entry.path()).ok();
        }
    }
    None
}

pub(in crate::frontend::sdl3_window) fn trim_ascii_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some(&b) = bytes.first() {
        if b.is_ascii_whitespace() {
            bytes = &bytes[1..];
        } else {
            break;
        }
    }
    while let Some(&b) = bytes.last() {
        if b.is_ascii_whitespace() {
            bytes = &bytes[..bytes.len() - 1];
        } else {
            break;
        }
    }
    bytes
}

pub(in crate::frontend::sdl3_window) fn extract_quoted_or_eq_bytes(line: &[u8]) -> Option<&[u8]> {
    if let Some(q1) = line.iter().position(|&b| b == b'\'') {
        let rest = &line[q1 + 1..];
        if let Some(q2) = rest.iter().position(|&b| b == b'\'') {
            return Some(&rest[..q2]);
        }
    }
    if let Some(eq) = line.iter().position(|&b| b == b'=') {
        return Some(trim_ascii_bytes(&line[eq + 1..]));
    }
    None
}

pub(in crate::frontend::sdl3_window) fn strip_comment_bytes(line: &[u8]) -> &[u8] {
    for i in 0..line.len().saturating_sub(1) {
        if line[i] == b'/' && line[i + 1] == b'/' {
            return trim_ascii_bytes(&line[..i]);
        }
    }
    trim_ascii_bytes(line)
}

pub(in crate::frontend::sdl3_window) fn read_script_file_ci_for_language(scripts_dir: &Path, filename: &str, language: &str) -> Option<Vec<u8>> {
    if let Some(data_dir) = scripts_dir.parent() {
        let loc_scripts = data_dir.join("Localization").join(language).join("Scripts");
        if loc_scripts.is_dir() {
            if let Some(bytes) = read_script_file_ci(&loc_scripts, filename) {
                return Some(bytes);
            }
        }
    }
    read_script_file_ci(scripts_dir, filename)
}

#[allow(dead_code)]
pub(in crate::frontend::sdl3_window) fn parse_single_missions(scripts_dir: Option<&Path>) -> Vec<SingleMission> {
    parse_single_missions_for_language(scripts_dir, "English")
}

pub(in crate::frontend::sdl3_window) fn parse_single_missions_for_language(scripts_dir: Option<&Path>, language: &str) -> Vec<SingleMission> {
    let Some(dir) = scripts_dir else { return Vec::new() };
    let Some(bytes) = read_script_file_ci_for_language(dir, "SingleRules.scr", language) else { return Vec::new() };
    let profiles = parse_mission_limits(&bytes);
    let mut missions = Vec::new();
    let mut current: Option<SingleMission> = None;

    for raw_line in bytes.split(|&b| b == b'\n') {
        let line = strip_comment_bytes(raw_line);
        if line.is_empty() {
            continue;
        }
        if line.starts_with(b".Task") {
            current = Some(SingleMission {
                map: Vec::new(),
                desc_map: Vec::new(),
                task_type: b"Deathmatch".to_vec(),
                profile: Vec::new(),
                mod_game: Vec::new(),
                score_limit: None,
                time_limit_minutes: None,
                description: Vec::new(),
                bots: Default::default(),
            });
            continue;
        }
        if let Some(m) = &mut current {
            if line == b"}" {
                if !m.map.is_empty() {
                    if m.desc_map.is_empty() {
                        m.desc_map = m.map.clone();
                    }
                    let limits = profiles.iter().find(|p| p.name.eq_ignore_ascii_case(&m.profile));
                    m.score_limit = mission_score_limit(&m.task_type, limits);
                    m.time_limit_minutes = limits.and_then(|p| p.time_limit);
                    m.mod_game = limits.map(|p| p.mod_game.clone()).unwrap_or_default();
                    missions.push(current.take().unwrap());
                } else {
                    current = None;
                }
                continue;
            }
            let field_val = |prefix: &[u8]| line.strip_prefix(prefix).and_then(extract_quoted_or_eq_bytes);
            if let Some(file) = field_val(b"Description") {
                let file_str = String::from_utf8_lossy(file);
                if let Some(desc_bytes) = read_script_file_ci_for_language(dir, &file_str, language) {
                    let cleaned: Vec<u8> = desc_bytes.into_iter().filter(|&b| b != b'\r').collect();
                    m.description = trim_ascii_bytes(&cleaned).to_vec();
                }
            } else if let Some(tt) = field_val(b"TaskType") {
                m.task_type = tt.to_vec();
            } else if let Some(profile) = field_val(b"Profile") {
                m.profile = profile.to_vec();
            } else if let Some(map) = field_val(b"Map") {
                m.map = map.to_vec();
            } else if let Some(dm) = field_val(b"DescMap") {
                m.desc_map = dm.to_vec();
            } else if let Some(b) = field_val(b"BotEasy") {
                m.bots[0].push(b.to_vec());
            } else if let Some(b) = field_val(b"BotMedium") {
                m.bots[1].push(b.to_vec());
            } else if let Some(b) = field_val(b"BotHard") {
                m.bots[2].push(b.to_vec());
            } else if let Some(b) = field_val(b"BotImpossible") {
                m.bots[3].push(b.to_vec());
            }
        }
    }
    missions
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) struct MissionLimits {
    pub(in crate::frontend::sdl3_window) name: Vec<u8>,
    pub(in crate::frontend::sdl3_window) frag_limit: Option<i32>,
    pub(in crate::frontend::sdl3_window) capture_limit: Option<i32>,
    pub(in crate::frontend::sdl3_window) points_of_victory: Option<i32>,
    pub(in crate::frontend::sdl3_window) time_limit: Option<i32>,
    pub(in crate::frontend::sdl3_window) mod_game: Vec<u8>,
}

pub(in crate::frontend::sdl3_window) fn mission_score_limit(task: &[u8], profile: Option<&MissionLimits>) -> Option<i32> {
    if task.eq_ignore_ascii_case(b"Domination") || task.eq_ignore_ascii_case(b"Assault") {
        // A missing cvar inherits the engine default; an explicit zero disables it.
        profile.and_then(|p| p.points_of_victory)
            .or_else(|| crate::engine::runtime::game_variable_default_i32(b"PointsOfVictory"))
            .filter(|&n| n > 0)
    } else if task.eq_ignore_ascii_case(b"CTF") {
        profile?.capture_limit
    } else {
        profile?.frag_limit
    }
}

// Profile sections use both inline and multiline Vars (...) forms.
pub(in crate::frontend::sdl3_window) fn parse_mission_limits(bytes: &[u8]) -> Vec<MissionLimits> {
    let mut profiles: Vec<MissionLimits> = Vec::new();
    let mut current: Option<usize> = None;
    for raw in bytes.split(|&b| b == b'\n') {
        let line = strip_comment_bytes(raw);
        if let Some(rest) = line.strip_prefix(b".Profile") {
            current = extract_quoted_or_eq_bytes(rest).map(|name| {
                profiles.push(MissionLimits {
                    name: name.to_vec(),
                    frag_limit: None,
                    capture_limit: None,
                    points_of_victory: None,
                    time_limit: None,
                    mod_game: Vec::new(),
                });
                profiles.len() - 1
            });
        } else if line.starts_with(b".Task") {
            current = None;
        } else if let Some(index) = current {
            let words: Vec<_> = line.split(|b: &u8| b.is_ascii_whitespace() || matches!(b, b'(' | b')' | b'='))
                .filter(|s| !s.is_empty()).collect();
            for pair in words.windows(2) {
                let value = std::str::from_utf8(pair[1]).ok().and_then(|s| s.parse::<i32>().ok());
                if pair[0].eq_ignore_ascii_case(b"PointsOfVictory") { profiles[index].points_of_victory = value; }
                let value = value.filter(|v| *v > 0);
                if pair[0].eq_ignore_ascii_case(b"FragLimit") { profiles[index].frag_limit = value; }
                if pair[0].eq_ignore_ascii_case(b"CaptureLimit") { profiles[index].capture_limit = value; }
                if pair[0].eq_ignore_ascii_case(b"TimeLimit") { profiles[index].time_limit = value; }
                if pair[0].eq_ignore_ascii_case(b"ModGame") {
                    let mut v = pair[1];
                    while let Some(&first) = v.first() {
                        if first == b'\'' || first == b'"' { v = &v[1..]; } else { break; }
                    }
                    while let Some(&last) = v.last() {
                        if last == b'\'' || last == b'"' { v = &v[..v.len() - 1]; } else { break; }
                    }
                    profiles[index].mod_game = v.to_vec();
                }
            }
        }
    }
    profiles
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn wrap_text_lines(text: &[u8], max_chars: usize) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    for para in text.split(|&b| b == b'\n') {
        let trimmed = trim_ascii_bytes(para);
        if trimmed.is_empty() {
            lines.push(Vec::new());
            continue;
        }
        let mut cur: Vec<u8> = Vec::new();
        for word in trimmed.split(|&b| b.is_ascii_whitespace()).filter(|w| !w.is_empty()) {
            if cur.is_empty() {
                cur.extend_from_slice(word);
            } else if cur.len() + 1 + word.len() <= max_chars {
                cur.push(b' ');
                cur.extend_from_slice(word);
            } else {
                lines.push(cur);
                cur = word.to_vec();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    lines
}

pub(in crate::frontend::sdl3_window) fn find_data_subdir(sub: &str) -> Option<PathBuf> {
    for root in ["Data", "../Data"] {
        let path = Path::new(root).join(sub);
        if path.is_dir() {
            return Some(path);
        }
    }
    None
}

pub(in crate::frontend::sdl3_window) fn parse_ini_i32(cfg: &Config, section: &[u8], key: &[u8], default: i32) -> i32 {
    cfg.get(section, key)
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(default)
}

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn parse_ini_f32(cfg: &Config, section: &[u8], key: &[u8], default: f32) -> f32 {
    cfg.get(section, key)
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

pub(in crate::frontend::sdl3_window) fn read_bin_file(name: &str) -> Vec<u8> {
    for candidate in [
        PathBuf::from(name),
        PathBuf::from("Bin").join(name),
        PathBuf::from("../Bin").join(name),
    ] {
        if let Ok(bytes) = std::fs::read(&candidate) {
            return bytes;
        }
    }
    Vec::new()
}

/// Updates or inserts `key = value` inside `[section]` (case-insensitive) while preserving
/// existing line endings and unrelated bytes.
#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn update_ini_section_key(
    bytes: &[u8],
    section: &[u8],
    key: &[u8],
    value: &[u8],
) -> Vec<u8> {
    let eol: &[u8] = if bytes.windows(2).any(|w| w == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut lines: Vec<Vec<u8>> = if bytes.is_empty() {
        Vec::new()
    } else {
        bytes
            .split(|&b| b == b'\n')
            .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw).to_vec())
            .collect()
    };
    let had_trailing_newline = bytes.ends_with(b"\n");
    if had_trailing_newline && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }

    let mut target_section_range: Option<(usize, usize)> = None;
    let mut in_section = false;
    let mut section_start = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = trim_ascii_bytes(line);
        if trimmed.starts_with(b"[") && trimmed.ends_with(b"]") {
            if in_section {
                target_section_range = Some((section_start, idx));
                break;
            }
            let name = trim_ascii_bytes(&trimmed[1..trimmed.len() - 1]);
            if name.eq_ignore_ascii_case(section) {
                in_section = true;
                section_start = idx + 1;
            }
        }
    }
    if in_section && target_section_range.is_none() {
        target_section_range = Some((section_start, lines.len()));
    }

    let mut new_line = Vec::with_capacity(key.len() + 3 + value.len());
    new_line.extend_from_slice(key);
    new_line.extend_from_slice(b" = ");
    new_line.extend_from_slice(value);

    if let Some((start, end)) = target_section_range {
        if let Some(pos) = (start..end).find(|&idx| {
            let trimmed = trim_ascii_bytes(&lines[idx]);
            if trimmed.starts_with(b";") || trimmed.starts_with(b"//") {
                return false;
            }
            trimmed
                .iter()
                .position(|&b| b == b'=')
                .is_some_and(|eq| trim_ascii_bytes(&trimmed[..eq]).eq_ignore_ascii_case(key))
        }) {
            lines[pos] = new_line;
        } else {
            lines.insert(end, new_line);
        }
    } else {
        if !lines.is_empty() && !lines.last().is_some_and(|l| trim_ascii_bytes(l).is_empty()) {
            lines.push(Vec::new());
        }
        let mut header = Vec::with_capacity(section.len() + 2);
        header.push(b'[');
        header.extend_from_slice(section);
        header.push(b']');
        lines.push(header);
        lines.push(new_line);
    }

    let mut out = Vec::with_capacity(bytes.len() + key.len() + value.len() + section.len() + 16);
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            out.extend_from_slice(eol);
        }
        out.extend_from_slice(line);
    }
    if had_trailing_newline || !out.is_empty() {
        out.extend_from_slice(eol);
    }
    out
}

/// Writes `[Player] WelcomeWin = 0|1` to `Shine.ini`, matching
/// `UIWriteWelcomeWindowPreference` (`0x100383b0`).
#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn save_welcome_win_preference(path: &Path, show_next: bool) -> std::io::Result<()> {
    let existing = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(err) => return Err(err),
    };
    let val = if show_next { b"1".as_slice() } else { b"0".as_slice() };
    let updated = update_ini_section_key(&existing, b"Player", b"WelcomeWin", val);
    std::fs::write(path, updated)
}

pub(in crate::frontend::sdl3_window) fn read_localized_bin_file(name: &str, language: &str) -> Vec<u8> {
    if let Some(loc_path) = resolve_localized_data_subpath(name, language) {
        if let Ok(bytes) = std::fs::read(loc_path) {
            return bytes;
        }
    }
    read_bin_file(name)
}
pub(in crate::frontend::sdl3_window) fn load_menu_layout_for_language(
    win_h_px: i32,
    language: &str,
    loc: &LocalizationTable,
) -> MenuLayout {
    let bytes = read_localized_bin_file("Interface.ini", language);
    let cfg = Config::parse_text_lenient(&bytes);
    let strings_bytes = read_localized_bin_file("Strings.ini", language);
    let strings_cfg = Config::parse_text_lenient(&strings_bytes);

    let win_x = parse_ini_i32(&cfg, b"MainWnd", b"X", 22) as f32;
    let win_y = parse_ini_i32(&cfg, b"MainWnd", b"Y", 22) as f32;
    let win_w = parse_ini_i32(&cfg, b"MainWnd", b"W", 167) as f32;
    let win_h = parse_ini_i32(&cfg, b"MainWnd", b"H", 181) as f32;
    let win_title = cfg
        .get(b"MainWnd", b"Text")
        .unwrap_or_else(|| loc.get_or("Desktop", b"Hired Team OS v1.0g"))
        .to_vec();

    struct MenuButtonDef<'a> {
        section: &'a [u8],
        loc_key: &'a str,
        fallback: &'a [u8],
        dx: i32,
        dy: i32,
        is_quit: bool,
        target: Option<usize>,
    }
    let single_rel_x = parse_ini_i32(&cfg, b"MBSingle", b"X", 10) as f32;
    let single_x = win_x + single_rel_x;
    let single_y = win_y + 20.0 + parse_ini_i32(&cfg, b"MBSingle", b"Y", 0) as f32;
    let single_w = (parse_ini_i32(&cfg, b"MBSingle", b"W", 172) as f32).min((win_w - single_rel_x * 2.0).max(40.0));
    let single_h = parse_ini_i32(&cfg, b"MBSingle", b"H", 21) as f32;
    let single_label = cfg
        .get(b"MBSingle", b"Text")
        .unwrap_or_else(|| loc.get_or("Single", b"Single Player"))
        .to_vec();
    let single_btn = MenuButton {
        x: single_x,
        y: single_y,
        w: single_w,
        h: single_h,
        label: single_label,
        is_quit: false,
    };
    let load_btn = MenuButton {
        x: single_x,
        y: single_y + 25.0,
        w: single_w,
        h: single_h,
        label: b"Load Game".to_vec(),
        is_quit: false,
    };
    let rest_defs = [
        MenuButtonDef { section: b"MBMulti", loc_key: "Multi", fallback: b"Multiplayer", dx: 10, dy: 25, is_quit: false, target: Some(1) },
        MenuButtonDef { section: b"MBSet", loc_key: "Setup", fallback: b"Settings", dx: 10, dy: 50, is_quit: false, target: Some(2) },
        MenuButtonDef { section: b"MBDemos", loc_key: "Demos", fallback: b"Demos", dx: 10, dy: 75, is_quit: false, target: Some(3) },
        MenuButtonDef { section: b"MBUsers", loc_key: "Prof", fallback: b"Profile", dx: 10, dy: 100, is_quit: false, target: Some(4) },
        MenuButtonDef { section: b"MBQuit", loc_key: "Quit", fallback: b"Quit", dx: 10, dy: 125, is_quit: true, target: None },
    ];
    let mut buttons = Vec::with_capacity(rest_defs.len() + 2);
    let mut main_button_targets = Vec::with_capacity(rest_defs.len() + 2);
    buttons.push(single_btn);
    main_button_targets.push(Some(0));
    buttons.push(load_btn);
    main_button_targets.push(Some(SUB_WINDOW_SAVE_LOAD));
    for d in &rest_defs {
        let rel_x = parse_ini_i32(&cfg, d.section, b"X", d.dx) as f32;
        let x = win_x + rel_x;
        let y = win_y + 20.0 + parse_ini_i32(&cfg, d.section, b"Y", d.dy) as f32 + 25.0;
        let raw_w = parse_ini_i32(&cfg, d.section, b"W", 172) as f32;
        let w = raw_w.min((win_w - rel_x * 2.0).max(40.0));
        let h = parse_ini_i32(&cfg, d.section, b"H", 21) as f32;
        let label = cfg
            .get(d.section, b"Text")
            .unwrap_or_else(|| loc.get_or(d.loc_key, d.fallback))
            .to_vec();
        buttons.push(MenuButton { x, y, w, h, label, is_quit: d.is_quit });
        main_button_targets.push(d.target);
    }
    let max_bottom = buttons
        .iter()
        .map(|b| b.y + b.h)
        .fold(win_y + win_h, f32::max);
    let win_h = win_h.max(max_bottom - win_y + 15.0);

    let load_win = |sec: &[u8], fx: i32, fy: i32, fw: i32, fh: i32, ftitle: &[u8]| SubWindowRect {
        x: parse_ini_i32(&cfg, sec, b"X", fx) as f32,
        y: parse_ini_i32(&cfg, sec, b"Y", fy) as f32,
        w: parse_ini_i32(&cfg, sec, b"W", fw) as f32,
        h: parse_ini_i32(&cfg, sec, b"H", fh) as f32,
        title: cfg.get(sec, b"Text").unwrap_or(ftitle).to_vec(),
    };
    let mut sub_windows = [
        load_win(b"SGWnd", 62, 32, 490, 420, b"Single Player"),
        load_win(b"MGWnd", 20, 20, 600, 440, b"Multiplayer"),
        load_win(b"SetWnd", 62, 32, 270, 200, b"Settings"),
        load_win(b"DMWnd", 32, 62, 310, 310, b"Demos"),
        load_win(b"AboutWnd", 100, 100, 300, 140, b"About / Profile"),
        SubWindowRect {
            x: 80.0,
            y: 50.0,
            w: 420.0,
            h: 320.0,
            title: b"Load Game".to_vec(),
        },
    ];
    // Enlarge SGWnd beyond the 640x480-era 490x420 layout so mission title,
    // map, game type, game mode, and bot skill buttons do not collide.
    {
        let sg = &mut sub_windows[0];
        let new_w = sg.w.max(600.0);
        let new_h = sg.h.max(440.0);
        sg.x = (sg.x - (new_w - sg.w) * 0.5).max(8.0);
        sg.y = (sg.y - (new_h - sg.h) * 0.5).max(8.0);
        sg.w = new_w;
        sg.h = new_h;
    }
    let set_win = &sub_windows[2];
    struct SettingsButtonDef<'a> {
        section: &'a [u8],
        loc_key: Option<&'a str>,
        fallback: &'a [u8],
        dy: i32,
    }
    let set_defs = [
        SettingsButtonDef { section: b"SBCont", loc_key: Some("Controls"), fallback: b"Controls", dy: 0 },
        SettingsButtonDef { section: b"SBSound", loc_key: Some("SoundSet"), fallback: b"Sound", dy: 25 },
        SettingsButtonDef { section: b"SBDisp", loc_key: Some("Dispset"), fallback: b"Display", dy: 50 },
        SettingsButtonDef { section: b"SBGameOpt", loc_key: Some("GameOpt"), fallback: b"Game Options", dy: 75 },
        SettingsButtonDef { section: b"SBPlSet", loc_key: Some("PlSet"), fallback: b"Player Setup", dy: 100 },
        SettingsButtonDef { section: b"NetworkSetup", loc_key: None, fallback: b"Network", dy: 125 },
        SettingsButtonDef { section: b"CGSB", loc_key: None, fallback: b"GS Calibration", dy: 150 },
    ];
    let settings_buttons = set_defs
        .iter()
        .map(|d| MenuButton {
            x: set_win.x + parse_ini_i32(&cfg, d.section, b"X", 10) as f32,
            y: set_win.y + 24.0 + parse_ini_i32(&cfg, d.section, b"Y", d.dy) as f32,
            w: parse_ini_i32(&cfg, d.section, b"W", 250) as f32,
            h: parse_ini_i32(&cfg, d.section, b"H", 21) as f32,
            label: cfg
                .get(d.section, b"Text")
                .unwrap_or_else(|| d.loc_key.map_or(d.fallback, |k| loc.get_or(k, d.fallback)))
                .to_vec(),
            is_quit: false,
        })
        .collect();

    // UIInitializeMenuSystem (0x10038a80): bottom-left Console button at (20, win_h - 51, 100, 21)
    let console_label = cfg.get(b"P41", b"Name").unwrap_or(b"Console").to_vec();
    let console_button = MenuButton {
        x: 20.0,
        y: (win_h_px - 51).max(0) as f32,
        w: 100.0,
        h: 21.0,
        label: console_label,
        is_quit: false,
    };

    let sg_win = &sub_windows[0];
    let sg_btn_label = |sec: &[u8], fallback: &[u8]| cfg.get(sec, b"Text").unwrap_or(fallback).to_vec();
    let close_w = (parse_ini_i32(&cfg, b"Standart", b"CloseW", 60) as f32).max(70.0);
    let skill_w = (parse_ini_i32(&cfg, b"GLRB", b"W", 100) as f32).max(120.0);
    let skill_x = sg_win.x + sg_win.w - skill_w - 10.0;
    let name_x = sg_win.x + 120.0;
    let name_y = sg_win.y + 44.0;
    let single_player = SinglePlayerLayout {
        mission_label_x: sg_win.x + 10.0,
        mission_label_y: sg_win.y + 24.0,
        mission_label: cfg.get(b"MM", b"Text").unwrap_or(b"Mission").to_vec(),
        preview_x: sg_win.x + 10.0,
        preview_y: sg_win.y + 44.0,
        name_x,
        name_y,
        type_x: name_x,
        type_y: name_y + 20.0,
        skill_label_x: skill_x,
        skill_label_y: sg_win.y + 24.0,
        skill_label: cfg.get(b"GL", b"Text").unwrap_or(b"Bot Skill").to_vec(),
        skill_x,
        skill_y: sg_win.y + 40.0,
        skill_w,
        desc_x: sg_win.x + 10.0,
        desc_y: sg_win.y + 148.0,
        desc_w: sg_win.w - 20.0,
        prev_btn: MenuButton {
            x: sg_win.x + 10.0,
            y: sg_win.y + sg_win.h - 68.0,
            w: 150.0,
            h: 21.0,
            label: sg_btn_label(b"PM", loc.get_or("Prev", b"Previous")),
            is_quit: false,
        },
        next_btn: MenuButton {
            x: sg_win.x + 170.0,
            y: sg_win.y + sg_win.h - 68.0,
            w: 150.0,
            h: 21.0,
            label: sg_btn_label(b"NM", loc.get_or("Next", b"Next")),
            is_quit: false,
        },
        start_btn: MenuButton {
            x: sg_win.x + 10.0,
            y: sg_win.y + sg_win.h - 33.0,
            w: (sg_win.w - close_w - 30.0).max(120.0),
            h: 21.0,
            label: sg_btn_label(b"SGSB", loc.get_or("Start", b"Start")),
            is_quit: false,
        },
        close_btn: MenuButton {
            x: sg_win.x + sg_win.w - close_w - 10.0,
            y: sg_win.y + sg_win.h - 33.0,
            w: close_w,
            h: 21.0,
            label: loc.get_or("Quit", b"Close").to_vec(),
            is_quit: false,
        },
    };

    let wel_x = parse_ini_i32(&cfg, b"WelWindow", b"X", 100) as f32;
    let wel_y = parse_ini_i32(&cfg, b"WelWindow", b"Y", 120) as f32;
    let wel_w = parse_ini_i32(&cfg, b"WelWindow", b"W", 480) as f32;
    let wel_h = parse_ini_i32(&cfg, b"WelWindow", b"H", 360) as f32;
    let ok_label = strings_cfg.get(b"English", b"Ok").unwrap_or(b"Ok").to_vec();
    let os_w = parse_ini_i32(&cfg, b"Standart", b"OS", 60) as f32;
    let co_x_off = parse_ini_i32(&cfg, b"Standart", b"CO", 71) as f32;
    let welcome = WelcomeLayout {
        x: wel_x,
        y: wel_y,
        w: wel_w,
        h: wel_h,
        title: cfg.get(b"WelWindow", b"Text").unwrap_or(b"Welcome!").to_vec(),
        heading_x: wel_x + parse_ini_i32(&cfg, b"WelWel", b"X", 160) as f32,
        heading_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WelWel", b"Y", 0) as f32,
        heading: cfg.get(b"WelWel", b"Text").unwrap_or(b"Congratulations!").to_vec(),
        text1_x: wel_x + parse_ini_i32(&cfg, b"WelText1", b"X", 10) as f32,
        text1_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WelText1", b"Y", 20) as f32,
        text1_w: parse_ini_i32(&cfg, b"WelText1", b"W", 450) as f32,
        text1: cfg.get(b"WelText1", b"Text").unwrap_or_default().to_vec(),
        text2_x: wel_x + parse_ini_i32(&cfg, b"WelText2", b"X", 10) as f32,
        text2_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WelText2", b"Y", 110) as f32,
        text2_w: parse_ini_i32(&cfg, b"WelText2", b"W", 450) as f32,
        text2: cfg.get(b"WelText2", b"Text").unwrap_or_default().to_vec(),
        cb_x: wel_x + parse_ini_i32(&cfg, b"WWCB", b"X", 10) as f32,
        cb_y: wel_y + 24.0 + parse_ini_i32(&cfg, b"WWCB", b"Y", 280) as f32,
        cb_w: parse_ini_i32(&cfg, b"WWCB", b"W", 280) as f32,
        cb_h: parse_ini_i32(&cfg, b"WWCB", b"H", 16) as f32,
        cb_label: cfg.get(b"WWCB", b"Text").unwrap_or(b"Show this window next time").to_vec(),
        ok_btn: MenuButton {
            x: wel_x + wel_w - co_x_off,
            y: wel_y + wel_h - 51.0,
            w: os_w,
            h: 21.0,
            label: ok_label,
            is_quit: false,
        },
    };

    let ig_x = parse_ini_i32(&cfg, b"IGWnd", b"X", 100) as f32;
    let ig_y = parse_ini_i32(&cfg, b"IGWnd", b"Y", 100) as f32;
    let ig_w = parse_ini_i32(&cfg, b"IGWnd", b"W", 200).max(200) as f32;
    let ig_h = 208.0f32;
    let ig_title = cfg
        .get(b"IGWnd", b"Text")
        .unwrap_or_else(|| loc.get_or("GameMenu", b"Game Menu"))
        .to_vec();
    let ig_btn = |sec: &[u8], fallback: &[u8], row: usize, is_quit: bool| {
        let bx = ig_x + 16.0;
        let bw = (ig_w - 32.0).max(160.0);
        let by = ig_y + 28.0 + row as f32 * 28.0;
        MenuButton {
            x: bx,
            y: by,
            w: bw,
            h: 22.0,
            label: cfg.get(sec, b"Text").unwrap_or(fallback).to_vec(),
            is_quit,
        }
    };
    let pause_menu = PauseMenuLayout {
        x: ig_x,
        y: ig_y,
        w: ig_w,
        h: ig_h,
        title: ig_title,
        buttons: [
            ig_btn(b"IGRB", loc.get_or("Resume", b"Resume"), 0, false),
            ig_btn(b"IGSV", b"Save Game", 1, false),
            ig_btn(b"IGLD", b"Load Game", 2, false),
            ig_btn(b"IGRC", loc.get_or("Setup", b"Settings"), 3, false),
            ig_btn(b"IGRL", loc.get_or("ToMenu", b"To Menu"), 4, false),
            ig_btn(b"IGRQ", loc.get_or("Quit", b"Quit"), 5, true),
        ],
    };

    MenuLayout {
        win_x,
        win_y,
        win_w,
        win_h,
        win_title,
        buttons,
        main_button_targets,
        console_button,
        sub_windows,
        settings_buttons,
        single_player,
        welcome,
        pause_menu,
    }
}

/// Scans `user_dir` for native (`ShineNative.sav`) and legacy (`CServer.sve`) save slots.
/// When `include_empty_defaults` is true, ensures `slot0..slot9` are always present.
pub(in crate::frontend::sdl3_window) fn scan_save_slots(
    user_dir: &Path,
    include_empty_defaults: bool,
) -> Vec<SaveSlotEntry> {
    let mut entries = std::collections::HashMap::<String, SaveSlotEntry>::new();
    if let Ok(read_dir) = std::fs::read_dir(user_dir) {
        for item in read_dir.flatten() {
            let path = item.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if crate::engine::savegame::normalize_native_slot_name(name).is_err() {
                continue;
            }
            let native_path = path.join(crate::engine::savegame::NATIVE_SAVE_FILENAME);
            let legacy_path = path.join("CServer.sve");
            if native_path.is_file() {
                let entry = std::fs::read_to_string(&native_path)
                    .ok()
                    .and_then(|text| crate::engine::savegame::parse_object_blocks(&text).ok())
                    .and_then(|blocks| crate::frontend::map_view::save_state::parse_native_header(&blocks).ok())
                    .map(|(header, _)| SaveSlotEntry {
                        slot_name: name.to_string(),
                        occupied: true,
                        map_name: header.map_name,
                        task_type: header.task_type,
                        elapsed_secs: Some(header.match_elapsed.max(0.0) as u32),
                        legacy: false,
                    })
                    .unwrap_or_else(|| SaveSlotEntry {
                        slot_name: name.to_string(),
                        occupied: true,
                        map_name: "<Corrupted>".to_string(),
                        task_type: String::new(),
                        elapsed_secs: None,
                        legacy: false,
                    });
                entries.insert(name.to_string(), entry);
            } else if legacy_path.is_file() {
                let map_name = std::fs::read_to_string(&legacy_path)
                    .ok()
                    .and_then(|text| crate::engine::savegame::SaveGameMeta::parse(&text).ok())
                    .map(|meta| meta.map_name)
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "<Unknown>".to_string());
                entries.insert(
                    name.to_string(),
                    SaveSlotEntry {
                        slot_name: name.to_string(),
                        occupied: true,
                        map_name,
                        task_type: String::new(),
                        elapsed_secs: None,
                        legacy: true,
                    },
                );
            }
        }
    }
    if include_empty_defaults {
        for idx in 0..10 {
            let slot_name = format!("slot{idx}");
            entries.entry(slot_name.clone()).or_insert_with(|| SaveSlotEntry {
                slot_name,
                occupied: false,
                map_name: String::new(),
                task_type: String::new(),
                elapsed_secs: None,
                legacy: false,
            });
        }
    }
    let slot_sort_key = |name: &str| -> (u8, u64, String) {
        if let Some(rest) = name.strip_prefix("slot")
            && !rest.is_empty()
            && rest.bytes().all(|b| b.is_ascii_digit())
            && let Ok(num) = rest.parse::<u64>()
        {
            return (0, num, String::new());
        }
        (1, 0, name.to_ascii_lowercase())
    };
    let mut out: Vec<SaveSlotEntry> = entries.into_values().collect();
    out.sort_by(|a, b| slot_sort_key(&a.slot_name).cmp(&slot_sort_key(&b.slot_name)));
    out
}
